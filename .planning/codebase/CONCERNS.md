# Codebase Concerns

**Analysis Date:** 2026-02-24

## Tech Debt

**No dependencies declared:**
- Issue: `Cargo.toml` has an empty `[dependencies]` block. All planned dependencies (`sqlx`, `tokio`, `clap`, `anyhow`, `itertools`, `serde`) are documented in `planning_doc.md` but not yet added.
- Files: `Cargo.toml`
- Impact: Project cannot be built or tested against the planned architecture. First implementation task will silently block all subsequent work until this is resolved.
- Fix approach: Add all dependencies from `planning_doc.md` to `Cargo.toml` before any other code is written.

**Stub entry point with no library structure:**
- Issue: `src/main.rs` contains only `println!("Hello, world!")`. There is no `lib.rs`, meaning all modules are unreachable and there is no testable surface area.
- Files: `src/main.rs`
- Impact: Unit tests cannot be written until `lib.rs` is created and modules are exposed via `pub mod`. Without a library crate, `cargo test --lib` has nothing to test.
- Fix approach: Create `src/lib.rs` as the module root immediately. Move application logic there. Keep `src/main.rs` as a thin entry point that calls into `lib.rs`.

**No Cargo.lock file:**
- Issue: `Cargo.lock` is absent. For a binary crate (CLI tool), this means dependency resolution is non-deterministic across machines and CI environments.
- Files: `Cargo.toml` (lock file absent)
- Impact: Reproducible builds are not guaranteed. CI could silently pick up a different minor/patch version of a dependency than what was tested locally.
- Fix approach: Run `cargo build` once after adding dependencies to generate `Cargo.lock`, then commit it.

## Known Bugs

No bugs to report — the implementation does not yet exist. `src/main.rs:1-3` is a placeholder only.

## Security Considerations

**DATABASE_URL exposure risk:**
- Risk: `DATABASE_URL` will be passed as a CLI argument (`--database-url`). Command-line arguments are visible in process listings (`ps aux`) on shared systems.
- Files: `src/main.rs` (future `src/cli.rs`)
- Current mitigation: None — CLI design is documented in `planning_doc.md` but not implemented.
- Recommendations: Prefer accepting `DATABASE_URL` exclusively from environment variables (not as a `--database-url` flag), or at minimum redact the value from any log or error output. The `clap` derive macro will expose this in `--help` output; ensure the `env` attribute is used so the value can come from the environment without appearing in the process argument list.

**Supabase connection string may include anon/service key:**
- Risk: Supabase `DATABASE_URL` strings frequently embed the database password inline. If `anyhow` error contexts propagate the connection URL in an error message, credentials could be logged to stdout or stderr.
- Files: Future `src/introspect/` modules
- Current mitigation: None implemented yet.
- Recommendations: When wrapping sqlx connection errors with `with_context()`, ensure the DATABASE_URL value is never interpolated into error messages. Sanitize before display.

**Generated file is not gitignored:**
- Risk: `app/models/generated.py` is described in `STRUCTURE.md` as a generated, non-committed file, but it is not present in `.gitignore`. If the tool is run locally and the output file is accidentally committed, it may include schema information that should not be in version control.
- Files: `.gitignore`
- Current mitigation: File does not yet exist.
- Recommendations: Add `app/models/generated.py` to `.gitignore` if it should not be committed, OR explicitly commit it as the canonical source of truth (the CI diff-check approach described in `planning_doc.md` requires it to be committed).

## Performance Bottlenecks

**Multiple sequential database round-trips:**
- Problem: The planned schema introspection requires four separate SQL queries: tables/columns, primary keys, foreign keys, and enums (see `planning_doc.md`). These are executed sequentially against the same database.
- Files: Future `src/introspect/tables.rs`, `src/introspect/constraints.rs`, `src/introspect/enums.rs`
- Cause: Queries are logically independent and can be parallelized, but the planned architecture does not mention concurrent execution.
- Improvement path: Use `tokio::join!` or `futures::future::join_all` to run the four introspection queries concurrently. For large schemas, this will meaningfully reduce total execution time.

**No connection pooling needed, but pool sizing unspecified:**
- Problem: `sqlx::PgPool` will be used for a short-lived CLI run. The default pool size (10 connections) is excessive for a tool that runs introspection queries and exits.
- Files: Future `src/main.rs` / `src/cli.rs`
- Cause: No pool configuration is planned in `planning_doc.md`.
- Improvement path: Use `PgPoolOptions::new().max_connections(1)` for the CLI connection, avoiding unnecessary connection overhead.

## Fragile Areas

**Type mapping logic (future `src/schema.rs` or `src/generator/`):**
- Files: Future `src/schema.rs`, `src/generator/python.rs`
- Why fragile: The PostgreSQL → Python type mapping table (`planning_doc.md`) covers common types but has several implicit edge cases: array inner type detection requires a `pg_type` catalog lookup (not a simple string match), enum type detection must run before the fallback mapping, and `USER-DEFINED` types (which is what `information_schema.columns.data_type` returns for enums and composite types) require a secondary lookup to resolve the actual type name.
- Safe modification: Any change to the type mapping function must be accompanied by a unit test for each supported type. Use an exhaustive match arm (not a wildcard `_` fallback) so the compiler forces handling of new cases.
- Test coverage: None yet. This is the highest-priority area for snapshot/unit tests.

**Enum value normalization:**
- Files: Future `src/generator/python.rs`
- Why fragile: PostgreSQL enum values can contain spaces, hyphens, leading digits, or Unicode characters — all of which are invalid Python identifiers. The planning doc notes this requirement ("Handle enum values with spaces or symbols") but provides no normalization algorithm.
- Safe modification: The normalization function must be pure and independently testable. Define the exact rules (e.g., replace spaces with `_`, prefix digits with `_`, strip non-alphanumeric) before implementing and add property-based or table-driven tests.
- Test coverage: None yet.

**Atomic file write (temp file → rename):**
- Files: Future `src/cli.rs` or `src/generator/`
- Why fragile: The planned atomic write pattern (generate to temp file, then `rename`) is POSIX-only. On Windows, `rename` over an existing file requires the target to be deleted first, and the Rust standard library `fs::rename` may behave differently across platforms.
- Safe modification: Use a cross-platform atomic write crate (e.g., `atomicwrites` or `tempfile` + manual rename) rather than implementing the pattern manually.
- Test coverage: None yet.

## Scaling Limits

**Single-schema assumption:**
- Current capacity: The `--schema` parameter defaults to `public` and introspects one schema per run.
- Limit: Databases with multiple schemas (e.g., `public`, `auth`, `storage` in Supabase) cannot be processed in a single invocation.
- Scaling path: Phase 2 of `planning_doc.md` lists multi-schema support as a planned feature. The `DatabaseSchema` struct and introspection queries will need to support a `Vec<String>` of schema names and namespace-qualified type names.

**In-memory schema representation:**
- Current capacity: Entire schema is loaded into memory as `DatabaseSchema` before any generation begins.
- Limit: For very large schemas (thousands of tables), this could cause high memory usage. In practice, PostgreSQL schemas of this size are unusual, and the CLI is ephemeral.
- Scaling path: Not a meaningful concern for MVP. Note it if processing extremely large Supabase projects.

## Dependencies at Risk

**`sqlx` version pinned to 0.7 in planning doc:**
- Risk: `sqlx 0.7` is one major version behind `sqlx 0.8` (released 2024). The `Cargo.toml` currently has no version pinned at all. The planning doc specifies `0.7` but this has not been added yet.
- Impact: If `0.8` is added instead, the compile-time query checking API changed significantly between `0.7` and `0.8`. If `0.7` is pinned, it may fall behind security patches.
- Migration plan: Evaluate `sqlx 0.8` before adding any dependency. The query API differences are minor for runtime queries (not compile-time checked queries), so `0.8` is likely the correct choice.

**`itertools` listed as a dependency with no clear usage:**
- Risk: `itertools` is listed in `planning_doc.md` as a dependency but no specific usage is described in the planning documentation. It may be vestigial from a template.
- Impact: Unused dependency adds compile time and binary size with no benefit.
- Migration plan: Add `itertools` only when a concrete need arises (e.g., `group_by` for grouping enum variants). Do not pre-emptively add it.

## Missing Critical Features

**No CLI implementation:**
- Problem: `src/cli.rs` does not exist. There is no argument parsing, no database connection logic, no subcommand structure.
- Blocks: Everything. The tool cannot be invoked in any meaningful way.

**No schema introspection modules:**
- Problem: `src/introspect/mod.rs`, `src/introspect/tables.rs`, `src/introspect/enums.rs`, `src/introspect/constraints.rs` do not exist.
- Blocks: Schema reading, internal representation construction, all downstream code generation.

**No code generator:**
- Problem: `src/generator/mod.rs` and `src/generator/python.rs` do not exist.
- Blocks: Any Python model output.

**No internal schema representation:**
- Problem: `src/schema.rs` does not exist. The `DatabaseSchema`, `Table`, `Column`, `ForeignKey`, and `PgEnum` structs are planned in `planning_doc.md` but not implemented.
- Blocks: Both introspection and generation layers depend on these types as the contract between them.

**No CI/CD pipeline:**
- Problem: GitHub Actions workflow is planned in `planning_doc.md` but no `.github/workflows/` directory exists.
- Blocks: Automated model generation enforcement and schema drift detection.

**No error handling for missing `DATABASE_URL`:**
- Problem: If `DATABASE_URL` is not set and no `--database-url` flag is provided, the behavior is undefined (will panic or produce an unhelpful error from clap).
- Blocks: Clean user experience for the first run.

**`app/models/` directory does not exist:**
- Problem: The target output directory `app/models/` is referenced throughout the planning doc but does not exist in the repository.
- Blocks: The tool will fail on first run if the directory does not exist and no directory creation logic is implemented.

## Test Coverage Gaps

**Type mapping — zero coverage:**
- What's not tested: The entire PostgreSQL → Python type mapping table: uuid, integer/bigint/smallint, numeric/float, boolean, text/varchar, json/jsonb, timestamp variants, arrays, enums, USER-DEFINED types.
- Files: Future `src/schema.rs` or `src/generator/python.rs`
- Risk: A wrong type mapping produces syntactically valid but semantically incorrect Python models. This would not be caught without tests.
- Priority: High

**Enum variant normalization — zero coverage:**
- What's not tested: Edge cases for enum values that are not valid Python identifiers (spaces, hyphens, digits at start, Unicode).
- Files: Future `src/generator/python.rs`
- Risk: Generated Python file has a syntax error at the enum definition, breaking the entire import.
- Priority: High

**Code generation output format — zero coverage:**
- What's not tested: The generated `Base`/`Create`/`Update`/`Read` model structure, field optionality, import block contents, file header comment.
- Files: Future `src/generator/python.rs`
- Risk: Formatting regressions go undetected. CI would catch them only if the committed snapshot diverges.
- Priority: High — use `insta` snapshot tests as the primary safeguard.

**Foreign key handling — zero coverage:**
- What's not tested: Tables with self-referential foreign keys, multi-column foreign keys, or foreign keys to tables in other schemas.
- Files: Future `src/introspect/constraints.rs`, `src/generator/python.rs`
- Risk: Foreign key edge cases produce incorrect or duplicate field definitions in generated models.
- Priority: Medium

**Atomic file write — zero coverage:**
- What's not tested: The diff-checking logic (no overwrite if content unchanged) and the temp-file-rename atomicity.
- Files: Future `src/cli.rs` or `src/generator/`
- Risk: Silent data loss or unnecessary CI churn from non-deterministic file writes.
- Priority: Medium

**Integration test against real database — not planned in detail:**
- What's not tested: End-to-end introspection against a real PostgreSQL instance with known schema → verified generated output.
- Files: Future `tests/` directory
- Risk: Unit tests alone cannot catch sqlx query shape mismatches, column name typos in SQL, or data type handling differences between PostgreSQL versions.
- Priority: Medium — use a Docker-based test database in CI to close this gap.

---

*Concerns audit: 2026-02-24*

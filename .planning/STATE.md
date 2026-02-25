# Project State: pg2pydantic

*This file is the persistent memory for the current project session. It is updated after every plan and every phase.*

---

## Project Reference

**Core Value:** Eliminate schema drift between the database and Python models — the generated file is the single source of truth, enforced by CI.

**What this is:** A Rust CLI tool that introspects a Supabase/PostgreSQL database schema and generates deterministic, production-grade Pydantic v2 models. Emits a single `generated.py` with typed `Base`, `Create`, `Update`, and `Read` model variants for every table, plus `str, Enum` classes for every PostgreSQL enum type.

**Current Focus:** v1 Milestone Complete

---

## Current Position

| Field | Value |
|-------|-------|
| **Current Phase** | All phases complete |
| **Current Plan** | — |
| **Phase Status** | v1 Milestone Complete |
| **Overall Progress** | 6/6 phases complete (Phase 7 dropped) |

```
Progress: [██████] 6/6 phases — v1 COMPLETE
```

---

## Phase Status

| Phase | Status | Completed |
|-------|--------|-----------|
| 1. Project Foundation | In Progress (2/6 plans done) | - |
| 2. Schema Introspection | Complete (3/3 plans done) | 2026-02-24 |
| 3. Type Mapping | Complete (2/2 plans done) | 2026-02-25 |
| 4. Code Generation | Complete (2/2 plans done) | 2026-02-25 |
| 5. File Output | Complete (1/1 plans done) | 2026-02-25 |
| 6. Testing | Complete (1/1 plans done) | 2026-02-25 |
| 7. CI Integration | Dropped (consumer responsibility) | — |

---

## Key Decisions (Locked)

| Decision | Rationale |
|----------|-----------|
| Use `sqlx 0.8` (not 0.7) | 0.8 is current; runtime queries not compile-time checked so migration risk is low; 0.7 is behind on security patches |
| Prefer env var for `DATABASE_URL` | CLI `--database-url` flag exposes credentials in `ps aux`; env var is safer |
| Create `lib.rs` as module root | Without it, `cargo test --lib` has no surface area; all logic must be importable |
| Use `tempfile` crate for atomic writes | Cross-platform; manual POSIX rename fails on Windows |
| Skip `itertools` unless a concrete need arises | Listed in planning doc but no specific usage identified; adds compile time for no benefit |
| Commit `generated.py` to VCS | Enables CI diff-check for schema drift detection |
| Use `max_connections(1)` for connection pool | This is a short-lived CLI; default pool size (10) is wasteful |
| Use `tokio::join!` for introspection queries | The 4 catalog queries are logically independent; run concurrently to reduce wall time |
| sqlx 0.8 uses split feature flags | Use `"runtime-tokio"` + `"tls-native-tls"` separately (NOT the 0.7 combined alias `"runtime-tokio-native-tls"`) |
| clap `"env"` feature is mandatory | Without it, `#[arg(env = "DATABASE_URL")]` compiles but silently never reads from environment |
| No sqlx dependency in schema.rs | Pure Rust data structures only — clean separation of introspection from representation |
| `udt_name` stored verbatim in schema types | Phase 3 type mapper handles all transformations; Phase 2 stores raw PG internal names |
| `pub mod introspect` declared before file exists | Forward declaration in lib.rs intentional; Plan 02 creates introspect.rs to resolve compile error |
| BTreeMap for table grouping in assemble() | Alphabetical ordering for free at iteration time — no explicit sort needed; aligns with GEN-09 |
| Vec linear scan for enum accumulation in assemble() | Preserves SQL insertion order without indexmap dependency; SQL ORDER BY delivers rows in correct order |
| Array type query has no schema bind parameter | Built-in array types (_int4, _text, etc.) live in pg_catalog, not user schema — no $1 filter needed |
| `pub mod typemap` declared before file exists | Reuse forward declaration pattern from Phase 2; Plan 02 creates src/typemap.rs |
| Match on `udt_name` for scalar types | More stable than verbose `data_type` strings like "character varying" |
| `date` → `datetime.date`, `time` → `datetime.time` | Practical Pydantic convention preserving type precision |
| `interval` → `datetime.timedelta` | Correct Python equivalent, import datetime |
| Trim whitespace before enum variant normalization | Spaces-only inputs produce `_` like empty string; hyphens-only produce underscores |
| `write_enums` is private fn | Will be called by public `generate()` entry point in a later plan |
| Table names PascalCase without singularization | `to_pascal_case("orders")` → `"Orders"` not `"Order"`; naive singularization is error-prone |
| `known_enums` HashSet computed once in `generate()` | Eliminates redundant allocation per table per variant; passed to collect_imports and write_model |
| `pub mod output` in Task 1 not Task 2 | Rust module system requires declaration in lib.rs for `cargo test --lib` to discover module tests |
| Phase 7 dropped — CI is consumer's responsibility | This tool generates models for other repos; CI drift detection belongs in those repos, not here. README will document setup. |

---

## Accumulated Context

### Architecture Notes
- Entry point: thin `src/main.rs` → calls into `src/lib.rs`
- CLI layer: `src/cli.rs` (clap 4 derive macros)
- Schema layer: `src/schema.rs` (structs: `DatabaseSchema`, `Table`, `Column`, `ForeignKey`, `PgEnum`) + `src/introspect/` module
- Codegen layer: `src/codegen.rs` (enum generation + model generation, wired in lib.rs)
- Output layer: `src/output.rs` (atomic idempotent file writer using tempfile)
- Full pipeline in `lib.rs::run()`: CLI args → connect → introspect → generate → write_output
- Internal schema representation is the contract between introspection and generation layers

### Security Requirements (Non-Negotiable)
- `DATABASE_URL` must NEVER appear in log output, error messages, panic strings, or `--help` value examples
- Use `clap`'s `env` attribute so value comes from environment without appearing in process arg list
- When wrapping sqlx errors with `with_context()`, never interpolate the connection URL

### Type Mapping Edge Cases to Remember
- PostgreSQL arrays: inner type requires `pg_type` catalog lookup — NOT string suffix matching (`_int4` etc.)
- `USER-DEFINED` data type in `information_schema`: requires secondary lookup to resolve actual enum name
- Enum value normalization: spaces → `_`, hyphens → `_`, leading digits → prefix with `_`, non-alphanumeric stripped

### Test Strategy
- `src/lib.rs` exposes all testable modules via `pub mod`
- Unit tests: type mapping (all 9 cases) + enum normalization (edge cases)
- Snapshot tests: `insta` crate, fixture schema → full generated output verified byte-for-byte

---

## Todos / Open Questions

- [x] Decide on fixture schema design for snapshot tests (Phase 6) — single rich fixture with 2 tables + 1 enum covering all 9 type cases ✓
- [ ] Confirm whether `generated.py` path convention is `app/models/generated.py` or configurable default
- [x] ~~Verify GitHub Actions secret name convention for `DATABASE_URL` (Phase 7)~~ — Phase 7 dropped
- [ ] Add README section documenting how consumers can set up CI with pg2pydantic

---

## Blockers

*None — v1 milestone complete.*

---

## Performance Metrics

| Phase | Plan | Duration | Tasks | Files |
|-------|------|----------|-------|-------|
| 01-project-foundation | 01 | 1min | 1 | 2 |
| 01-project-foundation | 02 | 2min | 2 | 3 |
| 02-schema-introspection | 01 | 1min | 2 | 2 |
| 02-schema-introspection | 02 | 1min | 2 | 1 |
| 02-schema-introspection | 03 | ~30min | 3 | 2 |
| 03-type-mapping | 01 | 2min | 2 | 3 |
| 03-type-mapping | 02 | 2min | 2 | 1 |
| 04-code-generation | 01 | 2min | 2 | 2 |
| 04-code-generation | 02 | 5min | 3 | 1 |
| 05-file-output | 01 | 2min | 2 | 4 |
| 06-testing | 01 | 2min | 1 | 2 |

---

*State initialized: 2026-02-24*
*Last updated: 2026-02-25 — v1 milestone complete (Phase 7 dropped)*
*Stopped at: v1 milestone complete — all 6 phases done, 88 tests passing, tool is production-ready*

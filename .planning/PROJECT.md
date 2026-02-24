# pg2pydantic

## What This Is

`pg2pydantic` is a Rust CLI tool that introspects a Supabase/PostgreSQL database schema and generates deterministic, production-grade Pydantic v2 models for use in a Flask application. It connects directly to the live database, queries PostgreSQL system catalogs, and emits a single `generated.py` file containing typed `Base`, `Create`, `Update`, and `Read` model variants for every table, plus `str, Enum` classes for every PostgreSQL enum type.

## Core Value

Eliminate schema drift between the database and Python models — the generated file is the single source of truth, enforced by CI.

## Requirements

### Validated

(None yet — ship to validate)

### Active

- [ ] Connect to PostgreSQL via `DATABASE_URL` (CLI arg or env var)
- [ ] Introspect tables, columns, primary keys, foreign keys, and enums from a specified schema (default: `public`)
- [ ] Map PostgreSQL types to Python types: uuid, int, float, bool, str, dict (json/jsonb), datetime, list[...] (arrays), and enum classes
- [ ] Generate four Pydantic model variants per table: `Base`, `Create`, `Update`, `Read`
- [ ] Generate `str, Enum` classes for PostgreSQL enum types
- [ ] Output is deterministic: tables sorted alphabetically, columns by ordinal position, imports sorted, consistent indentation (4 spaces)
- [ ] Atomic file write: generate to temp file, diff against existing, only overwrite if content changed
- [ ] CLI: `--database-url`, `--schema`, `--output` arguments; `DATABASE_URL` env var supported
- [ ] File header: `## AUTO-GENERATED FILE. DO NOT EDIT.`
- [ ] Unit tests: type mapping, enum normalization (invalid Python identifier handling)
- [ ] Snapshot tests (`insta`): generated model output for known schema fixtures
- [ ] CI integration: GitHub Actions runs the tool then `git diff --exit-code` to detect schema drift
- [ ] Security: `DATABASE_URL` never logged or interpolated into error messages

### Out of Scope

- Config file support (YAML/TOML) — deferred to v2, CLI args sufficient for v1
- Multi-schema support — v2 feature; single `--schema` flag covers the Supabase `public` schema use case
- Relationship-aware nested models — v2; FK fields generate as typed scalars only in v1
- OpenAPI spec generation — v3 feature
- Rust type generation — v3 feature
- OAuth / web UI — this is a CLI tool only
- Real-time / watch mode — out of scope, run explicitly before commit or in CI

## Context

- Project is a greenfield Rust CLI; only `src/main.rs` (stub) and `Cargo.toml` (empty deps) exist
- Target consumer is a Flask application using Pydantic v2 for request/response validation
- Supabase is Postgres under the hood; all introspection uses standard PostgreSQL system catalogs (`information_schema`, `pg_type`, `pg_enum`, `pg_namespace`)
- The codebase map identified several important pre-implementation concerns:
  - Dependencies not yet added to `Cargo.toml`
  - No `lib.rs` — needs to be created for testable module surface
  - `Cargo.lock` must be committed for binary crate reproducibility
  - `DATABASE_URL` should prefer env var over CLI flag to avoid process listing exposure
  - Array inner type detection requires `pg_type` catalog lookup (not string matching)
  - Enum value normalization must handle spaces, hyphens, leading digits, Unicode
  - `sqlx 0.8` preferred over planning doc's `0.7` (see CONCERNS.md)
  - `itertools` should only be added when a concrete need arises
  - Connection pool should use `max_connections(1)` for this CLI use case
  - Atomic file write should use `tempfile` crate rather than manual POSIX rename

## Constraints

- **Tech stack**: Rust 2024 edition, sqlx 0.8, tokio, clap 4, anyhow, serde — no runtime dependencies in the binary
- **Compatibility**: Must work against any PostgreSQL-compatible Supabase instance; no Supabase-specific APIs
- **Output**: Generated `generated.py` committed to version control; CI enforces no-drift via `git diff --exit-code`
- **Security**: Credentials must not appear in logs, error messages, or `--help` output values
- **Determinism**: Same schema → same output, byte-for-byte, every run

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| Commit generated.py to VCS | Enables CI diff-check for schema drift detection | — Pending |
| Use sqlx 0.8 (not 0.7 from planning doc) | 0.8 is current, 0.7 is behind; runtime queries not compile-time checked so migration is low-risk | — Pending |
| Prefer env var for DATABASE_URL | CLI `--database-url` flag exposes creds in `ps aux`; env var is safer | — Pending |
| Create lib.rs as module root | Without it, `cargo test --lib` has no surface area; all logic must be importable | — Pending |
| Use tempfile crate for atomic writes | Cross-platform; manual POSIX rename fails on Windows | — Pending |
| Skip itertools unless needed | Listed in planning doc but no concrete usage identified; adds compile time for no benefit | — Pending |

---
*Last updated: 2026-02-24 after initialization*

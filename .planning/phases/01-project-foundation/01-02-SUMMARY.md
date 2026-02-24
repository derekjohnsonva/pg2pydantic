---
phase: 01-project-foundation
plan: 02
subsystem: infra
tags: [rust, cargo, clap, sqlx, tokio, anyhow, cli, security]

# Dependency graph
requires:
  - phase: 01-project-foundation/01-01
    provides: Cargo.toml with all dependencies (sqlx, clap, tokio, anyhow)
provides:
  - src/lib.rs with pub mod cli; and pub async fn run() entry point
  - src/cli.rs with clap Cli struct (--database-url env=DATABASE_URL, --schema, --output)
  - src/main.rs thin entry point calling pg2pydantic::run()
  - Runnable pg2pydantic binary with --help, credential-safe error handling
  - SEC-01: no DATABASE_URL interpolation in any error message
affects: [02-schema-introspection, 03-type-mapping, 04-code-generation, 05-file-output, 06-testing]

# Tech tracking
tech-stack:
  added: []
  patterns:
    - "Thin main.rs pattern: main() delegates entirely to lib crate run() function"
    - "Static error context strings — never interpolate credentials with format!()"
    - "PgPoolOptions::new().max_connections(1) for short-lived CLI tool"
    - "clap env attribute reads DATABASE_URL from environment without process listing exposure"

key-files:
  created: [src/lib.rs, src/cli.rs]
  modified: [src/main.rs]

key-decisions:
  - "connect() is private async fn — keeps connection concern isolated from run()"
  - "with_context uses static string literal (not format!) to prevent credential leakage in stderr"
  - "main.rs uses eprintln!('Error: {e:#}') for full anyhow error chain display"
  - "std::process::exit(1) ensures non-zero exit code for CI failure detection"

patterns-established:
  - "SEC-01: with_context(|| 'static string') — never with_context(|| format!(...url...)) anywhere in codebase"
  - "CLI struct lives in src/cli.rs, pub use from lib.rs — all logic importable for testing"
  - "Thin main: zero business logic, just error→exit(1) mapping"

requirements-completed: [CONN-01, CONN-02, CONN-03, CONN-04, SEC-01]

# Metrics
duration: 2min
completed: 2026-02-24
---

# Phase 1 Plan 02: CLI Skeleton Summary

**Runnable `pg2pydantic` binary with `--help`, `DATABASE_URL` env var support, and credential-safe error handling — `SECRETPASSWORD` never appears in any error output**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-24T20:37:51Z
- **Completed:** 2026-02-24T20:39:33Z
- **Tasks:** 2
- **Files modified:** 3

## Accomplishments
- Created `src/lib.rs` as module root with `pub mod cli;`, `pub async fn run()`, and private `connect()` using `PgPoolOptions::new().max_connections(1)`
- Created `src/cli.rs` with clap derive `Cli` struct: `--database-url` (env = `DATABASE_URL`), `--schema` (default `public`), `--output` flags
- Updated `src/main.rs` to thin entry point delegating to `pg2pydantic::run()` with proper error display and `exit(1)`
- Enforced SEC-01: static error context string — `SECRETPASSWORD` confirmed absent from stderr via security check

## Task Commits

Each task was committed atomically:

1. **Task 1: Create src/lib.rs (module root + connect function)** - `674c88a` (feat)
2. **Task 2: Create src/cli.rs (clap Parser) and update src/main.rs (thin entry point)** - `8d59ff1` (feat)

**Plan metadata:** _(to be committed)_

## Files Created/Modified
- `src/lib.rs` - Module root: `pub mod cli`, `pub async fn run()`, private `connect()` with static error context
- `src/cli.rs` - Clap Parser struct with `database_url` (env=DATABASE_URL), `schema`, `output` fields
- `src/main.rs` - Thin entry point: `pg2pydantic::run()` → `eprintln!` + `exit(1)`

## Decisions Made
- `connect()` is a private async function — keeps the connection concern isolated and independently testable
- `with_context(|| "Failed to connect to database (check DATABASE_URL)")` uses static string literal; `format!()` would expose credentials
- `{e:#}` in `eprintln!` uses anyhow's alternate format to print the full error chain (all context layers)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- CLI skeleton complete — all three source files in their final structure
- `cargo run -- --help` shows `--database-url`, `--schema`, `--output` with `DATABASE_URL` env var reference
- Missing credential exits non-zero with a clean clap error (no panic)
- Wrong credential exits non-zero with static error message (credential not echoed)
- `cargo test --lib` runs clean — library surface exists for Phase 6 unit/snapshot tests
- Ready for Plan 03 (schema introspection query layer)

## Self-Check: PASSED

- ✅ `src/lib.rs` exists on disk
- ✅ `src/cli.rs` exists on disk
- ✅ `src/main.rs` exists on disk
- ✅ Commit `674c88a` confirmed in git log (Task 1)
- ✅ Commit `8d59ff1` confirmed in git log (Task 2)

---
*Phase: 01-project-foundation*
*Completed: 2026-02-24*

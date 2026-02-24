---
phase: 01-project-foundation
plan: 01
subsystem: infra
tags: [rust, cargo, sqlx, tokio, clap, serde, insta, postgres]

# Dependency graph
requires: []
provides:
  - Cargo.toml with all Phase 1 dependencies declared
  - Cargo.lock for reproducible builds
  - sqlx 0.8 with runtime-tokio + postgres + tls-native-tls features
  - clap 4 with derive + env features (DATABASE_URL env var support)
  - tokio 1 full, anyhow 1, serde 1 derive, insta 1 dev-dep
affects: [02-schema-introspection, 03-type-mapping, 04-code-generation, 05-file-output, 06-testing, 07-ci-integration]

# Tech tracking
tech-stack:
  added: [tokio 1, sqlx 0.8, anyhow 1, clap 4, serde 1, insta 1]
  patterns: [runtime queries (no query! macro so no DATABASE_URL at build time), env var for credentials (not CLI flag)]

key-files:
  created: [Cargo.lock]
  modified: [Cargo.toml]

key-decisions:
  - "sqlx 0.8 split feature flags: 'runtime-tokio' + 'tls-native-tls' (not the 0.7 combined alias)"
  - "clap 'env' feature is REQUIRED for #[arg(env)] to read from environment at runtime"
  - "No itertools — skip unless concrete usage arises (reduces compile time)"

patterns-established:
  - "Cargo feature flags: always use 0.8-form split flags for sqlx (runtime-tokio + tls-native-tls separate)"
  - "Dev build does not require live DATABASE_URL — runtime queries only, no query! macro"

requirements-completed: [CONN-01, CONN-02, CONN-03, CONN-04]

# Metrics
duration: 1min
completed: 2026-02-24
---

# Phase 1 Plan 01: Declare Cargo Dependencies Summary

**Cargo.toml configured with sqlx 0.8 (runtime-tokio + tls-native-tls), clap 4 (derive + env), tokio 1 full, anyhow 1, serde 1 derive, insta 1 dev-dep — cargo build succeeds without DATABASE_URL**

## Performance

- **Duration:** 1 min
- **Started:** 2026-02-24T20:34:58Z
- **Completed:** 2026-02-24T20:35:42Z
- **Tasks:** 1
- **Files modified:** 2

## Accomplishments
- Declared all five production dependencies (tokio, sqlx, anyhow, clap, serde) with correct versions and feature flags
- Added insta as dev-dependency for future snapshot tests
- Confirmed `cargo build` succeeds without a live `DATABASE_URL` (runtime queries, no `query!` macro)
- Generated and committed `Cargo.lock` for reproducible builds

## Task Commits

Each task was committed atomically:

1. **Task 1: Declare dependencies in Cargo.toml and verify clean build** - `e6c312a` (chore)

**Plan metadata:** _(to be committed)_

## Files Created/Modified
- `Cargo.toml` - All five production deps + insta dev-dep with correct feature flags
- `Cargo.lock` - Reproducible dependency resolution (59KB, new file)

## Decisions Made
- Used sqlx 0.8 split feature flags (`"runtime-tokio"` + `"tls-native-tls"` separately, NOT the legacy 0.7 `"runtime-tokio-native-tls"` combined form)
- Clap `"env"` feature explicitly included — silently breaks `#[arg(env = "DATABASE_URL")]` if omitted
- Excluded `itertools` per locked decision in STATE.md (no concrete usage in Phase 1)

## Deviations from Plan

None - plan executed exactly as written.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- All crate dependencies available for Phase 2 (Schema Introspection)
- sqlx postgres + TLS configured for Supabase connections
- Ready to implement `src/main.rs`, `src/lib.rs`, `src/cli.rs` in Phase 1 Plan 2

## Self-Check: PASSED

- ✅ `Cargo.toml` exists on disk
- ✅ `Cargo.lock` exists on disk
- ✅ Commit `e6c312a` confirmed in git log

---
*Phase: 01-project-foundation*
*Completed: 2026-02-24*

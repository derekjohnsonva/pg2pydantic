---
phase: 04-code-generation
plan: 01
subsystem: codegen
tags: [python, enum, code-generation, normalization]

# Dependency graph
requires:
  - phase: 03-type-mapping
    provides: to_pascal_case for enum class naming
  - phase: 02-schema-introspection
    provides: PgEnum struct with name and ordered variants
provides:
  - normalize_enum_variant() for Python identifier normalization
  - write_enums() for emitting class {Name}(str, Enum) blocks
  - codegen module declared in lib.rs
affects: [04-code-generation, 05-file-output]

# Tech tracking
tech-stack:
  added: []
  patterns: [std::fmt::Write for string building, trim-then-normalize pattern for identifier safety]

key-files:
  created: [src/codegen.rs]
  modified: [src/lib.rs]

key-decisions:
  - "Trim whitespace before normalization — spaces-only inputs produce '_' like empty string, hyphens-only produce underscores"
  - "write_enums is private fn — will be called by a public generate() entry point in a later plan"

patterns-established:
  - "Enum variant normalization: trim → spaces/hyphens to _ → strip non-alphanumeric → prefix _ for leading digit → _ if empty"
  - "Python output uses std::fmt::Write to a String buffer — unwrap is safe since String::write never fails"

requirements-completed: [GEN-05, GEN-06]

# Metrics
duration: 2min
completed: 2026-02-25
---

# Phase 4 Plan 01: Enum Class Generation Summary

**normalize_enum_variant() with 9 edge-case tests and write_enums() emitting class {Name}(str, Enum) blocks with PascalCase names and original PG variant values**

## Performance

- **Duration:** 2 min
- **Started:** 2026-02-25T04:09:47Z
- **Completed:** 2026-02-25T04:11:54Z
- **Tasks:** 2 (RED + GREEN; REFACTOR not needed)
- **Files modified:** 2

## Accomplishments
- `normalize_enum_variant()` handles all specified edge cases: spaces, hyphens, leading digits, non-alphanumeric, empty, whitespace-only
- `write_enums()` produces correct `class {PascalCase}(str, Enum):` blocks with normalized names and original PG values
- `pub mod codegen;` wired in lib.rs — codegen module is part of the crate
- 12 new tests added, 61 total tests pass

## Task Commits

Each TDD phase was committed atomically:

1. **RED: Failing tests** - `fcedf5e` (test) — 12 tests with todo!() stubs, all fail
2. **GREEN: Implementation** - `a94ed50` (feat) — normalize_enum_variant + write_enums implemented, all 61 tests pass

_No REFACTOR commit — implementation was already clean and minimal._

## Files Created/Modified
- `src/codegen.rs` - New codegen module with normalize_enum_variant(), write_enums(), and 12 unit tests
- `src/lib.rs` - Added `pub mod codegen;` forward declaration

## Decisions Made
- **Trim whitespace before normalization:** `"  "` (spaces-only) → `"_"` same as empty, while `"---"` (hyphens) → `"___"` preserving hyphens-as-underscores. Trimming is the natural interpretation — leading/trailing whitespace in PG enum variants is accidental, not meaningful.
- **write_enums is private:** It will be called by a public `generate()` function in a later plan that orchestrates all output sections (header, enums, models). No need to expose it now.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Whitespace-only variant normalization**
- **Found during:** GREEN phase (test `normalize_whitespace_only`)
- **Issue:** `"  "` → `"__"` but expected `"_"` — spaces becoming underscores without trimming first
- **Fix:** Added `.trim()` before character-by-character normalization
- **Files modified:** src/codegen.rs
- **Verification:** All 12 tests pass including whitespace-only case
- **Committed in:** a94ed50 (GREEN commit)

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** Minor — trimming whitespace before normalization is the correct behavior for enum variant names.

## Issues Encountered
None

## User Setup Required
None - no external service configuration required.

## Next Phase Readiness
- Enum generation complete, ready for 04-02 (Pydantic model class generation)
- `write_enums` is ready to be called from a top-level `generate()` function
- `codegen` module established as the home for all Python output logic

---
*Phase: 04-code-generation*
*Completed: 2026-02-25*

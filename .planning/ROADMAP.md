# Roadmap: pg2pydantic

**Created:** 2026-02-24
**Milestone:** v1 — Production-grade Pydantic model generation from PostgreSQL schema
**Core Value:** Eliminate schema drift between the database and Python models — the generated file is the single source of truth, enforced by CI.

---

## Phases

- [ ] **Phase 1: Project Foundation** - Working CLI skeleton with database connection and security controls
- [ ] **Phase 2: Schema Introspection** - Full PostgreSQL catalog queries producing an in-memory schema representation
- [ ] **Phase 3: Type Mapping** - Complete PostgreSQL → Python type resolution, including arrays, enums, and USER-DEFINED types
- [ ] **Phase 4: Code Generation** - Deterministic Python file output with all four model variants and enum classes
- [x] **Phase 5: File Output** - Atomic, idempotent file writing with directory creation (completed 2026-02-25)
- [x] **Phase 6: Testing** - Unit and snapshot test coverage for type mapping, normalization, and generated output (completed 2026-02-25)
- [ ] **Phase 7: CI Integration** - GitHub Actions workflow enforcing schema drift detection

---

## Progress

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 1. Project Foundation | 0/2 | Not started | - |
| 2. Schema Introspection | 0/3 | Not started | - |
| 3. Type Mapping | 0/2 | Not started | - |
| 4. Code Generation | 0/2 | Not started | - |
| 5. File Output | 1/1 | Complete    | 2026-02-25 |
| 6. Testing | 0/? | Complete    | 2026-02-25 |
| 7. CI Integration | 0/? | Not started | - |

---

## Phase Details

### Phase 1: Project Foundation
**Goal**: The tool can be invoked from the command line, connect to a PostgreSQL database, and handle credentials securely — providing the runnable skeleton every subsequent phase builds on.
**Depends on**: Nothing (first phase)
**Requirements**: CONN-01, CONN-02, CONN-03, CONN-04, SEC-01
**Success Criteria** (what must be TRUE):
  1. Running `pg2pydantic --help` prints usage with `--database-url`, `--schema`, and `--output` flags documented
  2. Running with `DATABASE_URL` set (no flag) connects to PostgreSQL and exits cleanly; `DATABASE_URL` value never appears in any error output
  3. Running with `--database-url` as a CLI flag connects successfully; the value is not echoed in logs or `--help` output
  4. Running without any database credential exits with a clear, credential-safe error message (not a panic)
  5. `cargo build` succeeds with all dependencies declared; `Cargo.lock` is committed
**Plans**: 2 plans

Plans:
- [ ] 01-01-PLAN.md — Declare Cargo dependencies and verify clean build
- [ ] 01-02-PLAN.md — Create lib.rs, cli.rs, and wire main.rs with connection + security

### Phase 2: Schema Introspection
**Goal**: The tool can query a live PostgreSQL database and produce a complete, structured in-memory representation of its tables, columns, constraints, and enum types.
**Depends on**: Phase 1
**Requirements**: INTR-01, INTR-02, INTR-03, INTR-04
**Success Criteria** (what must be TRUE):
  1. Given a database with known tables, the tool correctly reports every column name, data type, nullability, and ordinal position
  2. Primary key columns are correctly identified for all tables in the target schema
  3. Foreign key relationships (source column → referenced table + column) are correctly captured
  4. PostgreSQL enum types and their ordered variant lists are fully represented in the in-memory schema
**Plans**: 3 plans

Plans:
- [ ] 02-01-PLAN.md — Define clean schema types (DatabaseSchema, Table, Column, ForeignKey, PgEnum) and wire pub mod declarations in lib.rs
- [ ] 02-02-PLAN.md — TDD: implement assembly functions in introspect.rs with unit tests (pure Rust, no DB required)
- [ ] 02-03-PLAN.md — SQL query layer (4 fetch functions + pub async fn introspect()) wired into run() with human verification

### Phase 3: Type Mapping
**Goal**: Every PostgreSQL column type encountered in practice maps to a correct, importable Python type annotation — including composite cases like arrays and USER-DEFINED enum types.
**Depends on**: Phase 2
**Requirements**: TYPE-01, TYPE-02, TYPE-03, TYPE-04, TYPE-05, TYPE-06, TYPE-07, TYPE-08, TYPE-09
**Success Criteria** (what must be TRUE):
  1. A `uuid` column maps to `uuid.UUID`; integer variants map to `int`; float variants map to `float`; boolean maps to `bool`
  2. Text variants (`text`, `varchar`, `character varying`, `char`) all map to `str`; JSON/JSONB maps to `dict`
  3. All timestamp variants (with/without timezone, date, time) map to `datetime.datetime`
  4. A PostgreSQL array column (e.g., `integer[]`) maps to `list[int]` with inner type resolved via `pg_type` catalog lookup — not string matching
  5. A `USER-DEFINED` column backed by a PostgreSQL enum resolves to the correct generated enum class name
**Plans**: 2 plans

Plans:
- [ ] 03-01-PLAN.md — Add array element type introspection query and update DatabaseSchema
- [ ] 03-02-PLAN.md — TDD: Create typemap.rs with pure mapping functions (all 9 TYPE requirements)

### Phase 4: Code Generation
**Goal**: Given the in-memory schema representation, the tool emits a syntactically valid, correctly structured Python file containing all model variants and enum classes in deterministic order.
**Depends on**: Phase 3
**Requirements**: GEN-01, GEN-02, GEN-03, GEN-04, GEN-05, GEN-06, GEN-07, GEN-08, GEN-09
**Success Criteria** (what must be TRUE):
  1. Each table produces four classes: `{Table}Base` (all fields), `{Table}Create` (no PK/default fields), `{Table}Update` (all fields as `Optional[T] = None`), `{Table}Read` (all fields including PK)
  2. Each PostgreSQL enum type produces a `class {EnumName}(str, Enum)` with variant names that are valid Python identifiers (spaces/hyphens → `_`, leading digits prefixed with `_`, non-alphanumeric stripped)
  3. The generated file opens with `## AUTO-GENERATED FILE. DO NOT EDIT.` and has a correct, minimal, sorted import block
  4. Tables are ordered alphabetically in the output; columns within each table appear in ordinal position order
  5. Running the tool twice against the same schema produces byte-for-byte identical output
**Plans**: 2 plans

Plans:
- [ ] 04-01-PLAN.md — TDD: Enum class generation with variant normalization (GEN-05, GEN-06)
- [ ] 04-02-PLAN.md — TDD: Full Python file generation with model variants, imports, and header (GEN-01 through GEN-04, GEN-07 through GEN-09)

### Phase 5: File Output
**Goal**: The tool writes its output atomically and idempotently — never corrupting a partially-written file, never rewriting an unchanged file, and never failing because the target directory doesn't exist.
**Depends on**: Phase 4
**Requirements**: FILE-01, FILE-02, FILE-03
**Success Criteria** (what must be TRUE):
  1. If the output file already exists and the generated content is identical, the tool exits without modifying the file (timestamp unchanged)
  2. If the output file doesn't exist, or content differs, the new file is written atomically via the `tempfile` crate — a partial write cannot leave a corrupt file
  3. If the output directory does not exist, the tool creates it automatically before writing
**Plans**: 1 plan

Plans:
- [ ] 05-01-PLAN.md — Add tempfile dependency, create output.rs (atomic/idempotent writer), wire full CLI pipeline in lib.rs

### Phase 6: Testing
**Goal**: The type mapping, enum normalization, and code generation logic are covered by automated tests that will catch regressions before they reach CI.
**Depends on**: Phase 4 (generation logic exists to be tested)
**Requirements**: TEST-01, TEST-02, TEST-03
**Success Criteria** (what must be TRUE):
  1. `cargo test` passes with unit tests covering all 9 PostgreSQL → Python type mapping cases (including arrays and USER-DEFINED)
  2. `cargo test` passes with unit tests covering enum value normalization edge cases: spaces, hyphens, leading digits, and Unicode characters
  3. `cargo test` passes with `insta` snapshot tests that verify the full generated output for at least one known fixture schema — any change to generation logic causes a snapshot diff
**Plans**: 1 plan

Plans:
- [ ] 06-01-PLAN.md — Add insta snapshot tests with rich fixture schema exercising all type cases (TEST-01/02 already covered by existing tests)

### Phase 7: CI Integration
**Goal**: Every push to the repository automatically validates that the committed `generated.py` matches what the tool would produce today — making schema drift impossible to miss.
**Depends on**: Phase 6 (tests pass before CI is wired)
**Requirements**: CI-01
**Success Criteria** (what must be TRUE):
  1. A GitHub Actions workflow exists that runs `pg2pydantic` against the real database and then asserts `git diff --exit-code` — the job fails if the committed `generated.py` is stale
  2. The CI workflow connects via `DATABASE_URL` set as a GitHub Actions secret — the value is never printed in workflow logs
  3. A deliberate schema change (add a column) causes the CI job to fail until `generated.py` is regenerated and committed
**Plans**: TBD

---

## Requirement Coverage

| Requirement | Phase |
|-------------|-------|
| CONN-01 | Phase 1 |
| CONN-02 | Phase 1 |
| CONN-03 | Phase 1 |
| CONN-04 | Phase 1 |
| SEC-01 | Phase 1 |
| INTR-01 | Phase 2 |
| INTR-02 | Phase 2 |
| INTR-03 | Phase 2 |
| INTR-04 | Phase 2 |
| TYPE-01 | Phase 3 |
| TYPE-02 | Phase 3 |
| TYPE-03 | Phase 3 |
| TYPE-04 | Phase 3 |
| TYPE-05 | Phase 3 |
| TYPE-06 | Phase 3 |
| TYPE-07 | Phase 3 |
| TYPE-08 | Phase 3 |
| TYPE-09 | Phase 3 |
| GEN-01 | Phase 4 |
| GEN-02 | Phase 4 |
| GEN-03 | Phase 4 |
| GEN-04 | Phase 4 |
| GEN-05 | Phase 4 |
| GEN-06 | Phase 4 |
| GEN-07 | Phase 4 |
| GEN-08 | Phase 4 |
| GEN-09 | Phase 4 |
| FILE-01 | Phase 5 |
| FILE-02 | Phase 5 |
| FILE-03 | Phase 5 |
| TEST-01 | Phase 6 |
| TEST-02 | Phase 6 |
| TEST-03 | Phase 6 |
| CI-01 | Phase 7 |

**Coverage: 34/34 v1 requirements mapped ✓**

---

*Roadmap created: 2026-02-24*

# Requirements: pg2pydantic

**Defined:** 2026-02-24
**Core Value:** Eliminate schema drift between the database and Python models — the generated file is the single source of truth, enforced by CI.

## v1 Requirements

### Database Connectivity

- [x] **CONN-01**: Tool connects to PostgreSQL via `DATABASE_URL` environment variable
- [x] **CONN-02**: Tool accepts `--database-url` CLI flag as alternative credential source
- [x] **CONN-03**: Tool accepts `--schema` flag to specify target schema (default: `public`)
- [x] **CONN-04**: Tool accepts `--output` flag for generated file path

### Schema Introspection

- [x] **INTR-01**: Introspects tables and columns (name, data type, nullability, default presence, ordinal position)
- [x] **INTR-02**: Introspects primary key constraints per table
- [x] **INTR-03**: Introspects foreign key relationships (column → referenced table + column)
- [x] **INTR-04**: Introspects PostgreSQL enum types and their ordered variants

### Type Mapping

- [x] **TYPE-01**: Maps `uuid` → `uuid.UUID`
- [x] **TYPE-02**: Maps `integer` / `bigint` / `smallint` → `int`
- [x] **TYPE-03**: Maps `numeric` / `double precision` / `real` → `float`
- [x] **TYPE-04**: Maps `boolean` → `bool`
- [x] **TYPE-05**: Maps `text` / `varchar` / `character varying` / `char` → `str`
- [x] **TYPE-06**: Maps `json` / `jsonb` → `dict`
- [x] **TYPE-07**: Maps all `timestamp` variants (with/without timezone, date, time) → `datetime.datetime`
- [x] **TYPE-08**: Maps PostgreSQL arrays → `list[<inner_type>]` with inner type resolved via `pg_type` catalog lookup
- [x] **TYPE-09**: Maps `USER-DEFINED` types to the corresponding generated enum class name

### Code Generation

- [x] **GEN-01**: Generates `{Table}Base` model containing all fields
- [x] **GEN-02**: Generates `{Table}Create` model excluding primary key columns and columns with defaults
- [x] **GEN-03**: Generates `{Table}Update` model with all fields wrapped as `Optional[T] = None`
- [x] **GEN-04**: Generates `{Table}Read` model including all fields (including PK)
- [x] **GEN-05**: Generates `class {EnumName}(str, Enum)` for each PostgreSQL enum type
- [x] **GEN-06**: Enum variant names are normalized to valid Python identifiers (spaces → `_`, hyphens → `_`, leading digits prefixed with `_`, non-alphanumeric stripped)
- [x] **GEN-07**: Output file begins with `## AUTO-GENERATED FILE. DO NOT EDIT.` header comment
- [x] **GEN-08**: Output includes correct and minimal Python imports (uuid, datetime, Enum, BaseModel, Optional, etc.) — sorted
- [x] **GEN-09**: Tables sorted alphabetically; columns sorted by ordinal position within each table

### File Output

- [x] **FILE-01**: Writes output atomically (temp file → rename) using the `tempfile` crate for cross-platform safety
- [x] **FILE-02**: Compares generated content to existing output file; skips write if content is identical
- [x] **FILE-03**: Creates output directory if it does not already exist

### Testing

- [x] **TEST-01**: Unit tests cover all PostgreSQL → Python type mapping cases
- [x] **TEST-02**: Unit tests cover enum value normalization edge cases (spaces, hyphens, leading digits, Unicode)
- [x] **TEST-03**: Snapshot tests using `insta` crate verify generated model output for known fixture schemas

### CI Integration

- [ ] ~~**CI-01**: GitHub Actions workflow runs `pg2pydantic` against the real database then asserts `git diff --exit-code` to detect schema drift~~ — **Deferred:** CI is the consumer's responsibility. README will document setup.

### Security

- [x] **SEC-01**: `DATABASE_URL` value is never interpolated into log output, error messages, or panic strings

## v2 Requirements

### Configuration

- **CFG-01**: YAML or TOML config file support for persistent output customization (schema, output path, field overrides)
- **CFG-02**: Per-table field exclusion list (exclude internal audit columns from generated models)

### Multi-Schema

- **MSCH-01**: `--schema` flag accepts multiple schema names
- **MSCH-02**: Generated models use namespace-qualified type names when schemas conflict

### Advanced Generation

- **ADV-01**: Relationship-aware nested models (FK fields expand to typed sub-models)
- **ADV-02**: Composite primary key support
- **ADV-03**: JSON schema export from generated models

### Extensibility

- **EXT-01**: Plugin interface for additional output targets (OpenAPI spec, Rust types)

## Out of Scope

| Feature | Reason |
|---------|--------|
| OpenAPI spec generation | v3 feature; requires relationship modeling first |
| Rust type generation | v3 feature |
| Watch mode / daemon | CLI is run explicitly; real-time watching adds complexity for marginal value |
| Web UI or API | This is a CLI tool only |
| OAuth or authentication UI | Not applicable |
| Real Supabase SDK integration | Introspection uses standard PostgreSQL catalogs; no Supabase-specific API needed |
| Docker integration tests | Desirable but deferred; unit + snapshot tests sufficient for v1 |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| CONN-01 | Phase 1 — Project Foundation | Complete |
| CONN-02 | Phase 1 — Project Foundation | Complete |
| CONN-03 | Phase 1 — Project Foundation | Complete |
| CONN-04 | Phase 1 — Project Foundation | Complete |
| SEC-01 | Phase 1 — Project Foundation | Complete |
| INTR-01 | Phase 2 — Schema Introspection | Complete |
| INTR-02 | Phase 2 — Schema Introspection | Complete |
| INTR-03 | Phase 2 — Schema Introspection | Complete |
| INTR-04 | Phase 2 — Schema Introspection | Complete |
| TYPE-01 | Phase 3 — Type Mapping | Complete |
| TYPE-02 | Phase 3 — Type Mapping | Complete |
| TYPE-03 | Phase 3 — Type Mapping | Complete |
| TYPE-04 | Phase 3 — Type Mapping | Complete |
| TYPE-05 | Phase 3 — Type Mapping | Complete |
| TYPE-06 | Phase 3 — Type Mapping | Complete |
| TYPE-07 | Phase 3 — Type Mapping | Complete |
| TYPE-08 | Phase 3 — Type Mapping | Complete |
| TYPE-09 | Phase 3 — Type Mapping | Complete |
| GEN-01 | Phase 4 — Code Generation | Complete |
| GEN-02 | Phase 4 — Code Generation | Complete |
| GEN-03 | Phase 4 — Code Generation | Complete |
| GEN-04 | Phase 4 — Code Generation | Complete |
| GEN-05 | Phase 4 — Code Generation | Complete |
| GEN-06 | Phase 4 — Code Generation | Complete |
| GEN-07 | Phase 4 — Code Generation | Complete |
| GEN-08 | Phase 4 — Code Generation | Complete |
| GEN-09 | Phase 4 — Code Generation | Complete |
| FILE-01 | Phase 5 — File Output | Complete |
| FILE-02 | Phase 5 — File Output | Complete |
| FILE-03 | Phase 5 — File Output | Complete |
| TEST-01 | Phase 6 — Testing | Complete |
| TEST-02 | Phase 6 — Testing | Complete |
| TEST-03 | Phase 6 — Testing | Complete |
| CI-01 | ~~Phase 7 — CI Integration~~ | Deferred |

**Coverage:**
- v1 requirements: 33 complete, 1 deferred (CI-01)
- All implementation requirements satisfied ✓

---
*Requirements defined: 2026-02-24*
*Last updated: 2026-02-25 — Phase 7 dropped, CI-01 deferred (consumer responsibility)*

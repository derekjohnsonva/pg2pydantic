## pg2pydantic — Production Planning Document

## Overview

`pg2pydantic` is a Rust CLI tool that introspects a Supabase Postgres database and generates deterministic, production-grade Pydantic models for use in a Flask application.

Supabase is built on PostgreSQL, so this tool operates directly against PostgreSQL system catalogs.

### Goals

- Generate Pydantic models directly from live DB schema
- Eliminate schema drift between database and Python models
- Enforce correctness in CI
- Support enums, foreign keys, UUIDs, JSONB, arrays
- Produce deterministic output
- Remain framework-agnostic (Flask compatible)
- Be extensible (future OpenAPI, Rust types, etc.)

---

## High-Level Architecture

```
Supabase (Postgres)
        ↓
Rust CLI (pg2pydantic)
        ↓
Schema Introspection Layer
        ↓
Internal Schema Representation
        ↓
Python Code Generator
        ↓
app/models/generated.py
```

---

## Project Structure

```
tools/
  pg2pydantic/
    Cargo.toml
    src/
      main.rs
      cli.rs
      schema.rs
      introspect/
        mod.rs
        tables.rs
        enums.rs
        constraints.rs
      generator/
        mod.rs
        python.rs

app/
  models/
    generated.py
```

Generated file must contain:

```python
## AUTO-GENERATED FILE. DO NOT EDIT.
```

---

## Dependencies

```toml
[dependencies]
tokio = { version = "1", features = ["full"] }
sqlx = { version = "0.7", features = ["runtime-tokio", "postgres"] }
anyhow = "1"
clap = { version = "4", features = ["derive"] }
itertools = "0.12"
serde = { version = "1", features = ["derive"] }
```

Optional (testing):

```toml
insta = "1"
```

---

## Core Design Principle

Separate:

1. Database introspection
2. Internal schema modeling
3. Code generation

This makes the system testable, extensible, and maintainable.

---

## Internal Schema Representation

```rust
pub struct DatabaseSchema {
    pub tables: Vec<Table>,
    pub enums: Vec<PgEnum>,
}

pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
    pub foreign_keys: Vec<ForeignKey>,
}

pub struct Column {
    pub name: String,
    pub data_type: String,
    pub is_nullable: bool,
    pub is_primary: bool,
    pub has_default: bool,
}

pub struct ForeignKey {
    pub column: String,
    pub references_table: String,
    pub references_column: String,
}

pub struct PgEnum {
    pub name: String,
    pub variants: Vec<String>,
}
```

This layer must be completely independent of Python.

---

## Schema Introspection Plan

## 1. Tables & Columns

Query:

```sql
SELECT
    table_name,
    column_name,
    data_type,
    is_nullable,
    column_default,
    ordinal_position
FROM information_schema.columns
WHERE table_schema = $1
ORDER BY table_name, ordinal_position;
```

Capture:

- column name
- postgres type
- nullability
- default presence
- ordering

---

## 2. Primary Keys

```sql
SELECT
    kcu.table_name,
    kcu.column_name
FROM information_schema.table_constraints tc
JOIN information_schema.key_column_usage kcu
  ON tc.constraint_name = kcu.constraint_name
WHERE tc.constraint_type = 'PRIMARY KEY'
AND tc.table_schema = $1;
```

---

## 3. Foreign Keys

```sql
SELECT
    tc.table_name,
    kcu.column_name,
    ccu.table_name AS foreign_table_name,
    ccu.column_name AS foreign_column_name
FROM information_schema.table_constraints tc
JOIN information_schema.key_column_usage kcu
  ON tc.constraint_name = kcu.constraint_name
JOIN information_schema.constraint_column_usage ccu
  ON ccu.constraint_name = tc.constraint_name
WHERE constraint_type = 'FOREIGN KEY'
AND tc.table_schema = $1;
```

---

## 4. Enums

```sql
SELECT
    t.typname AS enum_name,
    e.enumlabel AS enum_value
FROM pg_type t
JOIN pg_enum e ON t.oid = e.enumtypid
JOIN pg_namespace n ON n.oid = t.typnamespace
WHERE n.nspname = $1
ORDER BY enum_name, e.enumsortorder;
```

Group enum values by enum_name.

---

## Type Mapping Strategy

| Postgres Type               | Python Type       |
| --------------------------- | ----------------- |
| uuid                        | uuid.UUID         |
| integer / bigint / smallint | int               |
| numeric / double precision  | float             |
| boolean                     | bool              |
| text / varchar              | str               |
| json / jsonb                | dict              |
| timestamp (any)             | datetime.datetime |
| ARRAY                       | list[...]         |
| enum                        | EnumClassName     |

Implementation must:

- Detect enum types before fallback
- Support array inner type detection (pg_type lookup)
- Be deterministic

---

## Generated Model Strategy

For each table generate:

- `{Table}Base`
- `{Table}Create`
- `{Table}Update`
- `{Table}Read`

## Rules

### Base

All fields.

### Create

Exclude:

- Primary keys
- Columns with defaults

### Update

All fields optional.

### Read

Include all fields including PK.

---

## Enum Generation

Example:

```python
class StatusEnum(str, Enum):
    ACTIVE = "ACTIVE"
    INACTIVE = "INACTIVE"
```

Requirements:

- Deterministic ordering
- Valid Python identifiers
- Handle enum values with spaces or symbols

---

## Deterministic Output Requirements

To avoid CI instability:

- Sort tables alphabetically
- Sort columns by ordinal_position
- Sort imports
- Consistent indentation (4 spaces)
- Stable casing rules

---

## File Generation Strategy

1. Generate full output string
2. Compare to existing file (if exists)
3. Only overwrite if content differs
4. Write atomically (temp file → rename)

---

## CLI Interface

```bash
pg2pydantic \
  --database-url $DATABASE_URL \
  --schema public \
  --output app/models/generated.py
```

Clap definition:

```rust
#[derive(Parser)]
struct Cli {
    #[arg(long)]
    database_url: String,

    #[arg(long, default_value = "public")]
    schema: String,

    #[arg(long)]
    output: String,
}
```

---

## CI Enforcement Plan

In GitHub Actions:

```yaml
- name: Generate models
  run: cargo run -- --database-url $DATABASE_URL --output app/models/generated.py

- name: Ensure no diff
  run: git diff --exit-code
```

If schema changed and models not updated → CI fails.

---

## Testing Strategy

## Unit Tests

- Type mapping tests
- Enum normalization tests
- Model generation formatting tests

## Snapshot Tests

Using `insta`:

```rust
insta::assert_debug_snapshot!(schema);
```

Schema changes → snapshot diff.

---

## Advanced Features (Future Phases)

### Phase 2

- Relationship-aware nested models
- Composite primary keys
- Config file support (YAML or TOML)
- JSON schema export
- Support multiple schemas

### Phase 3

- Generate typed Supabase client wrapper
- OpenAPI spec generation
- Rust type generation
- Migration diff tool

---

## Security Considerations

- Do not log full DATABASE_URL
- Support env var injection
- Avoid storing credentials in code
- Support read-only database role

---

## Operational Guidelines

- Generated file must never be manually edited
- Regenerate models after DB migrations
- Run tool locally before committing schema changes
- Add pre-commit hook (optional)

---

## Epics Breakdown

**Epic 1: Core Schema Introspection**
- Query PostgreSQL system catalogs for tables, columns, primary keys, foreign keys, and enums
- Build internal schema representation layer
- Support all basic PostgreSQL types (UUID, numeric, boolean, text, json, timestamps, arrays)

**Epic 2: Python Code Generation Engine**
- Generate deterministic Pydantic models with Base/Create/Update/Read variants
- Handle type mapping between PostgreSQL and Python
- Ensure consistent formatting and sorting for CI stability

**Epic 3: CLI Interface & Configuration**
- Implement clap-based CLI with database URL, schema, and output parameters
- Add atomic file generation with diff checking
- Support environment variable injection for security

**Epic 4: CI/CD Integration & Testing**
- Implement GitHub Actions workflow for model generation
- Add snapshot testing with insta crate
- Create unit tests for type mapping and enum normalization

**Epic 5: Advanced Features & Extensibility**
- Relationship-aware nested models
- Composite primary keys
- JSON schema export
- Multi-schema support
- Future OpenAPI/Rust type generation

**Epic 6: Security & Operational Guidelines**
- Read-only database role support
- Credential handling best practices
- Pre-commit hooks and local regeneration workflows
- Generated file protection mechanisms

## Definition of Done (MVP)

The tool is production-ready when:

- Tables generate correctly
- Enums generate correctly
- UUID / JSONB / timestamps handled
- Create/Update/Read models generated
- Deterministic output confirmed
- CI fails on schema drift

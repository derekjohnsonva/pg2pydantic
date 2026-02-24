# Phase 2: Schema Introspection - Research

**Researched:** 2026-02-24
**Domain:** PostgreSQL catalog introspection via sqlx 0.8 runtime queries
**Confidence:** HIGH

---

## Summary

Phase 2 queries four PostgreSQL catalog sources to build an in-memory schema representation. The data is available through a mix of `information_schema` (standard SQL, schema-filtered, permission-aware) and `pg_catalog` (PostgreSQL-specific, required for enum variants and array element types). Both can be queried at runtime using `sqlx::query_as` with `#[derive(sqlx::FromRow)]` structs — no compile-time `DATABASE_URL` required.

The four queries are logically independent and should be run concurrently via `tokio::join!` (already decided in STATE.md). Each query maps to exactly one requirement: INTR-01 (columns), INTR-02 (primary keys), INTR-03 (foreign keys), INTR-04 (enum types + variants). The assembly step (joining query results into `DatabaseSchema`) is sequential, cheap, and happens after all four queries complete.

The critical design choice is the split between the **raw query row structs** (what sqlx maps to, stored in `src/introspect.rs`) and the **clean schema representation** (what the generator consumes, stored in `src/schema.rs`). The raw structs mirror query column names exactly; the clean structs are ergonomic Rust types. An assembly function converts raw → clean.

**Primary recommendation:** Use `sqlx::query_as::<_, RawRow>(&sql).fetch_all(&pool).await?` with `#[derive(sqlx::FromRow)]` on private raw structs, then assemble into public `schema.rs` types. This approach compiles without `DATABASE_URL`, keeps query SQL readable, and handles nullability naturally through `Option<T>` fields.

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| INTR-01 | Introspects tables and columns (name, data type, nullability, default presence, ordinal position) | `information_schema.columns` filtered by `table_schema = $1` and `table_type = 'BASE TABLE'` via join with `information_schema.tables` |
| INTR-02 | Introspects primary key constraints per table | `information_schema.table_constraints` + `information_schema.key_column_usage` joined on constraint_name, filtered to `constraint_type = 'PRIMARY KEY'` |
| INTR-03 | Introspects foreign key relationships (column → referenced table + column) | `information_schema.key_column_usage` + `information_schema.referential_constraints` + second join back to `key_column_usage` for referenced column |
| INTR-04 | Introspects PostgreSQL enum types and their ordered variants | `pg_catalog.pg_type` (typtype = 'e') joined with `pg_catalog.pg_enum` ordered by `enumsortorder`, filtered to target schema via `pg_catalog.pg_namespace` |
</phase_requirements>

---

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| sqlx | 0.8.6 | Runtime async SQL queries, `FromRow` derive | Already declared; runtime queries need no DATABASE_URL at build time |
| tokio | 1 | Async runtime, `tokio::join!` for concurrent queries | Already declared; the only async runtime in use |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| anyhow | 1 | Error wrapping with `.with_context()` | Wrap every sqlx error with a static context string (SEC-01 pattern) |

### No New Dependencies

Phase 2 requires **zero new crate dependencies**. All needed tools are already in `Cargo.toml`.

---

## Architecture Patterns

### Recommended Module Structure

```
src/
├── lib.rs              # Add: pub mod schema; pub mod introspect;
├── cli.rs              # Unchanged
├── main.rs             # Unchanged
├── schema.rs           # Public types: DatabaseSchema, Table, Column, ForeignKey, PgEnum
└── introspect.rs       # pub async fn introspect(pool, schema) -> Result<DatabaseSchema>
                        # Private raw row structs + SQL constants
```

**Do NOT create `src/introspect/` as a subdirectory in Phase 2.** The STATE.md mentions that path as a future possibility, but a single `introspect.rs` is simpler and sufficient until Phase 2 is proven. The generator layer (`src/generator/`) is a Phase 4 concern.

### Pattern 1: Raw Row Struct → Clean Schema Struct

**What:** Define private raw structs with field names matching SQL column aliases. After fetching, assemble into the clean public types from `schema.rs`.

**When to use:** Every query in this phase.

```rust
// Source: docs.rs/sqlx/0.8.6/sqlx/fn.query_as.html (verified)
// In src/introspect.rs

#[derive(sqlx::FromRow)]
struct RawColumn {
    table_name: String,
    column_name: String,
    data_type: String,
    udt_name: String,             // actual PG type name (e.g., "int4", "_text")
    is_nullable: String,          // "YES" or "NO"
    column_default: Option<String>,
    ordinal_position: i32,
}
```

**Key rule:** `#[derive(sqlx::FromRow)]` maps column names by exact match. If the SQL aliases a column as `foo_bar`, the struct field must be `foo_bar`. Use `AS` in SQL to rename rather than `#[sqlx(rename)]` — keeps the SQL as the single source of truth.

### Pattern 2: Concurrent Query Execution

**What:** Run all four introspection queries in parallel using `tokio::join!`.

**When to use:** The four queries are independent — no query result feeds another (except the assembly step).

```rust
// Source: STATE.md locked decision
pub async fn introspect(pool: &sqlx::PgPool, schema: &str) -> Result<DatabaseSchema> {
    let (columns, pks, fks, enums) = tokio::join!(
        fetch_columns(pool, schema),
        fetch_primary_keys(pool, schema),
        fetch_foreign_keys(pool, schema),
        fetch_enums(pool, schema),
    );
    let columns = columns.with_context(|| "Failed to introspect columns")?;
    let pks = pks.with_context(|| "Failed to introspect primary keys")?;
    let fks = fks.with_context(|| "Failed to introspect foreign keys")?;
    let enums = enums.with_context(|| "Failed to introspect enum types")?;
    assemble(columns, pks, fks, enums)
}
```

**SEC-01 compliance:** `.with_context(|| "static string")` — never interpolate `schema` or any credential in context strings.

### Pattern 3: Schema-Parameterized Queries

**What:** Every query takes `schema: &str` as a bind parameter (`$1`).

**Why:** Prevents SQL injection; supports non-`public` schemas (CONN-03 requirement).

```rust
// Source: docs.rs/sqlx/0.8.6/sqlx/fn.query_as.html (verified)
async fn fetch_columns(pool: &sqlx::PgPool, schema: &str) -> Result<Vec<RawColumn>> {
    sqlx::query_as::<_, RawColumn>(SQL_COLUMNS)
        .bind(schema)
        .fetch_all(pool)
        .await
        .with_context(|| "Failed to query information_schema.columns")
}
```

### Pattern 4: Clean Public Schema Types

**What:** The types in `schema.rs` are what downstream phases consume. They are clean, ergonomic, and have no sqlx dependencies.

```rust
// In src/schema.rs

#[derive(Debug, Clone)]
pub struct DatabaseSchema {
    pub tables: Vec<Table>,
    pub enums: Vec<PgEnum>,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
    pub primary_key: Vec<String>,      // column names, in constraint order
    pub foreign_keys: Vec<ForeignKey>,
}

#[derive(Debug, Clone)]
pub struct Column {
    pub name: String,
    pub data_type: String,             // raw PG type string from information_schema
    pub udt_name: String,              // underlying PG type name (for USER-DEFINED + arrays)
    pub is_nullable: bool,
    pub has_default: bool,             // true if column_default IS NOT NULL
    pub ordinal_position: i32,
}

#[derive(Debug, Clone)]
pub struct ForeignKey {
    pub column_name: String,
    pub referenced_table: String,
    pub referenced_column: String,
}

#[derive(Debug, Clone)]
pub struct PgEnum {
    pub name: String,
    pub variants: Vec<String>,         // ordered by enumsortorder ASC
}
```

### Anti-Patterns to Avoid

- **Using `query!` macro:** Requires `DATABASE_URL` at compile time. The locked decision (STATE.md) is runtime queries only.
- **Using `query_as!` macro:** Same problem — needs compile-time database connection for type inference.
- **Parsing `is_nullable` as `bool` from information_schema:** `information_schema.columns.is_nullable` is a `character_data` ("YES"/"NO"), NOT a PostgreSQL boolean. Use `String` in the raw struct, convert in assembly.
- **Using `udt_name` for display:** `udt_name` uses internal PG names (`int4`, `float8`, `_text`). This is the raw material for Phase 3 type mapping — do not transform it in Phase 2.
- **Ordering enum variants by OID or label:** Order by `enumsortorder ASC`, not `oid` or `enumlabel`. This is the canonical ordering PostgreSQL uses.

---

## Exact SQL Queries

These are the four queries to implement, verified against PostgreSQL 18 official documentation.

### Query 1: Columns (INTR-01)

Source: `information_schema.columns` + `information_schema.tables`

```sql
-- Source: https://www.postgresql.org/docs/current/infoschema-columns.html
SELECT
    c.table_name,
    c.column_name,
    c.data_type,
    c.udt_name,
    c.is_nullable,
    c.column_default,
    c.ordinal_position
FROM information_schema.columns c
JOIN information_schema.tables t
    ON t.table_schema = c.table_schema
    AND t.table_name = c.table_name
WHERE c.table_schema = $1
    AND t.table_type = 'BASE TABLE'
ORDER BY c.table_name, c.ordinal_position
```

**Why `JOIN tables`:** Filters out views — `information_schema.columns` includes view columns, which we don't want.

**Key fields:**
- `data_type`: Built-in type name (`integer`, `text`, `ARRAY`, `USER-DEFINED`) — used in Phase 3 mapping
- `udt_name`: Underlying PG internal name (`int4`, `_text`, `myenum`) — critical for arrays and enums
- `column_default`: NULL means no default; non-NULL means a default exists (Phase 2 only needs to know if it exists, not what it is)

### Query 2: Primary Keys (INTR-02)

Source: `information_schema.table_constraints` + `information_schema.key_column_usage`

```sql
-- Source: https://www.postgresql.org/docs/current/infoschema-table-constraints.html
--         https://www.postgresql.org/docs/current/infoschema-key-column-usage.html
SELECT
    kcu.table_name,
    kcu.column_name,
    kcu.ordinal_position
FROM information_schema.table_constraints tc
JOIN information_schema.key_column_usage kcu
    ON kcu.constraint_name = tc.constraint_name
    AND kcu.constraint_schema = tc.constraint_schema
WHERE tc.table_schema = $1
    AND tc.constraint_type = 'PRIMARY KEY'
ORDER BY kcu.table_name, kcu.ordinal_position
```

**Result:** One row per PK column. Composite PKs produce multiple rows. Assemble into `Table.primary_key: Vec<String>` ordered by `ordinal_position`.

### Query 3: Foreign Keys (INTR-03)

Source: three `information_schema` views joined.

```sql
-- Source: https://www.postgresql.org/docs/current/infoschema-referential-constraints.html
--         https://www.postgresql.org/docs/current/infoschema-key-column-usage.html
SELECT
    kcu.table_name,
    kcu.column_name,
    ccu.table_name  AS referenced_table,
    ccu.column_name AS referenced_column
FROM information_schema.table_constraints tc
JOIN information_schema.key_column_usage kcu
    ON kcu.constraint_name = tc.constraint_name
    AND kcu.constraint_schema = tc.constraint_schema
JOIN information_schema.referential_constraints rc
    ON rc.constraint_name = tc.constraint_name
    AND rc.constraint_schema = tc.constraint_schema
JOIN information_schema.key_column_usage ccu
    ON ccu.constraint_name = rc.unique_constraint_name
    AND ccu.constraint_schema = rc.unique_constraint_schema
    AND ccu.ordinal_position = kcu.position_in_unique_constraint
WHERE tc.table_schema = $1
    AND tc.constraint_type = 'FOREIGN KEY'
ORDER BY kcu.table_name, kcu.column_name
```

**Why `ccu.ordinal_position = kcu.position_in_unique_constraint`:** For composite FKs this aligns FK columns to their matching referenced columns. Single-column FKs always have `position_in_unique_constraint = 1`.

**Note:** The alias `ccu` (constraint column usage) is conventional. Use `information_schema.key_column_usage` aliased as `ccu` for the referenced side — this is the standard pattern. The `information_schema.constraint_column_usage` view exists but is less reliable for FK referenced column lookup; the double-join on `key_column_usage` is the proven pattern.

### Query 4: Enum Types and Variants (INTR-04)

Source: `pg_catalog.pg_type` + `pg_catalog.pg_enum` + `pg_catalog.pg_namespace`

```sql
-- Source: https://www.postgresql.org/docs/current/catalog-pg-enum.html
--         https://www.postgresql.org/docs/current/catalog-pg-type.html
SELECT
    t.typname  AS enum_name,
    e.enumlabel AS variant
FROM pg_catalog.pg_type t
JOIN pg_catalog.pg_enum e
    ON e.enumtypid = t.oid
JOIN pg_catalog.pg_namespace n
    ON n.oid = t.typnamespace
WHERE n.nspname = $1
    AND t.typtype = 'e'
ORDER BY t.typname, e.enumsortorder
```

**Why `pg_catalog` instead of `information_schema`:** `information_schema` has no direct view for enum variants. `pg_enum` is the only source for ordered enum labels.

**Why `t.typtype = 'e'`:** Filters to only enum types (`e`), excluding base types (`b`), composite types (`c`), domains (`d`), etc.

**Why `ORDER BY e.enumsortorder`:** This is the canonical variant order PostgreSQL uses. `enumsortorder` is a `float4` — new variants added via `ALTER TYPE ... ADD VALUE ... BEFORE/AFTER` get fractional sort orders.

**Assembly:** Group rows by `enum_name` in Rust (preserving order from the query), collect `variant` strings into `PgEnum.variants: Vec<String>`.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Compile-time query type checking | Custom type derivation | Skip — use runtime `query_as` | No DATABASE_URL at build time; runtime checks sufficient |
| FK resolution logic | Parse `conkey`/`confkey` int arrays from `pg_constraint` | Join `information_schema` views | pg_constraint arrays require separate pg_attribute lookup — 2x the code |
| Enum variant ordering | Sort by OID or alphabetically | `ORDER BY e.enumsortorder` | Only `enumsortorder` matches PostgreSQL's semantic ordering |
| Schema filtering | Regex/string matching on type names | Parameterized `$1` in WHERE clause | Bind parameters prevent SQL injection, handle schemas with special chars |

**Key insight:** The `information_schema` + `pg_catalog` combination provides everything needed. `pg_constraint` + `pg_attribute` (the lower-level alternative for FKs and PKs) is significantly more code for no added benefit at this stage.

---

## Common Pitfalls

### Pitfall 1: `is_nullable` Is a String, Not a Boolean

**What goes wrong:** Struct field typed as `bool` causes a runtime decode error because `information_schema.is_nullable` returns `character_data` ("YES"/"NO").

**Why it happens:** The SQL standard uses `yes_or_no` as a string type; PostgreSQL implements it as `character varying`.

**How to avoid:** Use `String` in the raw struct. In assembly: `is_nullable: raw.is_nullable == "YES"`.

**Warning signs:** `sqlx::Error::ColumnDecode` at runtime with "mismatched types" mentioning `bool` vs `text`.

### Pitfall 2: `ordinal_position` Type Mismatch

**What goes wrong:** `information_schema.columns.ordinal_position` is `cardinal_number` (PostgreSQL `integer`), which sqlx decodes as `i32`, not `i64` or `u32`.

**How to avoid:** Use `i32` in the struct field. Confirm: `cardinal_number` maps to `integer` in PostgreSQL, which is 32-bit.

### Pitfall 3: Fetching Views Alongside Tables

**What goes wrong:** Without filtering on `table_type = 'BASE TABLE'`, columns from views appear in results. Views don't have PKs or FKs in the same way, and their column types are less reliable.

**How to avoid:** Always JOIN `information_schema.tables` and filter `table_type = 'BASE TABLE'` in the columns query.

### Pitfall 4: `udt_name` for Arrays Has `_` Prefix

**What goes wrong:** For array columns, `information_schema.columns.udt_name` returns the array type name with a leading underscore (e.g., `_text`, `_int4`, `_uuid`). The element type name is the string without the leading `_`.

**Why it happens:** PostgreSQL's internal naming convention for array types is `_<element_type>`.

**How to avoid:** In Phase 3 type mapping (not Phase 2), strip the `_` prefix to find the element type name. In Phase 2, store `udt_name` verbatim — do not transform it.

**Important:** The REQUIREMENTS.md note says array inner types require `pg_type` catalog lookup. The `_` prefix shortcut works for built-in types but NOT for user-defined element types. Phase 3 handles this; Phase 2 only stores the raw `udt_name`.

### Pitfall 5: Enum Types Not in the Target Schema

**What goes wrong:** Without filtering by namespace, enums from `pg_catalog` system schemas or other schemas appear in results.

**How to avoid:** Always join `pg_catalog.pg_namespace` and filter `n.nspname = $1`.

### Pitfall 6: `tokio::join!` Returns Results, Not Values

**What goes wrong:** `tokio::join!` returns a tuple of the return types, not unwrapped values. If each async fn returns `Result<Vec<T>>`, you get `(Result<Vec<T>>, ...)` — must unwrap each with `?` after the join.

**How to avoid:** Pattern shown in Pattern 2 above — bind tuple, then call `.with_context(...)?.` on each element.

### Pitfall 7: `column_default` Nullability

**What goes wrong:** `column_default` is nullable in `information_schema.columns` (NULL when no default). The raw struct field must be `Option<String>`, not `String`.

**How to avoid:** `column_default: Option<String>` in raw struct. In assembly: `has_default: raw.column_default.is_some()`.

---

## Code Examples

Verified patterns from official sources:

### Minimal `sqlx::query_as` runtime pattern

```rust
// Source: https://docs.rs/sqlx/0.8.6/sqlx/fn.query_as.html (verified)
#[derive(sqlx::FromRow)]
struct RawPkRow {
    table_name: String,
    column_name: String,
    ordinal_position: i32,
}

async fn fetch_primary_keys(pool: &sqlx::PgPool, schema: &str) -> anyhow::Result<Vec<RawPkRow>> {
    sqlx::query_as::<_, RawPkRow>(SQL_PRIMARY_KEYS)
        .bind(schema)
        .fetch_all(pool)
        .await
        .with_context(|| "Failed to query primary key constraints")
}
```

### Assembly: grouping raw rows into structured types

```rust
// Group PK rows by table_name
use std::collections::HashMap;

fn build_pk_map(rows: Vec<RawPkRow>) -> HashMap<String, Vec<String>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    for row in rows {
        map.entry(row.table_name).or_default().push(row.column_name);
        // rows already ordered by ordinal_position from SQL ORDER BY
    }
    map
}
```

### Enum variant assembly

```rust
#[derive(sqlx::FromRow)]
struct RawEnumRow {
    enum_name: String,
    variant: String,
}

fn build_enums(rows: Vec<RawEnumRow>) -> Vec<PgEnum> {
    let mut enums: IndexMap<String, Vec<String>> = IndexMap::new();
    // or: group with HashMap, then sort by first-seen order
    for row in rows {
        enums.entry(row.enum_name).or_default().push(row.variant);
    }
    enums.into_iter().map(|(name, variants)| PgEnum { name, variants }).collect()
}
// NOTE: Since SQL returns rows ordered by (typname, enumsortorder), grouping in
// insertion order preserves both enum alphabetical order and variant sort order.
// Use a Vec of (name, variants) tuples or IndexMap to preserve insertion order.
// HashMap does NOT preserve insertion order.
```

**Note on IndexMap:** Phase 2 should NOT add `indexmap` as a dependency. Use `Vec<(String, Vec<String>)>` and linear scan, or group into a `HashMap` then sort enum names alphabetically afterward (since tables are sorted alphabetically by requirement GEN-09, enums should follow the same convention). This is a Phase 2 decision point — see Open Questions.

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `query!` macro with DATABASE_URL at build time | `query_as` runtime function with `FromRow` derive | sqlx design; this project locked from Phase 1 | No DATABASE_URL needed in CI build step |
| `pg_constraint` + `pg_attribute` array parsing for FKs | `information_schema` multi-join | N/A | Much simpler; no int array parsing |
| Combined sqlx feature flag `runtime-tokio-native-tls` (0.7) | Split flags `runtime-tokio` + `tls-native-tls` (0.8) | sqlx 0.8 | Already handled in Phase 1 |

**Deprecated/outdated:**
- `sqlx::query!` macro: Requires live database at compile time — explicitly excluded by Phase 1 decision.
- `pg_constraint.conkey`/`confkey` int arrays: Workable but complex; information_schema views are simpler.

---

## Open Questions

1. **Enum name ordering in `Vec<PgEnum>`**
   - What we know: SQL `ORDER BY t.typname` produces alphabetical order per query
   - What's unclear: Whether to sort in Rust post-assembly or rely on SQL order
   - Recommendation: Rely on SQL `ORDER BY t.typname` — Rust `HashMap` does not preserve order, so use a `BTreeMap<String, Vec<String>>` or sort explicitly after grouping. `BTreeMap` gives alphabetical ordering for free at the cost of slightly more verbose code.

2. **`Vec<PgEnum>` vs `HashMap<String, PgEnum>` as the final representation**
   - What we know: Generator (Phase 4) will iterate enums; type mapper (Phase 3) needs lookup by name
   - What's unclear: Whether `Vec` or `HashMap` is better for `DatabaseSchema.enums`
   - Recommendation: Use `Vec<PgEnum>` in `DatabaseSchema` (matches the sorted table pattern). Phase 3 can build its own lookup map from the `Vec` if needed.

3. **Tables with no PKs**
   - What we know: Some tables (join tables, logging tables) have no PK constraint
   - What's unclear: Whether Phase 2 should error or silently produce `primary_key: vec![]`
   - Recommendation: Empty `Vec` — not an error. The generator handles "no PK" in GEN-02.

4. **System-generated columns and identity columns**
   - What we know: `information_schema.columns.is_generated = 'ALWAYS'` and `is_identity = 'YES'` exist
   - What's unclear: Whether Phase 2 should surface these
   - Recommendation: The INTR-01 requirement mentions "default presence" — store `has_default: bool` based on `column_default IS NOT NULL`. Generated columns (`GENERATED ALWAYS AS`) also have a default in `column_default`. This is sufficient for Phase 2; INTR-01 does not require distinguishing identity vs generated vs regular defaults.

---

## Sources

### Primary (HIGH confidence)

- `https://docs.rs/sqlx/0.8.6/sqlx/fn.query_as.html` — Runtime `query_as` function signature, `FromRow` derive usage, fetch_all pattern
- `https://docs.rs/sqlx/0.8.6/sqlx/trait.FromRow.html` — Field attributes: rename, default, skip, json; nullability handling
- `https://www.postgresql.org/docs/current/infoschema-columns.html` — `information_schema.columns` column list; `data_type`, `udt_name`, `is_nullable`, `column_default`, `ordinal_position`
- `https://www.postgresql.org/docs/current/infoschema-table-constraints.html` — `constraint_type` values: PRIMARY KEY, FOREIGN KEY; schema filtering
- `https://www.postgresql.org/docs/current/infoschema-key-column-usage.html` — `position_in_unique_constraint` for FK column alignment
- `https://www.postgresql.org/docs/current/infoschema-referential-constraints.html` — `unique_constraint_name` for joining FK → referenced PK
- `https://www.postgresql.org/docs/current/catalog-pg-enum.html` — `enumtypid`, `enumsortorder`, `enumlabel`; float4 sort ordering
- `https://www.postgresql.org/docs/current/catalog-pg-type.html` — `typtype = 'e'` for enums, `typelem`/`typarray` for array element lookups, `typcategory = 'A'` for arrays
- `https://www.postgresql.org/docs/current/catalog-pg-constraint.html` — `contype` codes (p=primary key, f=foreign key); `conkey`/`confkey` int arrays (avoided in favor of information_schema)

### Secondary (MEDIUM confidence)

- STATE.md `## Key Decisions` — `tokio::join!` for concurrent queries; `max_connections(1)` pool; runtime queries (no `query!` macro) — locked decisions from prior planning

### Tertiary (LOW confidence)

- None — all major claims verified against official PostgreSQL 18 docs and sqlx 0.8.6 docs.rs.

---

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — sqlx 0.8.6 docs.rs verified; no new deps needed
- Architecture (module structure): HIGH — consistent with STATE.md locked decisions
- SQL queries: HIGH — verified column names against official PostgreSQL 18 documentation
- Rust struct design: HIGH — verified against sqlx FromRow derive rules
- Pitfalls: HIGH — derived from official doc field types (e.g., is_nullable as character_data)

**Research date:** 2026-02-24
**Valid until:** 2026-08-24 (stable PostgreSQL catalog schema; sqlx 0.8.x minor versions)

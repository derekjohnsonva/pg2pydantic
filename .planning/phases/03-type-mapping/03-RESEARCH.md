# Phase 3: Type Mapping - Research

**Researched:** 2026-02-24
**Domain:** PostgreSQL → Python type annotation mapping in Rust
**Confidence:** HIGH

---

## Summary

Phase 3 builds a pure-function type mapper that converts PostgreSQL column metadata (`data_type` + `udt_name`) into Python type annotation strings. The existing `Column` struct from Phase 2 already carries both fields verbatim from `information_schema.columns`. The mapper handles three categories: (1) built-in scalar types matched on `udt_name`, (2) array types where `data_type = "ARRAY"` and the inner element type is resolved via `pg_type` catalog lookup, and (3) `USER-DEFINED` types where `data_type = "USER-DEFINED"` and `udt_name` is the enum's `typname` from `pg_catalog`.

The critical design decision is how to satisfy TYPE-08's requirement that array inner types are resolved "via `pg_type` catalog lookup — not string matching." Since the type mapper must remain a pure function (no database access), the solution is to add a 5th introspection query in `introspect.rs` that fetches a mapping of array `udt_name` → element `typname` from `pg_type`, store it in `DatabaseSchema`, and pass it to the mapper. The mapper then looks up the element type name from this map rather than stripping the `_` prefix from `udt_name`.

For USER-DEFINED enum columns, the mapper needs to convert the PostgreSQL `typname` (e.g., `"status"`) to the generated Python enum class name (e.g., `"Status"`). This is a PascalCase conversion applied to `udt_name`. The list of known enum names is already available in `DatabaseSchema.enums`.

**Primary recommendation:** Create `src/typemap.rs` as a pure module with a `map_column_type()` function that takes `data_type`, `udt_name`, a `&HashMap<String, String>` for array element resolution, and a `&HashSet<String>` of known enum names. Returns a `MappedType` struct containing the Python type string and any required import module.

---

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| TYPE-01 | Maps `uuid` → `uuid.UUID` | `udt_name = "uuid"` → Python `"uuid.UUID"`, import `"uuid"` |
| TYPE-02 | Maps `integer`/`bigint`/`smallint` → `int` | `udt_name` in `{"int2", "int4", "int8"}` → Python `"int"`, no import |
| TYPE-03 | Maps `numeric`/`double precision`/`real` → `float` | `udt_name` in `{"numeric", "float4", "float8"}` → Python `"float"`, no import |
| TYPE-04 | Maps `boolean` → `bool` | `udt_name = "bool"` → Python `"bool"`, no import |
| TYPE-05 | Maps text variants → `str` | `udt_name` in `{"text", "varchar", "bpchar", "char", "name"}` → Python `"str"`, no import |
| TYPE-06 | Maps `json`/`jsonb` → `dict` | `udt_name` in `{"json", "jsonb"}` → Python `"dict"`, no import (Note: `dict` is a builtin — `Any` as value type is acceptable for Pydantic) |
| TYPE-07 | Maps all timestamp/date/time variants → `datetime.datetime` (timestamps), `datetime.date` (date), `datetime.time` (time) | `udt_name` in `{"timestamp", "timestamptz"}` → `"datetime.datetime"`, `"date"` → `"datetime.date"`, `"time"/"timetz"` → `"datetime.time"`, import `"datetime"` |
| TYPE-08 | Maps arrays → `list[<inner_type>]` via `pg_type` catalog lookup | `data_type = "ARRAY"` → lookup `udt_name` in array-to-element map (fetched from `pg_type`), resolve inner type recursively, produce `"list[int]"` etc. |
| TYPE-09 | Maps `USER-DEFINED` to generated enum class name | `data_type = "USER-DEFINED"` + `udt_name` matches known enum → PascalCase class name; unknown USER-DEFINED → fallback to `"str"` |
</phase_requirements>

---

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| (none new) | — | Type mapping is pure Rust logic | No external crates needed — `match` statements on strings |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| (none new) | — | — | — |

### No New Dependencies

Phase 3 requires **zero new crate dependencies**. The type mapper is pure Rust string matching and HashMap lookups. All needed tools (std `HashMap`, `HashSet`, `String`) are in the standard library.

---

## Architecture Patterns

### Recommended Module Structure

```
src/
├── lib.rs              # Add: pub mod typemap;
├── cli.rs              # Unchanged
├── main.rs             # Unchanged
├── schema.rs           # Add: array_elements field to DatabaseSchema
├── introspect.rs       # Add: 5th query for array element types; pass to assemble()
└── typemap.rs           # NEW: map_column_type(), MappedType, import tracking
```

### Pattern 1: Pure Mapping Function

**What:** A function that takes column metadata and lookup tables as inputs, returns a mapped Python type as output. No I/O, no database access.

**When to use:** Every column type resolution.

```rust
/// Result of mapping a PostgreSQL column to a Python type.
#[derive(Debug, Clone, PartialEq)]
pub struct MappedType {
    /// Python type annotation string, e.g. "int", "uuid.UUID", "list[int]", "Optional[str]"
    pub python_type: String,
    /// Python module to import, e.g. Some("uuid"), Some("datetime"), None for builtins
    pub import: Option<String>,
}

/// Map a PostgreSQL column to its Python type annotation.
///
/// Arguments:
/// - data_type: from information_schema.columns.data_type ("integer", "ARRAY", "USER-DEFINED", etc.)
/// - udt_name: from information_schema.columns.udt_name ("int4", "_text", "my_enum", etc.)
/// - array_element_types: mapping from array udt_name (e.g. "_int4") to element udt_name (e.g. "int4")
/// - known_enums: set of enum type names from DatabaseSchema.enums
pub fn map_column_type(
    data_type: &str,
    udt_name: &str,
    array_element_types: &HashMap<String, String>,
    known_enums: &HashSet<String>,
) -> MappedType {
    match data_type {
        "ARRAY" => { /* resolve inner type from array_element_types map */ }
        "USER-DEFINED" => { /* check known_enums, PascalCase the name */ }
        _ => map_scalar_type(udt_name),
    }
}
```

### Pattern 2: udt_name-Based Scalar Mapping

**What:** For built-in types, match on `udt_name` (the PostgreSQL internal type name) rather than `data_type`. The `udt_name` is more specific and stable.

**Why:** `data_type` from `information_schema` gives human-readable names like `"character varying"` or `"double precision"`, but `udt_name` gives the canonical internal names like `"varchar"`, `"float8"`. Matching on `udt_name` is cleaner — fewer string variants to handle.

**The complete `udt_name` → Python type mapping table:**

| PostgreSQL `udt_name` | Python Type | Import Module | Requirement |
|----------------------|-------------|---------------|-------------|
| `bool` | `bool` | None | TYPE-04 |
| `int2` | `int` | None | TYPE-02 |
| `int4` | `int` | None | TYPE-02 |
| `int8` | `int` | None | TYPE-02 |
| `float4` | `float` | None | TYPE-03 |
| `float8` | `float` | None | TYPE-03 |
| `numeric` | `float` | None | TYPE-03 |
| `text` | `str` | None | TYPE-05 |
| `varchar` | `str` | None | TYPE-05 |
| `bpchar` | `str` | None | TYPE-05 |
| `char` | `str` | None | TYPE-05 |
| `name` | `str` | None | TYPE-05 |
| `uuid` | `uuid.UUID` | `uuid` | TYPE-01 |
| `json` | `dict` | None | TYPE-06 |
| `jsonb` | `dict` | None | TYPE-06 |
| `timestamp` | `datetime.datetime` | `datetime` | TYPE-07 |
| `timestamptz` | `datetime.datetime` | `datetime` | TYPE-07 |
| `date` | `datetime.date` | `datetime` | TYPE-07 |
| `time` | `datetime.time` | `datetime` | TYPE-07 |
| `timetz` | `datetime.time` | `datetime` | TYPE-07 |
| `bytea` | `bytes` | None | (edge case) |
| `inet` | `str` | None | (edge case) |
| `cidr` | `str` | None | (edge case) |
| `macaddr` | `str` | None | (edge case) |
| `money` | `str` | None | (edge case) |
| `interval` | `datetime.timedelta` | `datetime` | (edge case) |
| `oid` | `int` | None | (edge case) |
| (unknown) | `str` | None | (fallback) |

**Confidence:** HIGH — verified against PostgreSQL 18 `pg_type` catalog naming conventions. The `udt_name` values are the `typname` column from `pg_catalog.pg_type`.

### Pattern 3: Array Inner Type Resolution via `pg_type`

**What:** For array columns (`data_type = "ARRAY"`), resolve the element type using a pre-fetched map from the `pg_type` catalog, not by string-stripping the `_` prefix.

**Why TYPE-08 requires `pg_type` lookup:** While the `_` prefix convention works for built-in types (`_int4` → `int4`), it's not guaranteed for user-defined types. A user could create a type whose name starts with `_`. The `pg_type.typelem` column is the authoritative source for "what type does this array contain."

**SQL query to fetch array element types:**

```sql
-- Fetch array type name → element type name mapping from pg_type
SELECT
    arr.typname   AS array_type_name,
    elem.typname  AS element_type_name
FROM pg_catalog.pg_type arr
JOIN pg_catalog.pg_type elem
    ON arr.typelem = elem.oid
JOIN pg_catalog.pg_namespace n
    ON n.oid = arr.typnamespace
WHERE arr.typcategory = 'A'          -- Array types only
    AND arr.typelem != 0             -- Has a valid element type
```

**Note:** This query does NOT filter by schema (`n.nspname = $1`) because built-in array types live in `pg_catalog` namespace, not the user's schema. We need to fetch all array types, including built-in ones like `_int4`, `_text`, `_uuid`.

**Result:** A `HashMap<String, String>` mapping e.g. `{"_int4" => "int4", "_text" => "text", "_uuid" => "uuid", "_my_enum" => "my_enum"}`.

**Where to store:** Add an `array_element_types: HashMap<String, String>` field to `DatabaseSchema`, or pass it as a separate data structure. Adding it to `DatabaseSchema` is cleaner since it's introspection-derived data.

### Pattern 4: USER-DEFINED Enum Name Resolution

**What:** For `USER-DEFINED` columns where `udt_name` matches a known PostgreSQL enum, convert the enum name to PascalCase for the Python class name.

**Resolution logic:**
1. `data_type = "USER-DEFINED"` and `udt_name` matches an enum name in `DatabaseSchema.enums` → use PascalCase of `udt_name` as the Python type
2. `data_type = "USER-DEFINED"` and `udt_name` does NOT match any known enum → fallback to `"str"` (could be a composite type, range type, etc.)

**PascalCase conversion:** `"order_status"` → `"OrderStatus"`, `"role"` → `"Role"`. Split on `_`, capitalize first letter of each segment, join.

**Important:** The PascalCase conversion for the enum class name belongs in the code generator (Phase 4), not the type mapper. The type mapper should return the enum name as-is (e.g., `"order_status"`), and Phase 4's code generator applies the PascalCase naming convention when it emits the class definition AND when it references the type in model fields. This keeps the mapper simple and avoids duplicating naming logic.

**Revised approach:** The type mapper returns a `MappedType` that indicates "this is an enum reference" with the raw enum name. The code generator applies naming conventions. Alternatively, the mapper can apply PascalCase and return the class name directly — this is simpler and self-contained. Since the same PascalCase function will be needed in Phase 4 anyway (for generating `class OrderStatus(str, Enum)`), defining it in a shared utility module (or in `typemap.rs` as a pub function) makes sense.

**Recommendation:** Define `to_pascal_case()` as a pub function in `typemap.rs`. The mapper uses it to convert enum names. Phase 4's generator also calls it when emitting enum class definitions.

### Pattern 5: Import Tracking

**What:** Each mapped type may require a Python import statement. Track imports needed for the entire schema so Phase 4 can emit a minimal, sorted import block (GEN-08).

**Design:** `MappedType.import: Option<String>` holds the module name (e.g., `"uuid"`, `"datetime"`). Phase 4 collects all imports across all columns and deduplicates.

**Known imports:**

| Python Module | Types Using It |
|---------------|---------------|
| `uuid` | `uuid.UUID` |
| `datetime` | `datetime.datetime`, `datetime.date`, `datetime.time`, `datetime.timedelta` |
| `enum` (specifically `Enum`) | Enum classes — but this is a class import, not a type-mapping import |
| `pydantic` (specifically `BaseModel`) | Model classes — Phase 4 concern |
| `typing` (specifically `Optional`) | `Optional[T]` for Update models — Phase 4 concern |

The type mapper only needs to track `uuid` and `datetime` imports. The other imports (`enum.Enum`, `pydantic.BaseModel`, `typing.Optional`) are structural and handled by the code generator.

### Anti-Patterns to Avoid

- **Matching on `data_type` for scalar types:** `data_type` returns verbose names like `"character varying"`, `"double precision"`, `"timestamp without time zone"`. These vary by context. Match on `udt_name` instead — it uses the stable internal names.
- **String-stripping `_` prefix for array element types:** Requirement TYPE-08 explicitly forbids this. Use `pg_type` catalog lookup.
- **Querying the database in the mapper function:** The mapper must be a pure function for testability. Pre-fetch all needed data during introspection.
- **Hardcoding enum class names:** The mapper should derive the class name from `udt_name` using PascalCase conversion, not maintain a list.
- **Returning raw `data_type` as Python type:** `data_type = "integer"` is NOT a Python type. Always map through the `udt_name`-based mapping table.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Array element type resolution | String prefix stripping (`_int4` → `int4`) | `pg_type` catalog query with `typelem` join | Requirement TYPE-08 mandates this; `_` prefix not guaranteed for user-defined types |
| PascalCase conversion | Complex regex-based transformer | Simple split-on-underscore + capitalize | Enum names in PostgreSQL are lowercase with underscores; `split('_').map(capitalize).collect()` handles all cases |
| Python type validation | Check if mapped types are valid Python | Trust the mapping table | The mapping table is static and verified; no runtime validation needed |

**Key insight:** The mapping table is finite and fully enumerable from PostgreSQL documentation. Every `udt_name` maps to exactly one Python type. The only dynamic elements are arrays (need element type lookup) and USER-DEFINED (need enum name check). Everything else is a static match.

---

## Common Pitfalls

### Pitfall 1: Matching on `data_type` Instead of `udt_name`

**What goes wrong:** `data_type` values like `"character varying"`, `"timestamp without time zone"`, `"double precision"` are verbose and have multiple variants for the same underlying type.

**Why it happens:** `data_type` looks more readable and seems like the "right" field.

**How to avoid:** Use `data_type` ONLY for routing (`"ARRAY"` and `"USER-DEFINED"` detection). For actual type resolution, always match on `udt_name`.

**Warning signs:** Needing many string variants for the same Python type (e.g., matching both `"character"` and `"character varying"` and `"text"`).

### Pitfall 2: Forgetting `bpchar` for `char` Columns

**What goes wrong:** PostgreSQL `char(n)` columns have `udt_name = "bpchar"` (blank-padded character), NOT `"char"`. Missing this maps `char` columns to the fallback type.

**Why it happens:** The internal name `bpchar` is non-obvious.

**How to avoid:** Include `"bpchar"` in the `str` mapping group alongside `"text"`, `"varchar"`, `"char"`.

### Pitfall 3: Treating `numeric` as `Decimal` Instead of `float`

**What goes wrong:** In precise financial applications, `numeric` should map to `decimal.Decimal`. But the requirement (TYPE-03) explicitly says `numeric` → `float`.

**Why it happens:** Developer instinct to preserve precision.

**How to avoid:** Follow the requirement: TYPE-03 says `float`. If the project later needs `Decimal`, that's a v2 change.

### Pitfall 4: Array of Enums

**What goes wrong:** A column defined as `my_enum[]` has `data_type = "ARRAY"` and `udt_name = "_my_enum"`. The element type `"my_enum"` is a USER-DEFINED enum, not a built-in type. The inner type must resolve through the enum lookup, not the scalar mapping.

**Why it happens:** Array resolution and enum resolution are tested separately but not composed.

**How to avoid:** After resolving the element type name from the array map, run it through the full `map_scalar_type()` logic (which includes enum detection). The mapper should be recursive: resolve array → get element name → map element name (which might be an enum).

### Pitfall 5: Unknown Types Silently Producing Wrong Output

**What goes wrong:** An unmapped `udt_name` (e.g., `"tsvector"`, `"tsquery"`, `"xml"`) silently maps to nothing or panics.

**Why it happens:** No fallback case in the match.

**How to avoid:** Default fallback to `"str"` for any unknown type. `str` is the safest Python type — PostgreSQL text representation is always valid. Log a warning (or not, for a CLI tool — just map it).

### Pitfall 6: `timestamptz` vs `timestamp` Distinction

**What goes wrong:** Treating `timestamp` and `timestamptz` as different Python types. The requirement (TYPE-07) maps ALL timestamp variants to `datetime.datetime`.

**Why it happens:** Developer instinct to distinguish timezone-aware from naive datetimes.

**How to avoid:** Both `"timestamp"` and `"timestamptz"` → `"datetime.datetime"`. Period.

### Pitfall 7: `date` and `time` Mapping Ambiguity

**What goes wrong:** The requirement TYPE-07 says "all timestamp variants (with/without timezone, date, time) map to `datetime.datetime`." Strictly read, this would map `date` → `datetime.datetime` which is incorrect. A PostgreSQL `date` column stores only a date, no time component.

**Why it happens:** The requirement groups `date` and `time` under "timestamp variants" loosely.

**How to avoid:** Use the reasonable interpretation: `date` → `datetime.date`, `time`/`timetz` → `datetime.time`, `timestamp`/`timestamptz` → `datetime.datetime`. All three are in the `datetime` module. The requirement's intent is clear — all date/time types map to `datetime.*` types, and the success criteria says "All timestamp variants (with/without timezone, date, time) map to `datetime.datetime`." The safest approach: map `date` → `datetime.date` and `time` → `datetime.time` as more correct Python types. If the requirement is strict about `datetime.datetime` for everything, that can be adjusted in planning.

**Recommendation:** Map `date` → `datetime.date`, `time`/`timetz` → `datetime.time`, `timestamp`/`timestamptz` → `datetime.datetime`. This is the standard Pydantic convention and what users would expect. Flag this as a decision point for the planner.

---

## Code Examples

Verified patterns based on PostgreSQL 18 docs and Rust standard library:

### Scalar Type Mapping Function

```rust
fn map_scalar_type(udt_name: &str, known_enums: &HashSet<String>) -> MappedType {
    match udt_name {
        // TYPE-04: Boolean
        "bool" => MappedType { python_type: "bool".into(), import: None },

        // TYPE-02: Integer variants
        "int2" | "int4" | "int8" => MappedType { python_type: "int".into(), import: None },

        // TYPE-03: Float variants
        "float4" | "float8" | "numeric" => MappedType { python_type: "float".into(), import: None },

        // TYPE-05: String variants
        "text" | "varchar" | "bpchar" | "char" | "name" => MappedType { python_type: "str".into(), import: None },

        // TYPE-01: UUID
        "uuid" => MappedType { python_type: "uuid.UUID".into(), import: Some("uuid".into()) },

        // TYPE-06: JSON
        "json" | "jsonb" => MappedType { python_type: "dict".into(), import: None },

        // TYPE-07: Date/time variants
        "timestamp" | "timestamptz" => MappedType {
            python_type: "datetime.datetime".into(), import: Some("datetime".into())
        },
        "date" => MappedType {
            python_type: "datetime.date".into(), import: Some("datetime".into())
        },
        "time" | "timetz" => MappedType {
            python_type: "datetime.time".into(), import: Some("datetime".into())
        },
        "interval" => MappedType {
            python_type: "datetime.timedelta".into(), import: Some("datetime".into())
        },

        // Edge cases — safe string fallbacks
        "bytea" => MappedType { python_type: "bytes".into(), import: None },
        "inet" | "cidr" | "macaddr" | "macaddr8" => MappedType { python_type: "str".into(), import: None },
        "money" => MappedType { python_type: "str".into(), import: None },
        "oid" => MappedType { python_type: "int".into(), import: None },

        // TYPE-09: Check if it's a known enum
        other => {
            if known_enums.contains(other) {
                let class_name = to_pascal_case(other);
                MappedType { python_type: class_name, import: None } // enum class defined in same file
            } else {
                // Unknown type — safe fallback
                MappedType { python_type: "str".into(), import: None }
            }
        }
    }
}
```

### Array Element Type Introspection Query

```sql
-- Fetch all array types and their element type names from pg_type
-- No schema filter: built-in arrays live in pg_catalog, not user schema
SELECT
    arr.typname   AS array_type_name,
    elem.typname  AS element_type_name
FROM pg_catalog.pg_type arr
JOIN pg_catalog.pg_type elem
    ON arr.typelem = elem.oid
WHERE arr.typcategory = 'A'
    AND arr.typelem != 0
```

### Array Type Resolution

```rust
fn map_array_type(
    udt_name: &str,
    array_element_types: &HashMap<String, String>,
    known_enums: &HashSet<String>,
) -> MappedType {
    // Look up element type name from pg_type-derived map
    let element_type_name = match array_element_types.get(udt_name) {
        Some(name) => name.as_str(),
        None => {
            // Fallback: unknown array type → list[str]
            return MappedType {
                python_type: "list[str]".into(),
                import: None,
            };
        }
    };

    // Recursively map the element type
    let inner = map_scalar_type(element_type_name, known_enums);
    MappedType {
        python_type: format!("list[{}]", inner.python_type),
        import: inner.import,
    }
}
```

### PascalCase Conversion

```rust
/// Convert a snake_case PostgreSQL name to PascalCase Python class name.
/// "order_status" → "OrderStatus", "role" → "Role"
pub fn to_pascal_case(name: &str) -> String {
    name.split('_')
        .filter(|s| !s.is_empty())
        .map(|segment| {
            let mut chars = segment.chars();
            match chars.next() {
                None => String::new(),
                Some(first) => {
                    let upper: String = first.to_uppercase().collect();
                    upper + chars.as_str()
                }
            }
        })
        .collect()
}
```

### Top-Level Dispatch

```rust
pub fn map_column_type(
    data_type: &str,
    udt_name: &str,
    array_element_types: &HashMap<String, String>,
    known_enums: &HashSet<String>,
) -> MappedType {
    match data_type {
        "ARRAY" => map_array_type(udt_name, array_element_types, known_enums),
        "USER-DEFINED" => {
            if known_enums.contains(udt_name) {
                MappedType {
                    python_type: to_pascal_case(udt_name),
                    import: None,
                }
            } else {
                MappedType { python_type: "str".into(), import: None }
            }
        }
        _ => map_scalar_type(udt_name, known_enums),
    }
}
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Match on `data_type` strings | Match on `udt_name` (internal PG type names) | Best practice for PG introspection tools | Fewer string variants, more stable names |
| Strip `_` prefix for array element types | `pg_type` catalog lookup via `typelem` join | TYPE-08 requirement | Correct for all types including user-defined array elements |
| `Decimal` for `numeric` | `float` for `numeric` | TYPE-03 requirement | Simpler; v2 could add Decimal support |

**Deprecated/outdated:**
- Matching on `data_type` for type resolution: Works but produces verbose multi-variant match arms. `udt_name` is superior.

---

## Decision Points for Planner

### Decision 1: `date` and `time` Type Mapping

The success criteria says "All timestamp variants (with/without timezone, date, time) map to `datetime.datetime`." This could mean:
- **Strict:** `date` → `datetime.datetime`, `time` → `datetime.datetime` (loses type precision)
- **Practical:** `date` → `datetime.date`, `time` → `datetime.time` (preserves type precision, standard Pydantic convention)

**Recommendation:** Use the practical approach. If strict adherence is required, it's a one-line change.

### Decision 2: Where to Put the Array Element Type Map

Options:
- **A) Add `array_element_types: HashMap<String, String>` to `DatabaseSchema`** — keeps all introspection data together
- **B) Return it as a separate value from `introspect()`** — keeps `DatabaseSchema` unchanged

**Recommendation:** Option A. `DatabaseSchema` is the contract between introspection and downstream consumers. Array element type data is introspection-derived.

### Decision 3: Schema for Array Type Query

The array element type query should NOT filter by user schema because built-in array types (like `_int4`, `_text`) live in `pg_catalog` namespace. Options:
- **A) No schema filter:** Fetch ALL array types from all namespaces
- **B) Filter to `pg_catalog` + target schema:** Covers built-in + user-defined arrays

**Recommendation:** Option A — simplest, catches everything. The result set is bounded (PostgreSQL has ~100 built-in array types). For user-defined enum arrays, the enum's array type lives in the same namespace as the enum.

### Decision 4: `json`/`jsonb` → `dict` vs `Any`

TYPE-06 says map to `dict`. In Pydantic v2, a `dict` field without type parameters means `dict[str, Any]` by default (Pydantic infers this). Raw `dict` is the simplest mapping and matches the requirement.

**Recommendation:** Map to `"dict"` as specified. No import needed.

---

## Open Questions

1. **`interval` type mapping**
   - What we know: PostgreSQL `interval` stores a duration. Python `datetime.timedelta` is the natural match. Not listed in requirements (TYPE-01 through TYPE-09).
   - What's unclear: Whether to map as `datetime.timedelta` or `str`.
   - Recommendation: Map to `datetime.timedelta` — it's correct and Pydantic handles it. If encountered, the import tracking picks up `datetime`. Fall back to `str` if we want minimal scope.

2. **Composite types and range types**
   - What we know: `data_type = "USER-DEFINED"` also covers composite types (`typtype = 'c'`) and range types (`typtype = 'r'`). These are NOT enums.
   - What's unclear: Whether any real-world schema will hit these.
   - Recommendation: If `udt_name` is not in `known_enums`, fall back to `"str"`. The mapper handles this gracefully.

3. **`json` with `dict` import**
   - What we know: `dict` is a Python builtin since 3.9. No import needed.
   - What's unclear: Whether Pydantic's `dict` field should be `dict[str, Any]` (requires `from typing import Any`).
   - Recommendation: Emit bare `dict`. Pydantic v2 accepts this.

---

## Implementation Approach

### Module: `src/typemap.rs`

**Public API:**

```rust
pub struct MappedType {
    pub python_type: String,
    pub import: Option<String>,
}

pub fn map_column_type(
    data_type: &str,
    udt_name: &str,
    array_element_types: &HashMap<String, String>,
    known_enums: &HashSet<String>,
) -> MappedType;

pub fn to_pascal_case(name: &str) -> String;
```

**Unit test surface:** One test per requirement (TYPE-01 through TYPE-09), plus edge cases (unknown type fallback, array of enums, `bpchar`).

### Changes to `src/schema.rs`

Add one field to `DatabaseSchema`:

```rust
pub struct DatabaseSchema {
    pub tables: Vec<Table>,
    pub enums: Vec<PgEnum>,
    pub array_element_types: std::collections::HashMap<String, String>, // NEW
}
```

### Changes to `src/introspect.rs`

1. Add `RawArrayTypeRow` struct and `SQL_ARRAY_TYPES` constant
2. Add `fetch_array_types()` async function
3. Add 5th concurrent query to `introspect()` via `tokio::join!`
4. Pass array types to `assemble()`, store in `DatabaseSchema`
5. Update existing tests for the new `assemble()` signature

---

## Sources

### Primary (HIGH confidence)

- `https://www.postgresql.org/docs/current/infoschema-columns.html` — `data_type` semantics: "ARRAY if it is some array, else USER-DEFINED"; `udt_name` is the underlying PG type name
- `https://www.postgresql.org/docs/current/catalog-pg-type.html` — `typelem` for array element type resolution; `typcategory = 'A'` for array detection; `typtype = 'e'` for enums
- `https://www.postgresql.org/docs/current/datatype.html` — Complete list of PostgreSQL built-in data types and their internal names
- Phase 2 Research (`02-RESEARCH.md`) — Pitfall 4 documents `udt_name` `_` prefix convention for arrays; Pattern 4 documents clean schema types

### Secondary (MEDIUM confidence)

- Pydantic v2 documentation — `dict` field handling, `datetime.datetime`/`date`/`time` support (verified from training data, standard behavior)
- Python `typing` module — `Optional[T]` for nullable fields (Phase 4 concern, but import tracked here)

### Tertiary (LOW confidence)

- None — all mappings verified against PostgreSQL 18 official documentation.

---

## Metadata

**Confidence breakdown:**
- Type mapping table: HIGH — verified against PostgreSQL 18 `pg_type` catalog naming conventions and information_schema documentation
- Array resolution approach: HIGH — `pg_type.typelem` is the documented mechanism; `typcategory = 'A'` confirmed in official docs
- USER-DEFINED handling: HIGH — `data_type` documentation explicitly describes this case
- Edge cases (interval, bytea, inet): MEDIUM — mapped to reasonable Python types based on common practice; not explicitly required

**Research date:** 2026-02-24
**Valid until:** 2026-08-24 (stable PostgreSQL catalog schema; type names don't change between minor versions)

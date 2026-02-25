# Phase 4: Code Generation - Research

**Researched:** 2026-02-25
**Domain:** Rust string-based Python code generation from in-memory schema representation
**Confidence:** HIGH

## Summary

Phase 4 transforms the `DatabaseSchema` (populated by Phase 2 introspection and Phase 3 type mapping) into a syntactically valid Python file containing Pydantic v2 model classes and `str, Enum` classes. This is a pure-function code generation problem — no external libraries needed, no I/O, no database. The generator consumes `DatabaseSchema` + the `typemap` module's `map_column_type()` and `to_pascal_case()` functions to produce a deterministic `String`.

The core challenge is structural: generating the correct four model variants per table (Base, Create, Update, Read), correctly handling nullable vs Optional wrapping, building a minimal sorted import block, normalizing enum variant names to valid Python identifiers, and ensuring byte-for-byte deterministic output. All ordering guarantees are already provided by Phase 2's `BTreeMap`-based `assemble()` (tables alphabetical, columns by ordinal position, enums by SQL sort order).

**Primary recommendation:** Create `src/codegen.rs` as a single pure function `generate(schema: &DatabaseSchema) -> String` with helper functions for each output section (header, imports, enums, model classes). Use `BTreeSet` for import collection to guarantee sorted, deduplicated imports. No new crate dependencies required.

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| GEN-01 | Generates `{Table}Base` model containing all fields | Pattern: emit all columns with mapped types; nullable columns get `Optional[T]`; use `to_pascal_case()` for class name |
| GEN-02 | Generates `{Table}Create` model excluding PK columns and columns with defaults | Filter using `Column.has_default` and `Table.primary_key` membership check |
| GEN-03 | Generates `{Table}Update` model with all fields wrapped as `Optional[T] = None` | Wrap every field type with `Optional[T]` and append ` = None` default |
| GEN-04 | Generates `{Table}Read` model including all fields (including PK) | Same as Base — all columns included, nullable columns get `Optional[T]` |
| GEN-05 | Generates `class {EnumName}(str, Enum)` for each PostgreSQL enum type | Iterate `schema.enums`, use `to_pascal_case()` for class name, normalize each variant |
| GEN-06 | Enum variant names normalized to valid Python identifiers | `normalize_enum_variant()` function: spaces/hyphens → `_`, leading digits → `_` prefix, strip non-alphanumeric |
| GEN-07 | Output file begins with `## AUTO-GENERATED FILE. DO NOT EDIT.` header comment | Literal `# ## AUTO-GENERATED FILE. DO NOT EDIT.\n` as first line (Python comment) |
| GEN-08 | Output includes correct, minimal, sorted Python imports | `BTreeSet<String>` collects imports from all mapped types; emit sorted at top after header |
| GEN-09 | Tables sorted alphabetically; columns sorted by ordinal position | Already guaranteed by Phase 2's `BTreeMap` assembly; generator iterates in provided order |
</phase_requirements>

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| std::fmt::Write | (stdlib) | String building via `write!`/`writeln!` macros | Zero-allocation string building; standard Rust pattern for code generation |
| std::collections::BTreeSet | (stdlib) | Sorted, deduplicated import collection | Deterministic iteration order guaranteed |
| std::collections::HashSet | (stdlib) | Known-enum set for type mapper | Already used by `map_column_type()` |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| (none needed) | - | - | No external dependencies required for code generation |

### Alternatives Considered
| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| Manual `String` building | Template engine (askama, tera) | Overkill — output structure is fixed, not user-configurable; adds compile time and complexity for no benefit |
| `write!` macros | `format!` with concatenation | `write!` to a String is more efficient — avoids intermediate allocations |
| `BTreeSet` for imports | `Vec` + sort + dedup | BTreeSet is cleaner — insertion-time dedup, always sorted |

## Architecture Patterns

### Recommended Module Structure
```
src/
├── lib.rs          # adds `pub mod codegen;`
├── codegen.rs      # NEW — pure code generation
├── schema.rs       # (existing) DatabaseSchema, Table, Column, PgEnum
├── typemap.rs      # (existing) MappedType, map_column_type(), to_pascal_case()
├── introspect.rs   # (existing) DB queries
├── cli.rs          # (existing) CLI args
└── main.rs         # (existing) entry point
```

### Pattern 1: Single Public Entry Point
**What:** One `pub fn generate(schema: &DatabaseSchema) -> String` that orchestrates all sub-generators
**When to use:** Always — this is the only public function from codegen.rs

```rust
pub fn generate(schema: &DatabaseSchema) -> String {
    let mut out = String::new();
    let mut imports = BTreeSet::new();

    // Pre-pass: collect all imports by mapping all columns + checking enums
    collect_imports(schema, &mut imports);

    // Emit sections in order
    write_header(&mut out);
    write_imports(&mut out, &imports);
    write_enums(&mut out, &schema.enums);
    write_models(&mut out, schema);

    out
}
```

### Pattern 2: Two-Pass Generation (Collect, Then Emit)
**What:** First pass collects all needed imports by running `map_column_type()` on every column. Second pass emits the actual code.
**When to use:** Required because imports must appear at the top of the file, but we don't know which imports are needed until we've processed all columns.

**Key insight:** The type mapper returns `MappedType { python_type, import }`. Collect all `import` values (filtering `None`) into a `BTreeSet`. Also add fixed imports: `"enum.Enum"` (if any enums exist), `"pydantic.BaseModel"` (always), `"typing.Optional"` (if any nullable columns or any Update models exist).

### Pattern 3: Enum Variant Normalization
**What:** Convert raw PostgreSQL enum variant strings to valid Python identifiers
**When to use:** GEN-06 — every enum variant name

```rust
fn normalize_enum_variant(variant: &str) -> String {
    // 1. Replace spaces and hyphens with underscores
    // 2. Strip non-alphanumeric (except underscore)
    // 3. Prefix with '_' if starts with digit
    // 4. Handle empty result → "_"
    let normalized: String = variant
        .chars()
        .map(|c| if c == ' ' || c == '-' { '_' } else { c })
        .filter(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    
    if normalized.is_empty() {
        "_".to_string()
    } else if normalized.chars().next().unwrap().is_ascii_digit() {
        format!("_{}", normalized)
    } else {
        normalized
    }
}
```

### Pattern 4: Model Variant Field Filtering
**What:** Each of the four model variants has different field inclusion/wrapping rules
**When to use:** GEN-01 through GEN-04

| Variant | Fields Included | Type Wrapping | Default Value |
|---------|----------------|---------------|---------------|
| `Base` | All columns | Nullable → `Optional[T]`, else `T` | Nullable → `= None`, else none |
| `Create` | Exclude PK columns AND columns with `has_default=true` | Nullable → `Optional[T]`, else `T` | Nullable → `= None`, else none |
| `Update` | All columns | ALL wrapped as `Optional[T]` | ALL get `= None` |
| `Read` | All columns (same as Base) | Nullable → `Optional[T]`, else `T` | Nullable → `= None`, else none |

### Anti-Patterns to Avoid
- **Mutable state across tables:** Each table's model generation should be independent — don't carry state between tables
- **HashMap for imports:** Use `BTreeSet` — `HashMap`/`HashSet` have non-deterministic iteration order, violating GEN-09's byte-for-byte determinism
- **Generating imports inline:** Imports must be collected in a pre-pass, not emitted as discovered — Python requires all imports at the top
- **String concatenation with `+`:** Use `write!`/`writeln!` macros or `push_str` — `+` creates intermediate allocations

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Import sorting/dedup | Manual Vec sort | `BTreeSet<String>` | Guaranteed sorted, O(log n) insert with automatic dedup |
| Table ordering | Custom sort | Already guaranteed by Phase 2's BTreeMap | Ordering is upstream responsibility — don't re-sort |
| Column ordering | Custom sort | Already guaranteed by Phase 2's ordinal_position sort | Same — upstream provides this |
| PascalCase conversion | New function | `typemap::to_pascal_case()` | Already exists and tested |

**Key insight:** Phase 2's `assemble()` already guarantees tables are alphabetical and columns are in ordinal_position order. Phase 4 just iterates in the order given.

## Common Pitfalls

### Pitfall 1: Non-Deterministic Import Order
**What goes wrong:** Using `HashSet` for import collection produces different ordering across runs
**Why it happens:** `HashSet` uses a random hash seed per process
**How to avoid:** Use `BTreeSet<String>` exclusively for any collection that affects output ordering
**Warning signs:** Running the tool twice produces different output (byte-for-byte comparison fails)

### Pitfall 2: Optional Wrapping Semantics Confusion
**What goes wrong:** Confusing "nullable column" Optional wrapping with "Update model" Optional wrapping
**Why it happens:** Both use `Optional[T]` but for different reasons
**How to avoid:** Clearly separate the two concerns:
- **Nullable columns** (Base/Create/Read): `is_nullable=true` → `Optional[T] = None`
- **Update model**: ALL fields → `Optional[T] = None` regardless of nullability
- A nullable column in Update: still just `Optional[T] = None` (no double-wrapping like `Optional[Optional[T]]`)

### Pitfall 3: Import Collection Missing Edge Cases
**What goes wrong:** Missing `typing.Optional` import when it's needed, or including it when not needed
**Why it happens:** `Optional` is needed if ANY nullable column exists in ANY table, OR if ANY Update model is generated (which is always)
**How to avoid:** Since every table generates an Update model, `typing.Optional` is always needed if there's at least one table. Collect `Optional` import during the pre-pass.

### Pitfall 4: Enum Variant Name Collisions
**What goes wrong:** Two different PG enum values normalize to the same Python identifier
**Why it happens:** e.g., "in-progress" and "in progress" both become "in_progress"
**How to avoid:** For v1, accept this as a known limitation — document it. The requirement (GEN-06) specifies the normalization rules but doesn't require collision detection. If needed later, append a numeric suffix.

### Pitfall 5: Python Comment Syntax for Header
**What goes wrong:** Using `##` without the leading `#` — `## AUTO-GENERATED` is not a valid Python comment
**Why it happens:** GEN-07 says the file "opens with `## AUTO-GENERATED FILE. DO NOT EDIT.`" — ambiguous whether this is a Python comment
**How to avoid:** Emit as `# ## AUTO-GENERATED FILE. DO NOT EDIT.` — the `#` makes it a valid Python comment, the `##` is the visual marker specified in the requirement. Alternatively, emit exactly `## AUTO-GENERATED FILE. DO NOT EDIT.` — in Python, `##` is a valid comment (it's `#` followed by `# AUTO-GENERATED...`). Both `#` and `##` are valid Python comments.

### Pitfall 6: Empty Table Edge Case
**What goes wrong:** A table with zero columns (unlikely but possible) generates an empty class body
**Why it happens:** Postgres allows empty tables; introspection would return a table with no columns
**How to avoid:** Emit `pass` as the class body when a table has no columns (Pydantic allows this)

### Pitfall 7: Create Model Excludes All Fields
**What goes wrong:** If every column in a table is either a PK or has a default, `{Table}Create` has zero fields
**Why it happens:** Common pattern: `id` (PK) + `created_at` (default) + `updated_at` (default) — all excluded
**How to avoid:** Emit `pass` as class body when no fields remain after filtering

## Code Examples

### Example 1: Complete Generated Output Structure
```python
# ## AUTO-GENERATED FILE. DO NOT EDIT.

import datetime
import uuid
from enum import Enum
from typing import Optional

from pydantic import BaseModel


class OrderStatus(str, Enum):
    pending = "pending"
    in_progress = "in_progress"
    completed = "completed"


class OrderBase(BaseModel):
    id: uuid.UUID
    status: OrderStatus
    total: float
    notes: Optional[str] = None
    created_at: datetime.datetime


class OrderCreate(BaseModel):
    status: OrderStatus
    total: float
    notes: Optional[str] = None


class OrderUpdate(BaseModel):
    id: Optional[uuid.UUID] = None
    status: Optional[OrderStatus] = None
    total: Optional[float] = None
    notes: Optional[str] = None
    created_at: Optional[datetime.datetime] = None


class OrderRead(BaseModel):
    id: uuid.UUID
    status: OrderStatus
    total: float
    notes: Optional[str] = None
    created_at: datetime.datetime
```

### Example 2: Import Block Construction (Rust)
```rust
fn collect_imports(schema: &DatabaseSchema, imports: &mut BTreeSet<String>) {
    let known_enums: HashSet<String> = schema.enums.iter().map(|e| e.name.clone()).collect();
    
    // Always need BaseModel if there are tables
    if !schema.tables.is_empty() {
        imports.insert("from pydantic import BaseModel".into());
    }
    
    // Always need Optional if there are tables (Update models always use it)
    if !schema.tables.is_empty() {
        imports.insert("from typing import Optional".into());
    }
    
    // Need Enum if there are enum types
    if !schema.enums.is_empty() {
        imports.insert("from enum import Enum".into());
    }
    
    // Collect from column type mappings
    for table in &schema.tables {
        for col in &table.columns {
            let mapped = map_column_type(
                &col.data_type, &col.udt_name,
                &schema.array_element_types, &known_enums,
            );
            if let Some(module) = &mapped.import {
                imports.insert(format!("import {}", module));
            }
        }
    }
}
```

### Example 3: Model Field Emission (Rust)
```rust
enum ModelVariant {
    Base,
    Create,
    Update,
    Read,
}

fn should_include_field(col: &Column, table: &Table, variant: &ModelVariant) -> bool {
    match variant {
        ModelVariant::Create => {
            // Exclude PK columns and columns with defaults
            !table.primary_key.contains(&col.name) && !col.has_default
        }
        // Base, Update, Read include all fields
        _ => true,
    }
}

fn format_field(col: &Column, mapped: &MappedType, variant: &ModelVariant) -> String {
    match variant {
        ModelVariant::Update => {
            // All fields Optional with default None
            format!("    {}: Optional[{}] = None", col.name, mapped.python_type)
        }
        _ => {
            // Nullable fields get Optional wrapping
            if col.is_nullable {
                format!("    {}: Optional[{}] = None", col.name, mapped.python_type)
            } else {
                format!("    {}: {}", col.name, mapped.python_type)
            }
        }
    }
}
```

### Example 4: Enum Generation (Rust)
```rust
fn write_enums(out: &mut String, enums: &[PgEnum]) {
    for pg_enum in enums {
        let class_name = to_pascal_case(&pg_enum.name);
        writeln!(out).unwrap();
        writeln!(out).unwrap();
        writeln!(out, "class {}(str, Enum):", class_name).unwrap();
        for variant in &pg_enum.variants {
            let normalized = normalize_enum_variant(variant);
            writeln!(out, "    {} = \"{}\"", normalized, variant).unwrap();
        }
    }
}
```

### Example 5: Deterministic Import Grouping
```python
# Standard library imports (sorted)
import datetime
import uuid

# Third-party imports (sorted)  
from enum import Enum
from typing import Optional

# Pydantic import
from pydantic import BaseModel
```

**Refined approach:** Group imports by type for Python style:
1. `import X` lines (stdlib modules like `datetime`, `uuid`) — sorted
2. `from X import Y` lines (stdlib like `enum.Enum`, `typing.Optional`) — sorted
3. `from pydantic import BaseModel` (third-party) — separated by blank line

This matches PEP 8 / isort conventions and produces cleaner, more idiomatic Python.

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `from typing import List` | `list[T]` (lowercase) | Python 3.9+ / Pydantic v2 | Use `list[T]` not `List[T]` — already done in typemap.rs |
| `from typing import Dict` | `dict` (lowercase) | Python 3.9+ / Pydantic v2 | Use `dict` not `Dict` — already done in typemap.rs |
| Pydantic v1 `orm_mode` | Pydantic v2 `model_config` | Pydantic v2 (2023) | Not needed for basic models; no ORM mode required |
| `from typing import Optional` | `X | None` (PEP 604) | Python 3.10+ | Could use `T | None` instead of `Optional[T]`, but `Optional` is more explicit and universally compatible |

**Note on `Optional` vs `T | None`:** The requirement (GEN-03) explicitly says "Optional[T] = None", so we use `Optional[T]` from `typing`. This is the safer choice for broader Python version compatibility.

## Open Questions

1. **Header Comment: `#` vs `##`**
   - What we know: GEN-07 specifies the file "opens with `## AUTO-GENERATED FILE. DO NOT EDIT.`"
   - What's unclear: Whether this means literally `## AUTO-GENERATED...` (valid Python — `#` starts comment, `#` is part of comment text) or `# ## AUTO-GENERATED...` (more conventional)
   - Recommendation: Use `# ## AUTO-GENERATED FILE. DO NOT EDIT.` — the leading `#` is unambiguously a Python comment, and `##` is preserved as the visual marker. If the requirement means the literal string `## AUTO-GENERATED FILE. DO NOT EDIT.`, that also works as a Python comment since `#` starts the comment.

2. **Blank Lines Between Sections**
   - What we know: PEP 8 specifies two blank lines between top-level definitions
   - What's unclear: Exact spacing between header comment, import block, and first class
   - Recommendation: Two blank lines between each top-level section (after imports, between classes). This is standard Python and passes all linters.

3. **Enum Value Quoting**
   - What we know: Enum values should be the original PostgreSQL variant string (for serialization compatibility)
   - What's unclear: Whether to use single quotes or double quotes in the generated Python
   - Recommendation: Use double quotes (`"value"`) — consistent and unambiguous. The normalized name is the Python identifier, the original string is the value.

## Sources

### Primary (HIGH confidence)
- Codebase analysis: `src/schema.rs`, `src/typemap.rs`, `src/introspect.rs`, `src/lib.rs` — direct inspection of all types and functions
- `REQUIREMENTS.md` — GEN-01 through GEN-09 requirement definitions
- `STATE.md` — locked decisions (BTreeMap ordering, no itertools, etc.)
- Phase 3 summaries (03-01, 03-02) — `MappedType` contract, `to_pascal_case()`, `map_column_type()` API

### Secondary (MEDIUM confidence)
- Python PEP 8 import ordering conventions — well-established community standard
- Pydantic v2 BaseModel field declaration patterns — standard usage

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — no external dependencies needed; stdlib-only solution using established Rust patterns
- Architecture: HIGH — pure function with clear input (DatabaseSchema) and output (String); all upstream data structures are fully understood from codebase inspection
- Pitfalls: HIGH — all pitfalls identified from direct analysis of requirements vs. data structures; determinism guarantee is well-understood via BTreeSet/BTreeMap

**Research date:** 2026-02-25
**Valid until:** Indefinite — this is pure code generation with no external dependency version concerns

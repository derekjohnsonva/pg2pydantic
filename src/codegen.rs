//! Python code generation — enum classes and Pydantic model classes.
//!
//! This module converts the in-memory `DatabaseSchema` into Python source code.
//! It produces a complete, deterministic Python file with header, sorted imports,
//! enum classes, and four model variants (Base, Create, Update, Read) per table.

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write;

use crate::schema::{Column, DatabaseSchema, PgEnum, Table};
use crate::typemap::{map_column_type, to_pascal_case};

/// Normalize a PostgreSQL enum variant string into a valid Python identifier.
///
/// Rules:
/// - Spaces and hyphens become underscores
/// - Non-alphanumeric characters (except `_`) are stripped
/// - If the result starts with a digit, prefix with `_`
/// - If the result is empty, return `"_"`
pub fn normalize_enum_variant(variant: &str) -> String {
    let trimmed = variant.trim();
    let mut result = String::with_capacity(trimmed.len());
    for ch in trimmed.chars() {
        if ch == ' ' || ch == '-' {
            result.push('_');
        } else if ch.is_alphanumeric() || ch == '_' {
            result.push(ch);
        }
        // else: strip non-alphanumeric, non-underscore characters
    }
    if result.is_empty() {
        return "_".into();
    }
    if result.starts_with(|c: char| c.is_ascii_digit()) {
        result.insert(0, '_');
    }
    result
}

/// Write Python `class {Name}(str, Enum):` blocks for each PostgreSQL enum type.
///
/// Each enum is preceded by two blank lines (Python PEP 8 top-level spacing).
/// Variant names are normalized via `normalize_enum_variant`; values preserve
/// the original PostgreSQL string in double quotes.
fn write_enums(out: &mut String, enums: &[PgEnum]) {
    for pg_enum in enums {
        let class_name = to_pascal_case(&pg_enum.name);
        write!(out, "\n\nclass {}(str, Enum):\n", class_name).unwrap();
        for variant in &pg_enum.variants {
            let normalized = normalize_enum_variant(variant);
            write!(out, "    {} = \"{}\"\n", normalized, variant).unwrap();
        }
    }
}

/// Which model variant to generate.
enum ModelVariant {
    Base,
    Create,
    Update,
    Read,
}

/// Build the set of known enum type names from the schema.
fn known_enum_names(schema: &DatabaseSchema) -> HashSet<String> {
    schema.enums.iter().map(|e| e.name.clone()).collect()
}

/// Collect all Python imports needed by the schema into a sorted set.
///
/// Adds `from pydantic import BaseModel` and `from typing import Optional` if any tables exist,
/// `from enum import Enum` if any enums exist, and `import {module}` for each column type
/// that requires a Python module import (e.g. `import uuid`, `import datetime`).
fn collect_imports(
    schema: &DatabaseSchema,
    imports: &mut BTreeSet<String>,
    known_enums: &HashSet<String>,
) {
    if !schema.tables.is_empty() {
        imports.insert("from pydantic import BaseModel".into());
        imports.insert("from typing import Optional".into());
    }
    if !schema.enums.is_empty() {
        imports.insert("from enum import Enum".into());
    }

    for table in &schema.tables {
        for col in &table.columns {
            let mapped = map_column_type(
                &col.data_type,
                &col.udt_name,
                &schema.array_element_types,
                known_enums,
            );
            if let Some(module) = mapped.import {
                imports.insert(format!("import {}", module));
            }
        }
    }
}

/// Write the auto-generated file header comment.
fn write_header(out: &mut String) {
    write!(out, "# ## AUTO-GENERATED FILE. DO NOT EDIT.\n").unwrap();
}

/// Write the import block: `import X` first, then `from X import Y` (excluding pydantic),
/// then a blank line, then `from pydantic import BaseModel`.
///
/// BTreeSet guarantees alphabetical ordering within each group.
fn write_imports(out: &mut String, imports: &BTreeSet<String>) {
    if imports.is_empty() {
        return;
    }

    out.push('\n');

    // Group 1: `import X` lines (sorted by BTreeSet)
    for imp in imports {
        if imp.starts_with("import ") {
            write!(out, "{}\n", imp).unwrap();
        }
    }

    // Group 2: `from X import Y` lines excluding pydantic (sorted by BTreeSet)
    for imp in imports {
        if imp.starts_with("from ") && !imp.starts_with("from pydantic") {
            write!(out, "{}\n", imp).unwrap();
        }
    }

    // Blank line separator before pydantic
    out.push('\n');

    // Group 3: pydantic import
    for imp in imports {
        if imp.starts_with("from pydantic") {
            write!(out, "{}\n", imp).unwrap();
        }
    }
}

/// Whether a column should be included in the given model variant.
///
/// - Base, Update, Read: all columns included
/// - Create: exclude columns that are in the primary key OR have a default value
fn should_include_field(col: &Column, table: &Table, variant: &ModelVariant) -> bool {
    match variant {
        ModelVariant::Create => !table.primary_key.contains(&col.name) && !col.has_default,
        ModelVariant::Base | ModelVariant::Update | ModelVariant::Read => true,
    }
}

/// Format a single field line for a model class.
///
/// - Update variant: always `    {name}: Optional[{type}] = None`
/// - Other variants: if nullable → `    {name}: Optional[{type}] = None`, else `    {name}: {type}`
fn format_field(
    col_name: &str,
    python_type: &str,
    is_nullable: bool,
    variant: &ModelVariant,
) -> String {
    match variant {
        ModelVariant::Update => format!("    {}: Optional[{}] = None\n", col_name, python_type),
        _ => {
            if is_nullable {
                format!("    {}: Optional[{}] = None\n", col_name, python_type)
            } else {
                format!("    {}: {}\n", col_name, python_type)
            }
        }
    }
}

/// Write a single model class (e.g. OrderBase, OrderCreate, etc.).
///
/// Class name is PascalCase(table_name) + variant suffix.
/// Two blank lines precede each class (PEP 8).
/// If no fields are included (e.g. Create with all PK/default columns), emits `    pass`.
fn write_model(
    out: &mut String,
    table: &Table,
    variant: &ModelVariant,
    schema: &DatabaseSchema,
    known_enums: &HashSet<String>,
) {
    let suffix = match variant {
        ModelVariant::Base => "Base",
        ModelVariant::Create => "Create",
        ModelVariant::Update => "Update",
        ModelVariant::Read => "Read",
    };
    let class_name = format!("{}{}", to_pascal_case(&table.name), suffix);

    write!(out, "\n\nclass {}(BaseModel):\n", class_name).unwrap();

    let mut field_count = 0;

    for col in &table.columns {
        if !should_include_field(col, table, variant) {
            continue;
        }
        let mapped = map_column_type(
            &col.data_type,
            &col.udt_name,
            &schema.array_element_types,
            known_enums,
        );
        let field_line = format_field(&col.name, &mapped.python_type, col.is_nullable, variant);
        out.push_str(&field_line);
        field_count += 1;
    }

    if field_count == 0 {
        write!(out, "    pass\n").unwrap();
    }
}

/// Write all four model variants for each table in alphabetical order.
fn write_models(out: &mut String, schema: &DatabaseSchema, known_enums: &HashSet<String>) {
    let mut sorted_tables: Vec<&Table> = schema.tables.iter().collect();
    sorted_tables.sort_by_key(|t| &t.name);

    for table in sorted_tables {
        write_model(out, table, &ModelVariant::Base, schema, known_enums);
        write_model(out, table, &ModelVariant::Create, schema, known_enums);
        write_model(out, table, &ModelVariant::Update, schema, known_enums);
        write_model(out, table, &ModelVariant::Read, schema, known_enums);
    }
}

/// Generate a complete Python file from a DatabaseSchema.
///
/// The output includes:
/// - Header comment
/// - Sorted, minimal import block (PEP 8 grouped)
/// - Enum classes (ordered as provided by schema)
/// - Four model variants per table (Base, Create, Update, Read)
///
/// Tables appear in alphabetical order; columns in ordinal_position order.
/// Calling this function twice with identical input produces byte-for-byte identical output.
pub fn generate(schema: &DatabaseSchema) -> String {
    let mut out = String::new();
    let mut imports = BTreeSet::new();
    let known_enums = known_enum_names(schema);

    collect_imports(schema, &mut imports, &known_enums);
    write_header(&mut out);
    write_imports(&mut out, &imports);
    write_enums(&mut out, &schema.enums);
    write_models(&mut out, schema, &known_enums);

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{Column, DatabaseSchema, ForeignKey, PgEnum, Table};
    use insta::assert_snapshot;
    use std::collections::HashMap;

    // ── normalize_enum_variant tests ────────────────────────────────

    #[test]
    fn normalize_simple() {
        assert_eq!(normalize_enum_variant("pending"), "pending");
    }

    #[test]
    fn normalize_space_to_underscore() {
        assert_eq!(normalize_enum_variant("in progress"), "in_progress");
    }

    #[test]
    fn normalize_hyphen_to_underscore() {
        assert_eq!(normalize_enum_variant("in-progress"), "in_progress");
    }

    #[test]
    fn normalize_leading_digit() {
        assert_eq!(normalize_enum_variant("3rd_class"), "_3rd_class");
    }

    #[test]
    fn normalize_strip_non_alphanumeric() {
        assert_eq!(normalize_enum_variant("hello world!"), "hello_world");
    }

    #[test]
    fn normalize_empty_string() {
        assert_eq!(normalize_enum_variant(""), "_");
    }

    #[test]
    fn normalize_whitespace_only() {
        assert_eq!(normalize_enum_variant("  "), "_");
    }

    #[test]
    fn normalize_hyphens_only() {
        assert_eq!(normalize_enum_variant("---"), "___");
    }

    #[test]
    fn normalize_digits_only() {
        assert_eq!(normalize_enum_variant("123"), "_123");
    }

    // ── write_enums tests ───────────────────────────────────────────

    #[test]
    fn write_enums_order_status() {
        let enums = vec![PgEnum {
            name: "order_status".into(),
            variants: vec!["pending".into(), "in progress".into(), "completed".into()],
        }];
        let mut out = String::new();
        write_enums(&mut out, &enums);
        let expected = concat!(
            "\n\nclass OrderStatus(str, Enum):\n",
            "    pending = \"pending\"\n",
            "    in_progress = \"in progress\"\n",
            "    completed = \"completed\"\n",
        );
        assert_eq!(out, expected);
    }

    #[test]
    fn write_enums_multiple() {
        let enums = vec![
            PgEnum {
                name: "role".into(),
                variants: vec!["admin".into(), "user".into()],
            },
            PgEnum {
                name: "order_status".into(),
                variants: vec!["pending".into(), "shipped".into()],
            },
        ];
        let mut out = String::new();
        write_enums(&mut out, &enums);
        let expected = concat!(
            "\n\nclass Role(str, Enum):\n",
            "    admin = \"admin\"\n",
            "    user = \"user\"\n",
            "\n\nclass OrderStatus(str, Enum):\n",
            "    pending = \"pending\"\n",
            "    shipped = \"shipped\"\n",
        );
        assert_eq!(out, expected);
    }

    #[test]
    fn write_enums_empty_list() {
        let enums: Vec<PgEnum> = vec![];
        let mut out = String::new();
        write_enums(&mut out, &enums);
        assert_eq!(out, "");
    }

    // ── Helper: build test schemas ──────────────────────────────────

    fn make_column(
        name: &str,
        data_type: &str,
        udt_name: &str,
        is_nullable: bool,
        has_default: bool,
        ordinal: i32,
    ) -> Column {
        Column {
            name: name.into(),
            data_type: data_type.into(),
            udt_name: udt_name.into(),
            is_nullable,
            has_default,
            ordinal_position: ordinal,
        }
    }

    fn orders_schema() -> DatabaseSchema {
        DatabaseSchema {
            tables: vec![Table {
                name: "orders".into(),
                columns: vec![
                    make_column("id", "uuid", "uuid", false, true, 1),
                    make_column("status", "USER-DEFINED", "order_status", false, false, 2),
                    make_column("total", "double precision", "float8", false, false, 3),
                    make_column("notes", "text", "text", true, false, 4),
                    make_column(
                        "created_at",
                        "timestamp with time zone",
                        "timestamptz",
                        false,
                        true,
                        5,
                    ),
                ],
                primary_key: vec!["id".into()],
                foreign_keys: vec![],
            }],
            enums: vec![PgEnum {
                name: "order_status".into(),
                variants: vec!["pending".into(), "in_progress".into(), "completed".into()],
            }],
            array_element_types: HashMap::new(),
        }
    }

    fn empty_schema() -> DatabaseSchema {
        DatabaseSchema {
            tables: vec![],
            enums: vec![],
            array_element_types: HashMap::new(),
        }
    }

    fn all_defaults_table_schema() -> DatabaseSchema {
        // Table where all columns are PK or have defaults → Create model has `pass`
        DatabaseSchema {
            tables: vec![Table {
                name: "audit_log".into(),
                columns: vec![
                    make_column("id", "integer", "int4", false, true, 1),
                    make_column(
                        "created_at",
                        "timestamp with time zone",
                        "timestamptz",
                        false,
                        true,
                        2,
                    ),
                ],
                primary_key: vec!["id".into()],
                foreign_keys: vec![],
            }],
            enums: vec![],
            array_element_types: HashMap::new(),
        }
    }

    fn multi_table_schema() -> DatabaseSchema {
        // Two tables: "users" and "categories" — should appear in alphabetical order
        DatabaseSchema {
            tables: vec![
                Table {
                    name: "users".into(),
                    columns: vec![
                        make_column("id", "uuid", "uuid", false, true, 1),
                        make_column("email", "character varying", "varchar", false, false, 2),
                    ],
                    primary_key: vec!["id".into()],
                    foreign_keys: vec![],
                },
                Table {
                    name: "categories".into(),
                    columns: vec![
                        make_column("id", "integer", "int4", false, true, 1),
                        make_column("name", "text", "text", false, false, 2),
                    ],
                    primary_key: vec!["id".into()],
                    foreign_keys: vec![],
                },
            ],
            enums: vec![],
            array_element_types: HashMap::new(),
        }
    }

    // ── generate() tests ────────────────────────────────────────────

    #[test]
    fn generate_single_table_with_enum() {
        let schema = orders_schema();
        let output = generate(&schema);

        // Table "orders" → PascalCase "Orders" + suffix
        let expected = concat!(
            "# ## AUTO-GENERATED FILE. DO NOT EDIT.\n",
            "\n",
            "import datetime\n",
            "import uuid\n",
            "from enum import Enum\n",
            "from typing import Optional\n",
            "\n",
            "from pydantic import BaseModel\n",
            "\n",
            "\n",
            "class OrderStatus(str, Enum):\n",
            "    pending = \"pending\"\n",
            "    in_progress = \"in_progress\"\n",
            "    completed = \"completed\"\n",
            "\n",
            "\n",
            "class OrdersBase(BaseModel):\n",
            "    id: uuid.UUID\n",
            "    status: OrderStatus\n",
            "    total: float\n",
            "    notes: Optional[str] = None\n",
            "    created_at: datetime.datetime\n",
            "\n",
            "\n",
            "class OrdersCreate(BaseModel):\n",
            "    status: OrderStatus\n",
            "    total: float\n",
            "    notes: Optional[str] = None\n",
            "\n",
            "\n",
            "class OrdersUpdate(BaseModel):\n",
            "    id: Optional[uuid.UUID] = None\n",
            "    status: Optional[OrderStatus] = None\n",
            "    total: Optional[float] = None\n",
            "    notes: Optional[str] = None\n",
            "    created_at: Optional[datetime.datetime] = None\n",
            "\n",
            "\n",
            "class OrdersRead(BaseModel):\n",
            "    id: uuid.UUID\n",
            "    status: OrderStatus\n",
            "    total: float\n",
            "    notes: Optional[str] = None\n",
            "    created_at: datetime.datetime\n",
        );

        assert_eq!(output, expected);
    }

    #[test]
    fn generate_empty_schema() {
        let schema = empty_schema();
        let output = generate(&schema);
        // Empty schema: header only, no imports, no classes
        assert_eq!(output, "# ## AUTO-GENERATED FILE. DO NOT EDIT.\n");
    }

    #[test]
    fn generate_create_model_pass_body() {
        let schema = all_defaults_table_schema();
        let output = generate(&schema);
        // The Create model should have `pass` since all columns are PK or have defaults
        assert!(output.contains("class AuditLogCreate(BaseModel):\n    pass\n"));
    }

    #[test]
    fn generate_multi_table_alphabetical() {
        let schema = multi_table_schema();
        let output = generate(&schema);
        // "categories" → "Categories" should appear before "users" → "Users" (alphabetical)
        let cat_pos = output
            .find("class CategoriesBase")
            .expect("CategoriesBase not found");
        let usr_pos = output.find("class UsersBase").expect("UsersBase not found");
        assert!(
            cat_pos < usr_pos,
            "categories should come before users in alphabetical order"
        );
    }

    #[test]
    fn generate_deterministic() {
        let schema = orders_schema();
        let output1 = generate(&schema);
        let output2 = generate(&schema);
        assert_eq!(
            output1, output2,
            "generate() must be deterministic: same input → same output"
        );
    }

    // ── should_include_field tests ──────────────────────────────────

    #[test]
    fn should_include_base_always() {
        let table = Table {
            name: "t".into(),
            columns: vec![make_column("id", "uuid", "uuid", false, true, 1)],
            primary_key: vec!["id".into()],
            foreign_keys: vec![],
        };
        let col = &table.columns[0];
        assert!(should_include_field(col, &table, &ModelVariant::Base));
    }

    #[test]
    fn should_exclude_pk_from_create() {
        let table = Table {
            name: "t".into(),
            columns: vec![make_column("id", "uuid", "uuid", false, true, 1)],
            primary_key: vec!["id".into()],
            foreign_keys: vec![],
        };
        let col = &table.columns[0];
        assert!(!should_include_field(col, &table, &ModelVariant::Create));
    }

    #[test]
    fn should_exclude_default_from_create() {
        let table = Table {
            name: "t".into(),
            columns: vec![make_column(
                "created_at",
                "timestamptz",
                "timestamptz",
                false,
                true,
                1,
            )],
            primary_key: vec![],
            foreign_keys: vec![],
        };
        let col = &table.columns[0];
        assert!(!should_include_field(col, &table, &ModelVariant::Create));
    }

    #[test]
    fn should_include_non_pk_non_default_in_create() {
        let table = Table {
            name: "t".into(),
            columns: vec![make_column("email", "text", "text", false, false, 1)],
            primary_key: vec![],
            foreign_keys: vec![],
        };
        let col = &table.columns[0];
        assert!(should_include_field(col, &table, &ModelVariant::Create));
    }

    #[test]
    fn should_include_update_always() {
        let table = Table {
            name: "t".into(),
            columns: vec![make_column("id", "uuid", "uuid", false, true, 1)],
            primary_key: vec!["id".into()],
            foreign_keys: vec![],
        };
        let col = &table.columns[0];
        assert!(should_include_field(col, &table, &ModelVariant::Update));
    }

    #[test]
    fn should_include_read_always() {
        let table = Table {
            name: "t".into(),
            columns: vec![make_column("id", "uuid", "uuid", false, true, 1)],
            primary_key: vec!["id".into()],
            foreign_keys: vec![],
        };
        let col = &table.columns[0];
        assert!(should_include_field(col, &table, &ModelVariant::Read));
    }

    // ── format_field tests ──────────────────────────────────────────

    #[test]
    fn format_field_not_nullable_base() {
        let result = format_field("email", "str", false, &ModelVariant::Base);
        assert_eq!(result, "    email: str\n");
    }

    #[test]
    fn format_field_nullable_base() {
        let result = format_field("notes", "str", true, &ModelVariant::Base);
        assert_eq!(result, "    notes: Optional[str] = None\n");
    }

    #[test]
    fn format_field_update_always_optional() {
        let result = format_field("email", "str", false, &ModelVariant::Update);
        assert_eq!(result, "    email: Optional[str] = None\n");
    }

    #[test]
    fn format_field_nullable_update() {
        let result = format_field("notes", "str", true, &ModelVariant::Update);
        assert_eq!(result, "    notes: Optional[str] = None\n");
    }

    // ── collect_imports tests ───────────────────────────────────────

    #[test]
    fn collect_imports_includes_pydantic_for_tables() {
        let schema = orders_schema();
        let known_enums = known_enum_names(&schema);
        let mut imports = BTreeSet::new();
        collect_imports(&schema, &mut imports, &known_enums);
        assert!(imports.contains("from pydantic import BaseModel"));
        assert!(imports.contains("from typing import Optional"));
    }

    #[test]
    fn collect_imports_includes_enum_for_enums() {
        let schema = orders_schema();
        let known_enums = known_enum_names(&schema);
        let mut imports = BTreeSet::new();
        collect_imports(&schema, &mut imports, &known_enums);
        assert!(imports.contains("from enum import Enum"));
    }

    #[test]
    fn collect_imports_includes_module_imports() {
        let schema = orders_schema();
        let known_enums = known_enum_names(&schema);
        let mut imports = BTreeSet::new();
        collect_imports(&schema, &mut imports, &known_enums);
        assert!(imports.contains("import datetime"));
        assert!(imports.contains("import uuid"));
    }

    #[test]
    fn collect_imports_empty_schema() {
        let schema = empty_schema();
        let known_enums = known_enum_names(&schema);
        let mut imports = BTreeSet::new();
        collect_imports(&schema, &mut imports, &known_enums);
        assert!(imports.is_empty());
    }

    // ── write_header tests ──────────────────────────────────────────

    #[test]
    fn write_header_output() {
        let mut out = String::new();
        write_header(&mut out);
        assert_eq!(out, "# ## AUTO-GENERATED FILE. DO NOT EDIT.\n");
    }

    // ── write_imports tests ─────────────────────────────────────────

    #[test]
    fn write_imports_grouped_and_sorted() {
        let mut imports = BTreeSet::new();
        imports.insert("import uuid".into());
        imports.insert("import datetime".into());
        imports.insert("from enum import Enum".into());
        imports.insert("from typing import Optional".into());
        imports.insert("from pydantic import BaseModel".into());

        let mut out = String::new();
        write_imports(&mut out, &imports);

        let expected = concat!(
            "\n",
            "import datetime\n",
            "import uuid\n",
            "from enum import Enum\n",
            "from typing import Optional\n",
            "\n",
            "from pydantic import BaseModel\n",
        );
        assert_eq!(out, expected);
    }

    #[test]
    fn write_imports_empty() {
        let imports = BTreeSet::new();
        let mut out = String::new();
        write_imports(&mut out, &imports);
        assert_eq!(out, "");
    }

    // ── Header line test ────────────────────────────────────────────

    #[test]
    fn generate_starts_with_header() {
        let schema = orders_schema();
        let output = generate(&schema);
        assert!(output.starts_with("# ## AUTO-GENERATED FILE. DO NOT EDIT.\n"));
    }

    // ── Snapshot tests ───────────────────────────────────────────────

    /// Rich fixture schema exercising all 9 type cases, enum normalization,
    /// multi-table sorting, nullable columns, PK + default exclusion from Create,
    /// and foreign keys.
    fn rich_fixture_schema() -> DatabaseSchema {
        DatabaseSchema {
            tables: vec![
                // "products" appears second alphabetically after "categories"
                Table {
                    name: "products".into(),
                    columns: vec![
                        // TYPE-01: uuid PK with default
                        make_column("id", "uuid", "uuid", false, true, 1),
                        // TYPE-05: text, not null
                        make_column("name", "text", "text", false, false, 2),
                        // TYPE-03: numeric, not null
                        make_column("price", "numeric", "numeric", false, false, 3),
                        // TYPE-05: text, nullable
                        make_column("description", "text", "text", true, false, 4),
                        // TYPE-04: boolean, not null, has_default
                        make_column("is_active", "boolean", "bool", false, true, 5),
                        // TYPE-06: jsonb, nullable
                        make_column("metadata", "jsonb", "jsonb", true, false, 6),
                        // TYPE-08: ARRAY of text, nullable
                        make_column("tags", "ARRAY", "_text", true, false, 7),
                        // TYPE-02: integer FK → categories.id
                        make_column("category_id", "integer", "int4", false, false, 8),
                        // TYPE-09: USER-DEFINED enum
                        make_column("status", "USER-DEFINED", "product_status", false, false, 9),
                        // TYPE-07: timestamptz, not null, has_default
                        make_column(
                            "created_at",
                            "timestamp with time zone",
                            "timestamptz",
                            false,
                            true,
                            10,
                        ),
                        // TYPE-07: date, nullable
                        make_column("release_date", "date", "date", true, false, 11),
                    ],
                    primary_key: vec!["id".into()],
                    foreign_keys: vec![ForeignKey {
                        column_name: "category_id".into(),
                        referenced_table: "categories".into(),
                        referenced_column: "id".into(),
                    }],
                },
                // "categories" appears first alphabetically
                Table {
                    name: "categories".into(),
                    columns: vec![
                        // TYPE-02: integer PK with default (serial)
                        make_column("id", "integer", "int4", false, true, 1),
                        // TYPE-05: varchar, not null
                        make_column("name", "character varying", "varchar", false, false, 2),
                        // TYPE-02: integer, nullable (self-referential parent)
                        make_column("parent_id", "integer", "int4", true, false, 3),
                    ],
                    primary_key: vec!["id".into()],
                    foreign_keys: vec![],
                },
            ],
            enums: vec![PgEnum {
                name: "product_status".into(),
                variants: vec![
                    "active".into(),
                    "on hold".into(),
                    "out-of-stock".into(),
                    "3rd party".into(),
                ],
            }],
            array_element_types: {
                let mut m = HashMap::new();
                m.insert("_text".into(), "text".into());
                m
            },
        }
    }

    #[test]
    fn snapshot_rich_schema() {
        let schema = rich_fixture_schema();
        let output = generate(&schema);
        assert_snapshot!(output);
    }
}

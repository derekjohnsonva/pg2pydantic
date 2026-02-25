use crate::schema::{Column, DatabaseSchema, ForeignKey, PgEnum, Table};
use anyhow::{Context, Result};
use std::collections::BTreeMap;
use std::collections::HashMap;

#[derive(sqlx::FromRow)]
pub(crate) struct RawColumn {
    pub table_name: String,
    pub column_name: String,
    pub data_type: String,
    pub udt_name: String,
    pub is_nullable: String, // "YES" or "NO" — information_schema is character_data, NOT bool
    pub column_default: Option<String>,
    pub ordinal_position: i32,
}

#[derive(sqlx::FromRow)]
pub(crate) struct RawPkRow {
    pub table_name: String,
    pub column_name: String,
    #[allow(dead_code)]
    pub ordinal_position: i32,
}

#[derive(sqlx::FromRow)]
pub(crate) struct RawFkRow {
    pub table_name: String,
    pub column_name: String,
    pub referenced_table: String,
    pub referenced_column: String,
}

#[derive(sqlx::FromRow)]
pub(crate) struct RawEnumRow {
    pub enum_name: String,
    pub variant: String,
}

#[derive(sqlx::FromRow)]
pub(crate) struct RawArrayTypeRow {
    pub array_type_name: String,
    pub element_type_name: String,
}

// SQL string constants — filled in Plan 03
const SQL_COLUMNS: &str = "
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
";

const SQL_PRIMARY_KEYS: &str = "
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
";

const SQL_FOREIGN_KEYS: &str = "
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
";

const SQL_ENUMS: &str = "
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
";

const SQL_ARRAY_TYPES: &str = "
SELECT
    arr.typname   AS array_type_name,
    elem.typname  AS element_type_name
FROM pg_catalog.pg_type arr
JOIN pg_catalog.pg_type elem
    ON arr.typelem = elem.oid
WHERE arr.typcategory = 'A'
    AND arr.typelem != 0
";

async fn fetch_columns(pool: &sqlx::PgPool, schema: &str) -> Result<Vec<RawColumn>> {
    sqlx::query_as::<_, RawColumn>(SQL_COLUMNS)
        .bind(schema)
        .fetch_all(pool)
        .await
        .with_context(|| "Failed to query columns")
}

async fn fetch_primary_keys(pool: &sqlx::PgPool, schema: &str) -> Result<Vec<RawPkRow>> {
    sqlx::query_as::<_, RawPkRow>(SQL_PRIMARY_KEYS)
        .bind(schema)
        .fetch_all(pool)
        .await
        .with_context(|| "Failed to query primary key constraints")
}

async fn fetch_foreign_keys(pool: &sqlx::PgPool, schema: &str) -> Result<Vec<RawFkRow>> {
    sqlx::query_as::<_, RawFkRow>(SQL_FOREIGN_KEYS)
        .bind(schema)
        .fetch_all(pool)
        .await
        .with_context(|| "Failed to query foreign key constraints")
}

async fn fetch_enums(pool: &sqlx::PgPool, schema: &str) -> Result<Vec<RawEnumRow>> {
    sqlx::query_as::<_, RawEnumRow>(SQL_ENUMS)
        .bind(schema)
        .fetch_all(pool)
        .await
        .with_context(|| "Failed to query enum types")
}

async fn fetch_array_types(pool: &sqlx::PgPool) -> Result<Vec<RawArrayTypeRow>> {
    sqlx::query_as::<_, RawArrayTypeRow>(SQL_ARRAY_TYPES)
        .fetch_all(pool)
        .await
        .with_context(|| "Failed to query array element types")
}

/// Introspect all tables, columns, primary keys, foreign keys, enum types,
/// and array element type mappings from the given PostgreSQL schema using
/// 5 concurrent catalog queries.
///
/// SEC-01: All `.with_context()` strings are static literals — never interpolate
/// the schema name or any credential into error messages.
pub async fn introspect(pool: &sqlx::PgPool, schema: &str) -> Result<DatabaseSchema> {
    let (raw_columns, raw_pks, raw_fks, raw_enums, raw_array_types) = tokio::join!(
        fetch_columns(pool, schema),
        fetch_primary_keys(pool, schema),
        fetch_foreign_keys(pool, schema),
        fetch_enums(pool, schema),
        fetch_array_types(pool),
    );
    // SEC-01: static context strings only — never interpolate schema or pool URL
    let raw_columns = raw_columns.with_context(|| "Failed to introspect columns")?;
    let raw_pks = raw_pks.with_context(|| "Failed to introspect primary keys")?;
    let raw_fks = raw_fks.with_context(|| "Failed to introspect foreign keys")?;
    let raw_enums = raw_enums.with_context(|| "Failed to introspect enum types")?;
    let raw_array_types =
        raw_array_types.with_context(|| "Failed to introspect array element types")?;
    let array_element_types: HashMap<String, String> = raw_array_types
        .into_iter()
        .map(|row| (row.array_type_name, row.element_type_name))
        .collect();
    Ok(assemble(
        raw_columns,
        raw_pks,
        raw_fks,
        raw_enums,
        array_element_types,
    ))
}

/// Assemble raw query rows into a clean `DatabaseSchema`.
///
/// This is a pure function — no async, no database, fully unit-testable.
/// Tables are sorted alphabetically by name (BTreeMap gives this for free).
/// Columns within each table are sorted by ordinal_position.
/// Enum variants preserve insertion order from the (already-sorted) query results.
pub(crate) fn assemble(
    raw_columns: Vec<RawColumn>,
    raw_pks: Vec<RawPkRow>,
    raw_fks: Vec<RawFkRow>,
    raw_enums: Vec<RawEnumRow>,
    array_element_types: HashMap<String, String>,
) -> DatabaseSchema {
    // Build PK lookup: table_name → Vec<column_name> (rows already ordered by ordinal_position from SQL)
    let mut pk_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for row in raw_pks {
        pk_map
            .entry(row.table_name)
            .or_default()
            .push(row.column_name);
    }

    // Build FK lookup: table_name → Vec<ForeignKey>
    let mut fk_map: BTreeMap<String, Vec<ForeignKey>> = BTreeMap::new();
    for row in raw_fks {
        fk_map.entry(row.table_name).or_default().push(ForeignKey {
            column_name: row.column_name,
            referenced_table: row.referenced_table,
            referenced_column: row.referenced_column,
        });
    }

    // Group columns by table_name. BTreeMap ensures alphabetical table ordering (GEN-09).
    let mut table_map: BTreeMap<String, Vec<Column>> = BTreeMap::new();
    for row in raw_columns {
        let col = Column {
            name: row.column_name,
            data_type: row.data_type,
            udt_name: row.udt_name,
            is_nullable: row.is_nullable == "YES",
            has_default: row.column_default.is_some(),
            ordinal_position: row.ordinal_position,
        };
        table_map.entry(row.table_name).or_default().push(col);
    }

    // Build tables — BTreeMap iteration is alphabetically ordered
    let tables = table_map
        .into_iter()
        .map(|(name, mut columns)| {
            columns.sort_by_key(|c| c.ordinal_position);
            Table {
                primary_key: pk_map.remove(&name).unwrap_or_default(),
                foreign_keys: fk_map.remove(&name).unwrap_or_default(),
                name,
                columns,
            }
        })
        .collect();

    // Build enums: group by name preserving SQL ORDER BY (typname, enumsortorder).
    // Use Vec of (name, variants) tuples to preserve insertion order from the sorted query.
    // HashMap does NOT preserve insertion order — use linear scan instead.
    let mut enum_acc: Vec<(String, Vec<String>)> = Vec::new();
    for row in raw_enums {
        match enum_acc.iter_mut().find(|(n, _)| n == &row.enum_name) {
            Some((_, variants)) => variants.push(row.variant),
            None => enum_acc.push((row.enum_name, vec![row.variant])),
        }
    }
    let enums = enum_acc
        .into_iter()
        .map(|(name, variants)| PgEnum { name, variants })
        .collect();

    DatabaseSchema {
        tables,
        enums,
        array_element_types,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_column(
        table_name: &str,
        column_name: &str,
        is_nullable: &str,
        column_default: Option<&str>,
        ordinal_position: i32,
    ) -> RawColumn {
        RawColumn {
            table_name: table_name.to_string(),
            column_name: column_name.to_string(),
            data_type: "text".to_string(),
            udt_name: "text".to_string(),
            is_nullable: is_nullable.to_string(),
            column_default: column_default.map(|s| s.to_string()),
            ordinal_position,
        }
    }

    fn make_pk(table_name: &str, column_name: &str, ordinal_position: i32) -> RawPkRow {
        RawPkRow {
            table_name: table_name.to_string(),
            column_name: column_name.to_string(),
            ordinal_position,
        }
    }

    fn make_fk(
        table_name: &str,
        column_name: &str,
        referenced_table: &str,
        referenced_column: &str,
    ) -> RawFkRow {
        RawFkRow {
            table_name: table_name.to_string(),
            column_name: column_name.to_string(),
            referenced_table: referenced_table.to_string(),
            referenced_column: referenced_column.to_string(),
        }
    }

    fn make_enum(enum_name: &str, variant: &str) -> RawEnumRow {
        RawEnumRow {
            enum_name: enum_name.to_string(),
            variant: variant.to_string(),
        }
    }

    #[test]
    fn test_column_nullable_yes() {
        let columns = vec![make_column("users", "email", "YES", None, 1)];
        let schema = assemble(columns, vec![], vec![], vec![], HashMap::new());
        let col = &schema.tables[0].columns[0];
        assert!(col.is_nullable, "is_nullable 'YES' should map to true");
    }

    #[test]
    fn test_column_nullable_no() {
        let columns = vec![make_column("users", "id", "NO", None, 1)];
        let schema = assemble(columns, vec![], vec![], vec![], HashMap::new());
        let col = &schema.tables[0].columns[0];
        assert!(!col.is_nullable, "is_nullable 'NO' should map to false");
    }

    #[test]
    fn test_column_has_default() {
        let with_default = make_column("users", "created_at", "NO", Some("now()"), 1);
        let no_default = make_column("users", "name", "NO", None, 2);
        let schema = assemble(vec![with_default, no_default], vec![], vec![], vec![], HashMap::new());
        let cols = &schema.tables[0].columns;
        // ordinal_position=1 is created_at, ordinal_position=2 is name
        let created_at = cols.iter().find(|c| c.name == "created_at").unwrap();
        let name = cols.iter().find(|c| c.name == "name").unwrap();
        assert!(
            created_at.has_default,
            "column_default Some(...) should map to has_default: true"
        );
        assert!(
            !name.has_default,
            "column_default None should map to has_default: false"
        );
    }

    #[test]
    fn test_pk_grouped_by_table() {
        let columns = vec![
            make_column("orders", "order_id", "NO", None, 1),
            make_column("orders", "item_id", "NO", None, 2),
        ];
        let pks = vec![
            make_pk("orders", "order_id", 1),
            make_pk("orders", "item_id", 2),
        ];
        let schema = assemble(columns, pks, vec![], vec![], HashMap::new());
        let table = &schema.tables[0];
        assert_eq!(
            table.primary_key,
            vec!["order_id".to_string(), "item_id".to_string()],
            "PK columns should appear in ordinal_position order"
        );
    }

    #[test]
    fn test_table_no_pk() {
        let columns = vec![make_column("logs", "message", "YES", None, 1)];
        let schema = assemble(columns, vec![], vec![], vec![], HashMap::new());
        let table = &schema.tables[0];
        assert!(
            table.primary_key.is_empty(),
            "table with no PK rows should have primary_key: vec![]"
        );
    }

    #[test]
    fn test_enum_variants_order_preserved() {
        // Enum rows arrive pre-sorted from SQL (by typname, enumsortorder)
        let enums = vec![
            make_enum("status", "pending"),
            make_enum("status", "active"),
            make_enum("status", "archived"),
        ];
        let schema = assemble(vec![], vec![], vec![], enums, HashMap::new());
        let pg_enum = &schema.enums[0];
        assert_eq!(pg_enum.name, "status");
        assert_eq!(
            pg_enum.variants,
            vec![
                "pending".to_string(),
                "active".to_string(),
                "archived".to_string()
            ],
            "enum variants should preserve SQL query insertion order"
        );
    }

    #[test]
    fn test_tables_alphabetical_order() {
        let columns = vec![
            make_column("zebra", "id", "NO", None, 1),
            make_column("alpha", "id", "NO", None, 1),
            make_column("middle", "id", "NO", None, 1),
        ];
        let schema = assemble(columns, vec![], vec![], vec![], HashMap::new());
        let names: Vec<&str> = schema.tables.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(
            names,
            vec!["alpha", "middle", "zebra"],
            "tables should be sorted alphabetically by name"
        );
    }

    #[test]
    fn test_foreign_key_assembled() {
        let columns = vec![
            make_column("posts", "id", "NO", None, 1),
            make_column("posts", "user_id", "NO", None, 2),
        ];
        let fks = vec![make_fk("posts", "user_id", "users", "id")];
        let schema = assemble(columns, vec![], fks, vec![], HashMap::new());
        let table = &schema.tables[0];
        assert_eq!(table.foreign_keys.len(), 1);
        let fk = &table.foreign_keys[0];
        assert_eq!(fk.column_name, "user_id");
        assert_eq!(fk.referenced_table, "users");
        assert_eq!(fk.referenced_column, "id");
    }
}

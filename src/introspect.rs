use crate::schema::{Column, DatabaseSchema, ForeignKey, PgEnum, Table};
use std::collections::BTreeMap;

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

// SQL string constants — filled in Plan 03
const SQL_COLUMNS: &str = ""; // filled in Plan 03
const SQL_PRIMARY_KEYS: &str = ""; // filled in Plan 03
const SQL_FOREIGN_KEYS: &str = ""; // filled in Plan 03
const SQL_ENUMS: &str = ""; // filled in Plan 03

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

    DatabaseSchema { tables, enums }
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
        let schema = assemble(columns, vec![], vec![], vec![]);
        let col = &schema.tables[0].columns[0];
        assert!(col.is_nullable, "is_nullable 'YES' should map to true");
    }

    #[test]
    fn test_column_nullable_no() {
        let columns = vec![make_column("users", "id", "NO", None, 1)];
        let schema = assemble(columns, vec![], vec![], vec![]);
        let col = &schema.tables[0].columns[0];
        assert!(!col.is_nullable, "is_nullable 'NO' should map to false");
    }

    #[test]
    fn test_column_has_default() {
        let with_default = make_column("users", "created_at", "NO", Some("now()"), 1);
        let no_default = make_column("users", "name", "NO", None, 2);
        let schema = assemble(vec![with_default, no_default], vec![], vec![], vec![]);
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
        let schema = assemble(columns, pks, vec![], vec![]);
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
        let schema = assemble(columns, vec![], vec![], vec![]);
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
        let schema = assemble(vec![], vec![], vec![], enums);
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
        let schema = assemble(columns, vec![], vec![], vec![]);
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
        let schema = assemble(columns, vec![], fks, vec![]);
        let table = &schema.tables[0];
        assert_eq!(table.foreign_keys.len(), 1);
        let fk = &table.foreign_keys[0];
        assert_eq!(fk.column_name, "user_id");
        assert_eq!(fk.referenced_table, "users");
        assert_eq!(fk.referenced_column, "id");
    }
}

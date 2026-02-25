//! PostgreSQL → Python type mapping.
//!
//! Pure-function type mapper that converts PostgreSQL column metadata
//! (data_type + udt_name) into Python type annotation strings with import tracking.

use std::collections::{HashMap, HashSet};

/// Result of mapping a PostgreSQL column to a Python type.
#[derive(Debug, Clone, PartialEq)]
pub struct MappedType {
    /// Python type annotation string, e.g. "int", "uuid.UUID", "list[int]"
    pub python_type: String,
    /// Python module to import, e.g. Some("uuid"), Some("datetime"), None for builtins
    pub import: Option<String>,
}

/// Convert a snake_case PostgreSQL name to PascalCase Python class name.
/// "order_status" → "OrderStatus", "role" → "Role"
pub fn to_pascal_case(_name: &str) -> String {
    todo!("to_pascal_case not yet implemented")
}

/// Map a PostgreSQL column to its Python type annotation.
pub fn map_column_type(
    _data_type: &str,
    _udt_name: &str,
    _array_element_types: &HashMap<String, String>,
    _known_enums: &HashSet<String>,
) -> MappedType {
    todo!("map_column_type not yet implemented")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_map() -> HashMap<String, String> {
        HashMap::new()
    }

    fn empty_set() -> HashSet<String> {
        HashSet::new()
    }

    // ── TYPE-01: UUID ──────────────────────────────────────────────

    #[test]
    fn type_01_uuid() {
        let result = map_column_type("uuid", "uuid", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "uuid.UUID".into(),
                import: Some("uuid".into()),
            }
        );
    }

    // ── TYPE-02: Integers ──────────────────────────────────────────

    #[test]
    fn type_02_int4() {
        let result = map_column_type("integer", "int4", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "int".into(),
                import: None
            }
        );
    }

    #[test]
    fn type_02_int8() {
        let result = map_column_type("bigint", "int8", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "int".into(),
                import: None
            }
        );
    }

    #[test]
    fn type_02_int2() {
        let result = map_column_type("smallint", "int2", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "int".into(),
                import: None
            }
        );
    }

    // ── TYPE-03: Floats ────────────────────────────────────────────

    #[test]
    fn type_03_numeric() {
        let result = map_column_type("numeric", "numeric", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "float".into(),
                import: None
            }
        );
    }

    #[test]
    fn type_03_float8() {
        let result = map_column_type("double precision", "float8", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "float".into(),
                import: None
            }
        );
    }

    #[test]
    fn type_03_float4() {
        let result = map_column_type("real", "float4", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "float".into(),
                import: None
            }
        );
    }

    // ── TYPE-04: Boolean ───────────────────────────────────────────

    #[test]
    fn type_04_bool() {
        let result = map_column_type("boolean", "bool", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "bool".into(),
                import: None
            }
        );
    }

    // ── TYPE-05: String variants ───────────────────────────────────

    #[test]
    fn type_05_text() {
        let result = map_column_type("text", "text", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    #[test]
    fn type_05_varchar() {
        let result = map_column_type("character varying", "varchar", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    #[test]
    fn type_05_bpchar() {
        let result = map_column_type("character", "bpchar", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    // ── TYPE-06: JSON ──────────────────────────────────────────────

    #[test]
    fn type_06_jsonb() {
        let result = map_column_type("jsonb", "jsonb", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "dict".into(),
                import: None
            }
        );
    }

    #[test]
    fn type_06_json() {
        let result = map_column_type("json", "json", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "dict".into(),
                import: None
            }
        );
    }

    // ── TYPE-07: Date/Time variants ────────────────────────────────

    #[test]
    fn type_07_timestamp() {
        let result = map_column_type(
            "timestamp without time zone",
            "timestamp",
            &empty_map(),
            &empty_set(),
        );
        assert_eq!(
            result,
            MappedType {
                python_type: "datetime.datetime".into(),
                import: Some("datetime".into()),
            }
        );
    }

    #[test]
    fn type_07_timestamptz() {
        let result = map_column_type(
            "timestamp with time zone",
            "timestamptz",
            &empty_map(),
            &empty_set(),
        );
        assert_eq!(
            result,
            MappedType {
                python_type: "datetime.datetime".into(),
                import: Some("datetime".into()),
            }
        );
    }

    #[test]
    fn type_07_date() {
        let result = map_column_type("date", "date", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "datetime.date".into(),
                import: Some("datetime".into()),
            }
        );
    }

    #[test]
    fn type_07_time() {
        let result = map_column_type("time without time zone", "time", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "datetime.time".into(),
                import: Some("datetime".into()),
            }
        );
    }

    // ── TYPE-08: Arrays ────────────────────────────────────────────

    #[test]
    fn type_08_array_int() {
        let mut array_types = HashMap::new();
        array_types.insert("_int4".into(), "int4".into());
        let result = map_column_type("ARRAY", "_int4", &array_types, &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "list[int]".into(),
                import: None
            }
        );
    }

    #[test]
    fn type_08_array_text() {
        let mut array_types = HashMap::new();
        array_types.insert("_text".into(), "text".into());
        let result = map_column_type("ARRAY", "_text", &array_types, &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "list[str]".into(),
                import: None
            }
        );
    }

    #[test]
    fn type_08_array_uuid() {
        let mut array_types = HashMap::new();
        array_types.insert("_uuid".into(), "uuid".into());
        let result = map_column_type("ARRAY", "_uuid", &array_types, &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "list[uuid.UUID]".into(),
                import: Some("uuid".into()),
            }
        );
    }

    // ── TYPE-09: USER-DEFINED (enums) ──────────────────────────────

    #[test]
    fn type_09_enum_order_status() {
        let mut enums = HashSet::new();
        enums.insert("order_status".into());
        let result = map_column_type("USER-DEFINED", "order_status", &empty_map(), &enums);
        assert_eq!(
            result,
            MappedType {
                python_type: "OrderStatus".into(),
                import: None
            }
        );
    }

    #[test]
    fn type_09_enum_role() {
        let mut enums = HashSet::new();
        enums.insert("role".into());
        let result = map_column_type("USER-DEFINED", "role", &empty_map(), &enums);
        assert_eq!(
            result,
            MappedType {
                python_type: "Role".into(),
                import: None
            }
        );
    }

    // ── Edge cases ─────────────────────────────────────────────────

    #[test]
    fn edge_array_of_enum() {
        let mut array_types = HashMap::new();
        array_types.insert("_status".into(), "status".into());
        let mut enums = HashSet::new();
        enums.insert("status".into());
        let result = map_column_type("ARRAY", "_status", &array_types, &enums);
        assert_eq!(
            result,
            MappedType {
                python_type: "list[Status]".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_unknown_user_defined() {
        let result = map_column_type("USER-DEFINED", "tsvector", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_unknown_scalar() {
        let result = map_column_type("xml", "xml", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_unknown_array() {
        let result = map_column_type("ARRAY", "_unknown", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "list[str]".into(),
                import: None
            }
        );
    }

    // ── to_pascal_case tests ───────────────────────────────────────

    #[test]
    fn pascal_case_order_status() {
        assert_eq!(to_pascal_case("order_status"), "OrderStatus");
    }

    #[test]
    fn pascal_case_single_word() {
        assert_eq!(to_pascal_case("role"), "Role");
    }

    #[test]
    fn pascal_case_empty() {
        assert_eq!(to_pascal_case(""), "");
    }

    #[test]
    fn pascal_case_single_chars() {
        assert_eq!(to_pascal_case("a_b_c"), "ABC");
    }

    // ── Additional edge cases for coverage ─────────────────────────

    #[test]
    fn edge_interval() {
        let result = map_column_type("interval", "interval", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "datetime.timedelta".into(),
                import: Some("datetime".into()),
            }
        );
    }

    #[test]
    fn edge_bytea() {
        let result = map_column_type("bytea", "bytea", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "bytes".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_inet() {
        let result = map_column_type("inet", "inet", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_money() {
        let result = map_column_type("money", "money", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_oid() {
        let result = map_column_type("oid", "oid", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "int".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_timetz() {
        let result = map_column_type("time with time zone", "timetz", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "datetime.time".into(),
                import: Some("datetime".into()),
            }
        );
    }

    #[test]
    fn edge_name() {
        let result = map_column_type("name", "name", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_char() {
        // "char" (not bpchar) is the single-byte internal type
        let result = map_column_type("\"char\"", "char", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_macaddr() {
        let result = map_column_type("macaddr", "macaddr", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_macaddr8() {
        let result = map_column_type("macaddr8", "macaddr8", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }

    #[test]
    fn edge_cidr() {
        let result = map_column_type("cidr", "cidr", &empty_map(), &empty_set());
        assert_eq!(
            result,
            MappedType {
                python_type: "str".into(),
                import: None
            }
        );
    }
}

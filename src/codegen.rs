//! Python code generation — enum classes and (later) Pydantic model classes.
//!
//! This module converts the in-memory `DatabaseSchema` into Python source code.
//! Phase 4 Plan 01 covers enum generation; subsequent plans add model classes.

use std::fmt::Write;

use crate::schema::PgEnum;
use crate::typemap::to_pascal_case;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::PgEnum;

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
}

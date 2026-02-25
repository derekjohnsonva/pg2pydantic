//! In-memory schema representation.
//!
//! These types are the contract between the introspection layer (`introspect.rs`)
//! and all downstream consumers (type mapper, code generator). They have no
//! sqlx dependency — pure Rust data structures.

use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct DatabaseSchema {
    pub tables: Vec<Table>,
    pub enums: Vec<PgEnum>,
    /// Mapping of array udt_name (e.g. "_int4") to element type name (e.g. "int4") — from pg_type catalog
    pub array_element_types: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Table {
    pub name: String,
    pub columns: Vec<Column>,
    pub primary_key: Vec<String>, // column names, in constraint ordinal_position order
    pub foreign_keys: Vec<ForeignKey>,
}

#[derive(Debug, Clone)]
pub struct Column {
    pub name: String,
    pub data_type: String, // raw PG type string from information_schema (e.g. "integer", "ARRAY", "USER-DEFINED")
    pub udt_name: String, // PG internal type name (e.g. "int4", "_text", "myenum") — verbatim, NOT transformed
    pub is_nullable: bool,
    pub has_default: bool, // true if column_default IS NOT NULL in information_schema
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
    pub variants: Vec<String>, // ordered by enumsortorder ASC — the canonical PG ordering
}

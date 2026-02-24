# Coding Conventions

**Analysis Date:** 2026-02-24

## Naming Patterns

**Files:**
- Rust source files: `snake_case.rs` (e.g., `main.rs`, `cli.rs`)
- Module directories: `snake_case/` (e.g., `introspect/`, `generator/`)
- Generated Python files: `snake_case.py` (e.g., `generated.py`)
- Test files: `[module]_test.rs` or `tests/[module].rs` (planned)

**Functions:**
- Rust functions: `snake_case()` (e.g., `introspect_schema()`, `generate_models()`)
- Python functions: `snake_case()` (for generated Pydantic models)

**Variables:**
- Rust variables: `snake_case` (e.g., `database_url`, `schema_name`)
- Python variables: `snake_case` (for generated model fields)

**Types:**
- Rust structs: `PascalCase` (e.g., `DatabaseSchema`, `Table`, `Column`)
- Python Pydantic models: `PascalCase` (e.g., `UserBase`, `UserCreate`, `UserUpdate`)
- Rust enums: `PascalCase` (e.g., `PgEnum`)

## Code Style

**Formatting:**
- Rust: Use `rustfmt` for consistent formatting
- Python: Generated code uses 4 spaces indentation, consistent with Flask conventions

**Linting:**
- Rust: Use `clippy` for linting and best practices
- Python: Generated code follows Pydantic/Flask conventions

## Import Organization

**Rust Imports:**
1. Standard library imports (`std::`)
2. External crate imports
3. Local module imports (`crate::`)
4. Submodule imports (`crate::module::`)

**Python Imports:**
- Standard library imports first
- Third-party imports (pydantic, typing)
- Local imports (generated models)

**Path Aliases:**
- Not used in current codebase
- Planned: `crate::introspect::*` for schema modules

## Error Handling

**Patterns:**
- Rust: Use `anyhow::Result<T>` for error propagation
- Rust: Use `?` operator for error propagation
- Rust: Custom error types for specific failure cases
- Python: Generated Pydantic models use built-in validation

**Logging:**
- Not yet implemented
- Planned: Use `tracing` or `log` crate for structured logging

## Comments

**When to Comment:**
- Complex business logic
- Non-obvious algorithm choices
- Important architectural decisions
- Public API documentation

**Documentation:**
- Rust: Use `///` for module-level and struct-level documentation
- Python: Generated models include docstrings for fields

## Function Design

**Size:**
- Keep functions focused and small (< 50 lines)
- Extract complex logic into separate functions
- CLI parsing in dedicated function

**Parameters:**
- Use descriptive parameter names
- Prefer explicit parameters over tuples
- Use references for large data structures

**Return Values:**
- Use `Result<T, E>` for operations that can fail
- Use `Option<T>` for optional values
- Prefer explicit return types

## Module Design

**Exports:**
- Use `pub` for public API
- Keep implementation details private
- Re-export commonly used types

**Barrel Files:**
- Use `mod.rs` for module exports
- Planned: `introspect/mod.rs`, `generator/mod.rs`

## Testing Patterns

**Test Organization:**
- Unit tests co-located with source files (planned)
- Integration tests in `tests/` directory (planned)
- Snapshot tests for generated output (planned)

**Test Naming:**
- Test functions: `snake_case()` with descriptive names
- Test modules: `[module]_test.rs`

**Test Structure:**
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_function_name() {
        // Arrange
        let input = ...;
        
        // Act
        let result = function_name(input);
        
        // Assert
        assert_eq!(result, expected);
    }
}
```

## Configuration Patterns

**Environment Variables:**
- Use `DATABASE_URL` for database connection
- Use `schema` parameter for schema name (default: "public")
- Use `output` parameter for generated file path

**Command-Line Arguments:**
- Use `clap` for argument parsing
- Use `#[derive(Parser)]` for CLI struct definition
- Use `#[arg(long)]` for long-form flags

## Code Generation Patterns

**Deterministic Output:**
- Sort tables alphabetically
- Sort columns by `ordinal_position`
- Sort imports alphabetically
- Use consistent 4-space indentation
- Stable casing rules

**File Generation:**
- Generate full output string first
- Compare to existing file (if exists)
- Only overwrite if content differs
- Write atomically (temp file → rename)

## Security Patterns

**Credential Handling:**
- Never log full `DATABASE_URL`
- Support environment variable injection
- Avoid storing credentials in code
- Support read-only database role

**Generated File Protection:**
- Include `## AUTO-GENERATED FILE. DO NOT EDIT.` header
- Regenerate models after DB migrations
- Run tool locally before committing schema changes

## Database Patterns

**SQL Queries:**
- Use parameterized queries with `$1`, `$2` placeholders
- Query PostgreSQL system catalogs for schema introspection
- Use consistent naming for query variables

**Type Mapping:**
- Map PostgreSQL types to Python types deterministically
- Handle enums, arrays, UUIDs, JSONB, timestamps
- Support composite primary keys (future phase)

---

*Convention analysis: 2026-02-24*
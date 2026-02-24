# Testing Patterns

**Analysis Date:** 2026-02-24

## Test Framework

**Runner:** Not yet configured
- No testing framework currently set up
- Planning to use Rust's built-in test framework with `#[cfg(test)]`

**Assertion Library:** Standard Rust assertions
- `assert_eq!`, `assert!`, `assert_ne!` macros
- Planning to add `insta` for snapshot testing

**Run Commands:**
```bash
cargo test              # Run all tests
cargo test -- --nocapture  # Run tests with stdout
cargo test --lib         # Run library tests only
cargo test --bin pg2pydantic  # Run binary tests only
```

## Test File Organization

**Location:** Co-located with source files (planned)
- Test files will be placed in the same directory as source files
- Files will use `#[cfg(test)]` modules within source files

**Naming:** Not yet established
- Planning to use standard Rust convention: tests in `#[cfg(test)]` modules

**Structure:**
```
src/
├── main.rs          # Main application code
│   └── #[cfg(test)]  # Tests co-located in same file
├── cli.rs           # CLI implementation
│   └── #[cfg(test)]  # Tests co-located
├── schema.rs        # Schema representation
│   └── #[cfg(test)]  # Tests co-located
├── introspect/
│   ├── mod.rs       # Introspection module
│   │   └── #[cfg(test)]
│   ├── tables.rs    # Table introspection
│   │   └── #[cfg(test)]
│   ├── enums.rs     # Enum introspection
│   │   └── #[cfg(test)]
│   └── constraints.rs # Constraint introspection
│       └── #[cfg(test)]
└── generator/
    ├── mod.rs        # Code generation module
    │   └── #[cfg(test)]
    └── python.rs     # Python code generation
        └── #[cfg(test)]
```

## Test Structure

**Suite Organization:**
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_function_name() {
        // Test implementation
        assert_eq!(expected, actual);
    }

    #[test]
    fn another_test() {
        // Test implementation
    }
}
```

**Patterns:**
- `#[cfg(test)]` modules for co-located tests
- `#[test]` attribute for test functions
- `use super::*;` to import parent module contents
- Standard Rust assertion macros

## Mocking

**Framework:** Standard Rust mocking approaches
- Planning to use `mockall` crate for complex mocking
- For database tests: use test containers or in-memory SQLite
- For external dependencies: dependency injection patterns

**Patterns:**
```rust
use mockall::mock;

mock! {
    pub Database {
        fn query(&self, sql: &str) -> Result<Vec<String>>;
    }
}

#[test]
fn test_with_mock() {
    let mut mock_db = MockDatabase::new();
    mock_db.expect_query()
        .withf(|sql| sql.contains("SELECT"))
        .returning(|_| Ok(vec!["mock result".to_string()]));
    
    // Test implementation using mock_db
}
```

**What to Mock:**
- Database connections (`sqlx::PgPool`)
- External HTTP clients
- File system operations
- Time-dependent functions

**What NOT to Mock:**
- Pure business logic
- Data transformation functions
- Internal helper functions

## Fixtures and Factories

**Test Data:**
```rust
use std::collections::HashMap;

fn create_test_schema() -> DatabaseSchema {
    DatabaseSchema {
        tables: vec![
            Table {
                name: "users".to_string(),
                columns: vec![
                    Column {
                        name: "id".to_string(),
                        data_type: "uuid".to_string(),
                        is_nullable: false,
                        is_primary: true,
                        has_default: true,
                    },
                    // More columns...
                ],
                foreign_keys: vec![],
            },
        ],
        enums: vec![
            PgEnum {
                name: "status_enum".to_string(),
                variants: vec!["ACTIVE".to_string(), "INACTIVE".to_string()],
            },
        ],
    }
}
```

**Location:** Test helper functions within test modules
- Planning to create `tests/` directory for integration tests
- Helper functions in `src/lib.rs` for shared test utilities

## Coverage

**Requirements:** Not enforced yet
- Planning to set up coverage reporting with `grcov`
- Target: 80% line coverage for business logic
- 100% coverage for public APIs

**View Coverage:**
```bash
# Install grcov
cargo install grcov

# Run tests with coverage
cargo test --lib --all-features

# Generate coverage report
grcov . -s . --binary-path ./target/debug/ -t html --branch --ignore-not-existing --output-path ./coverage/
```

## Test Types

**Unit Tests:**
- Scope: Individual functions and modules
- Approach: Fast, isolated tests with mocks
- Location: Co-located in source files using `#[cfg(test)]`

**Integration Tests:**
- Scope: Database operations and file generation
- Approach: Use test database with `sqlx::postgres::PgPool`
- Location: `tests/` directory (planned)

**Snapshot Tests:**
- Framework: `insta` crate (planned)
- Scope: Generated Python model output
- Approach: Compare generated output against stored snapshots
- Configuration: Add to `Cargo.toml` as dev-dependency

**E2E Tests:**
- Framework: Not currently planned
- Scope: Full CLI workflow
- Approach: Would use test database and verify file generation

## Common Patterns

**Async Testing:**
```rust
use tokio::test;

#[tokio::test]
async fn test_async_function() {
    let result = async_function().await;
    assert!(result.is_ok());
}
```

**Error Testing:**
```rust
use assert_matches::assert_matches;

#[test]
fn test_error_handling() {
    let result = function_that_might_fail();
    assert_matches!(result, Err(anyhow::Error));
}
```

**Database Testing:**
```rust
use sqlx::postgres::PgPool;
use sqlx::Error;

#[tokio::test]
async fn test_database_query() -> Result<(), Error> {
    let pool = PgPool::connect("postgres://user:pass@localhost/testdb").await?;
    let count: i64 = sqlx::query("SELECT COUNT(*) FROM users")
        .fetch_one(&pool)
        .await?
        .try_get(0)?;
    
    assert_eq!(count, 0); // Or expected value
    Ok(())
}
```

**Type Mapping Tests:**
```rust
use crate::schema::type_mapping;

#[test]
fn test_uuid_mapping() {
    let rust_type = type_mapping("uuid");
    assert_eq!(rust_type, "uuid::Uuid");
}

#[test]
fn test_enum_mapping() {
    let rust_type = type_mapping("status_enum");
    assert_eq!(rust_type, "StatusEnum");
}
```

**Snapshot Testing Pattern:**
```rust
use insta::assert_yaml_snapshot;

#[test]
fn test_schema_serialization() {
    let schema = create_test_schema();
    assert_yaml_snapshot!(schema);
}

#[test]
fn test_python_code_generation() {
    let schema = create_test_schema();
    let generated_code = generate_python_models(&schema);
    assert_snapshot!(generated_code);
}
```

---

*Testing analysis: 2026-02-24*
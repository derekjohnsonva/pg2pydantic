# Architecture

**Analysis Date:** 2026-02-24

## Pattern Overview

**Overall:** Clean Architecture with Separation of Concerns

**Key Characteristics:**
- CLI tool with clear separation between database introspection, internal schema modeling, and code generation
- Dependency injection through command-line arguments
- Deterministic output for CI/CD stability
- Extensible design supporting future features (OpenAPI, Rust types, etc.)

## Layers

**CLI Layer:**
- Purpose: Command-line interface and application orchestration
- Location: `src/main.rs`, `src/cli.rs`
- Contains: Argument parsing, application entry point, error handling
- Depends on: Schema layer, Generator layer
- Used by: End users via command line

**Schema Layer:**
- Purpose: Database introspection and internal schema representation
- Location: `src/schema.rs`, `src/introspect/`
- Contains: Database queries, schema structs, type mapping logic
- Depends on: Database (PostgreSQL), sqlx crate
- Used by: Generator layer

**Generator Layer:**
- Purpose: Code generation from internal schema representation
- Location: `src/generator/`
- Contains: Python code generation, model variants, formatting
- Depends on: Schema layer
- Used by: CLI layer for output generation

## Data Flow

**Main Execution Flow:**

1. CLI arguments parsed (database URL, schema, output path)
2. Database connection established via sqlx
3. Schema introspection queries executed against PostgreSQL system catalogs
4. Internal schema representation built (DatabaseSchema, Table, Column, etc.)
5. Python code generation from schema representation
6. Atomic file generation with diff checking

**State Management:**
- Database connection state managed by sqlx runtime
- Schema representation stored in memory during execution
- No persistent state between runs

## Key Abstractions

**DatabaseSchema:**
- Purpose: Root container for entire database schema
- Examples: `src/schema.rs:10-14`
- Pattern: Composite pattern with tables and enums

**Table:**
- Purpose: Represents a database table with all its metadata
- Examples: `src/schema.rs:16-21`
- Pattern: Aggregate root containing columns and relationships

**Column:**
- Purpose: Represents a database column with type and constraints
- Examples: `src/schema.rs:23-29`
- Pattern: Value object with type mapping logic

**ForeignKey:**
- Purpose: Represents foreign key relationships between tables
- Examples: `src/schema.rs:31-36`
- Pattern: Relationship object for model generation

**PgEnum:**
- Purpose: Represents PostgreSQL enum types
- Examples: `src/schema.rs:38-42`
- Pattern: Enum value object with variant collection

## Entry Points

**main.rs:**
- Location: `src/main.rs`
- Triggers: Command-line execution
- Responsibilities: Application bootstrap, error handling, CLI initialization

**cli.rs:**
- Location: `src/cli.rs`
- Triggers: CLI argument parsing
- Responsibilities: Command definition, parameter validation, orchestration

## Error Handling

**Strategy:** Result-based error propagation with anyhow for context

**Patterns:**
- Use `anyhow::Result<T>` for function returns
- Propagate errors with `?` operator
- Add context with `with_context()`
- CLI layer handles error display to users

## Cross-Cutting Concerns

**Logging:** Console output for CLI operations, no structured logging

**Validation:** Input validation at CLI layer (database URL format, file paths)

**Authentication:** Database connection authentication via PostgreSQL credentials

**Configuration:** Command-line arguments and environment variables (DATABASE_URL)
# Technology Stack

**Analysis Date:** 2026-02-24

## Languages

**Primary:**
- Rust 2024 - Main application language for CLI tool
- Python - Target language for generated Pydantic models

**Secondary:**
- SQL - Database queries for PostgreSQL system catalogs

## Runtime

**Environment:**
- Rust 2024 edition
- No runtime dependencies (compiled binary)

**Package Manager:**
- Cargo - Rust package manager
- Lockfile: Not present (project just initialized)

## Frameworks

**Core:**
- No web framework (CLI tool)

**Testing:**
- Not yet configured

**Build/Dev:**
- Cargo - Build system and package management

## Key Dependencies

**Critical:**
- sqlx - PostgreSQL database access with async support
- tokio - Async runtime for database operations
- anyhow - Error handling
- clap - Command-line argument parsing
- serde - Serialization for schema representation

**Infrastructure:**
- itertools - Iterator utilities

## Configuration

**Environment:**
- DATABASE_URL environment variable for database connection
- Schema name (default: public)
- Output file path for generated models

**Build:**
- Cargo.toml - Project configuration
- .gitignore - Git ignore patterns
- .gitattributes - Git attributes

## Platform Requirements

**Development:**
- Rust 2024 edition compiler
- PostgreSQL client libraries
- Database access to Supabase/PostgreSQL instance

**Production:**
- Rust compiled binary
- PostgreSQL database with system catalog access
- No external runtime dependencies

---

*Stack analysis: 2026-02-24*
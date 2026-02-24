# Codebase Structure

**Analysis Date:** 2026-02-24

## Directory Layout

```
[project-root]/
├── Cargo.toml              # Rust project configuration
├── src/
│   └── main.rs             # Application entry point
├── app/
│   └── models/
│       └── generated.py   # Generated Pydantic models
├── .gitignore              # Git ignore patterns
├── .gitattributes          # Git attributes
├── planning_doc.md         # Production planning document
└── .planning/
    └── codebase/
        └── STRUCTURE.md    # This document
```

## Directory Purposes

**[project-root]:**
- Purpose: Contains the entire pg2pydantic project
- Contains: Rust source code, Python output, configuration files
- Key files: `Cargo.toml`, `src/main.rs`, `app/models/generated.py`

**src/:**
- Purpose: Rust source code for the CLI tool
- Contains: Application logic, schema introspection, code generation
- Key files: `main.rs`, `cli.rs`, `schema.rs`, `introspect/`, `generator/`

**app/models/:**
- Purpose: Generated Python Pydantic models for Flask application
- Contains: Auto-generated model files
- Key files: `generated.py`

**.planning/codebase/:**
- Purpose: Analysis documents for codebase structure and architecture
- Contains: GSD-generated documentation files
- Key files: `STRUCTURE.md`, `ARCHITECTURE.md`, `STACK.md`, etc.

## Key File Locations

**Entry Points:**
- `src/main.rs`: Main application entry point that runs the CLI tool

**Configuration:**
- `Cargo.toml`: Rust project configuration with dependencies and metadata
- `.gitignore`: Git ignore patterns (excludes target/ directory)

**Core Logic:**
- `src/main.rs`: CLI entry point and application bootstrap
- `src/cli.rs`: Command-line interface definitions (planned)
- `src/schema.rs`: Internal schema representation layer (planned)
- `src/introspect/`: PostgreSQL schema introspection modules (planned)
- `src/generator/`: Python code generation modules (planned)

**Testing:**
- Tests will be co-located with source files (planned)
- Snapshot tests in `tests/` directory (planned)

**Generated Output:**
- `app/models/generated.py`: Auto-generated Pydantic models for Flask app

## Naming Conventions

**Files:**
- Rust source files: `snake_case.rs` (e.g., `main.rs`, `cli.rs`)
- Module directories: `snake_case/` (e.g., `introspect/`, `generator/`)
- Generated Python files: `snake_case.py` (e.g., `generated.py`)

**Directories:**
- Source code: `src/` for Rust source files
- Generated output: `app/models/` for Python models
- Configuration: Root-level for project config files

## Where to Add New Code

**New Feature:**
- Primary code: `src/` directory for Rust implementation
- Tests: `tests/` directory or co-located with source (planned)
- Generated output: `app/models/generated.py` for Python models

**New Component/Module:**
- Implementation: Create new `.rs` file in appropriate subdirectory
  - Schema-related: `src/introspect/`
  - Generation-related: `src/generator/`
  - Shared utilities: `src/lib.rs` or new module

**Utilities:**
- Shared helpers: Create in `src/lib.rs` or new module files
- Configuration: Add to `Cargo.toml` for dependencies

## Special Directories

**src/introspect/:**
- Purpose: PostgreSQL schema introspection logic
- Generated: No
- Committed: Yes

**src/generator/:**
- Purpose: Python code generation engine
- Generated: No
- Committed: Yes

**app/models/:**
- Purpose: Generated Python Pydantic models
- Generated: Yes (by pg2pydantic tool)
- Committed: No (should be .gitignored)

**target/:**
- Purpose: Rust build artifacts
- Generated: Yes (by cargo)
- Committed: No (in .gitignore)

**tests/:**
- Purpose: Test files (planned)
- Generated: No
- Committed: Yes (when added)

---

*Structure analysis: 2026-02-24*
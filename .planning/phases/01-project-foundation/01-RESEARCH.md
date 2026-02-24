# Phase 1: Project Foundation - Research

**Researched:** 2026-02-24
**Domain:** Rust CLI project scaffolding — Cargo dependencies, binary/library crate structure, clap 4 derive+env, sqlx 0.8 PgPool, anyhow error handling, credential security
**Confidence:** HIGH

---

## Summary

Phase 1 establishes the runnable skeleton that every subsequent phase builds on. Starting from an empty `Cargo.toml` and a two-line `src/main.rs` stub, the work is: add all dependencies, create `src/lib.rs` as the testable module root, wire up clap 4 CLI parsing (with `env` feature for `DATABASE_URL` environment variable support), establish a minimal `PgPoolOptions::new().max_connections(1)` database connection, add a reachable error path for missing credentials, and commit `Cargo.lock`.

The three locked decisions that shape everything here are: **sqlx 0.8** (not 0.7 from planning_doc.md), **env var preferred over CLI flag** for `DATABASE_URL`, and **`src/lib.rs` as module root**. All are project decisions, not open questions.

A key API discovery: the `env` attribute in clap 4 requires the `env` **feature flag** to be explicitly enabled — it is NOT in clap's default feature set. Missing this will compile successfully but silently ignore `DATABASE_URL` from the environment.

**Primary recommendation:** Wire `src/main.rs → src/lib.rs → src/cli.rs` with clap `Parser` derive, `#[arg(long, env = "DATABASE_URL")]` on `database_url`, and `PgPoolOptions::new().max_connections(1).connect(&url).await` for connection validation. Commit `Cargo.lock` immediately after first successful build.

---

<phase_requirements>

## Phase Requirements

| ID | Description | Research Support |
|----|-------------|-----------------|
| CONN-01 | Tool connects to PostgreSQL via `DATABASE_URL` environment variable | `#[arg(long, env = "DATABASE_URL")]` with clap 4 `env` feature; `PgPoolOptions::new().max_connections(1).connect()` with sqlx 0.8 |
| CONN-02 | Tool accepts `--database-url` CLI flag as alternative credential source | Same clap `#[arg(long)]` field; `env` + `long` coexist on same field: env var wins if set, flag wins otherwise |
| CONN-03 | Tool accepts `--schema` flag to specify target schema (default: `public`) | `#[arg(long, default_value = "public")]` — clap `default_value` attribute, no env needed here |
| CONN-04 | Tool accepts `--output` flag for generated file path | `#[arg(long)]` on `output: PathBuf` — clap infers `PathBuf` parser automatically |
| SEC-01 | `DATABASE_URL` value is never interpolated into log output, error messages, or panic strings | `anyhow::Context::with_context()` closures must not capture `url`; format error messages generically; `clap` never echoes env var values in `--help` when `env` attribute is used |

</phase_requirements>

---

## Standard Stack

### Core

| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| sqlx | 0.8.6 | Async PostgreSQL client, PgPool, runtime queries | Latest stable (0.9 is alpha); 0.8 required for current API and security patches; runtime query mode avoids compile-time DATABASE_URL requirement |
| tokio | 1.49.0 | Async runtime; `#[tokio::main]` entry point | sqlx mandates tokio runtime; `features = ["full"]` is standard for CLIs |
| clap | 4.5.60 | CLI argument parsing with derive macros | Industry standard; derive API minimizes boilerplate; `env` feature enables env var fallback |
| anyhow | 1.0.102 | Ergonomic error propagation with `?` | Standard for CLI error paths; `with_context()` adds human-readable messages without exposing internals |

### Supporting

| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| serde | 1.x | Derive macros for internal schema structs | Needed for `#[derive(Serialize, Deserialize)]` on `DatabaseSchema` structs when writing snapshot test fixtures |
| tempfile | 3.26.0 | Cross-platform temp file + atomic rename | Required by FILE-01 (Phase 5); add now if including `tempfile` as a dep keeps compile graph honest; defer if not needed in Phase 1 |

### Alternatives Considered

| Instead of | Could Use | Tradeoff |
|------------|-----------|----------|
| sqlx 0.8 | sqlx 0.7 | 0.7 is behind on security patches; runtime query API differences are minor; 0.8 is the correct choice |
| `PgPoolOptions::max_connections(1)` | Default pool (10 connections) | Default pool wastes 9 connections for a short-lived CLI; 1 is correct |
| anyhow | thiserror | thiserror is for library crates producing typed errors; anyhow is for binary crates — this is a binary |
| clap derive | clap builder | Builder is more flexible but much more verbose; derive is the standard for straightforward CLIs |

### Installation (Cargo.toml)

```toml
[package]
name = "pg2pydantic"
version = "0.1.0"
edition = "2024"

[dependencies]
tokio = { version = "1", features = ["full"] }
sqlx = { version = "0.8", features = ["runtime-tokio", "postgres", "tls-native-tls"] }
anyhow = "1"
clap = { version = "4", features = ["derive", "env"] }
serde = { version = "1", features = ["derive"] }

[dev-dependencies]
insta = "1"
```

> **Note:** `tls-native-tls` is required for Supabase connections which enforce TLS. Omitting TLS features causes a runtime error: "the connection requires TLS but none was enabled." `runtime-tokio-native-tls` was the legacy combined flag; in 0.8 the preferred form is separate `runtime-tokio` + `tls-native-tls`.

> **Note:** `itertools` is intentionally omitted. No concrete usage has been identified for Phase 1. Add only when a specific iterator combinator need arises.

---

## Architecture Patterns

### Recommended Project Structure (Phase 1 target)

```
src/
├── main.rs          # Thin entry point: calls lib::run(), propagates errors to stderr
├── lib.rs           # Module root: re-exports pub mod cli; (later: schema, introspect, generator)
└── cli.rs           # Clap Parser struct: database_url, schema, output fields
```

`Cargo.lock` in project root (committed for binary crate reproducibility).

### Pattern 1: Thin main.rs → lib.rs Entry Point

**What:** `main.rs` does only three things: parse args, call `lib::run(args)`, and map errors to exit code 1 with stderr output. All logic lives in `lib.rs` and its submodules.

**When to use:** Always for Rust CLI projects where `cargo test --lib` must reach the code.

```rust
// src/main.rs
// Source: Rust CLI book pattern — verified as standard approach
use anyhow::Result;

#[tokio::main]
async fn main() {
    if let Err(e) = pg2pydantic::run().await {
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}
```

```rust
// src/lib.rs
pub mod cli;

use anyhow::Result;
use cli::Cli;
use clap::Parser;

pub async fn run() -> Result<()> {
    let args = Cli::parse();
    // Phase 1: connect and confirm reachability
    let _pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(1)
        .connect(&args.database_url)
        .await
        .with_context(|| "Failed to connect to database (check DATABASE_URL)")?;
    // Subsequent phases: introspect, generate, write
    Ok(())
}
```

### Pattern 2: Clap Derive with env Feature

**What:** The `#[arg(env = "DATABASE_URL")]` attribute on a field tells clap to check the named env var before requiring the CLI flag. The `env` clap feature MUST be in `Cargo.toml` or the attribute silently does nothing.

**When to use:** For any credential that must not appear in process listings (`ps aux`).

```rust
// src/cli.rs
// Source: docs.rs/clap/4.5.60/clap/_derive — verified
use clap::Parser;

/// Introspect a PostgreSQL database and emit Pydantic v2 models.
#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Cli {
    /// PostgreSQL connection URL.
    /// Prefer setting DATABASE_URL env var to avoid process listing exposure.
    #[arg(long, env = "DATABASE_URL")]
    pub database_url: String,

    /// Target schema name.
    #[arg(long, default_value = "public")]
    pub schema: String,

    /// Output path for generated Python models.
    #[arg(long)]
    pub output: std::path::PathBuf,
}
```

> **Security note:** When `env = "DATABASE_URL"` is used, clap reads from the environment at parse time. The value is stored in the struct field. It does NOT appear in `--help` output or process args. However: if you later pass `args.database_url` into a `format!()` call inside `with_context()`, the credential leaks into error messages. The connection error wrapper must use a static string, not the URL value.

### Pattern 3: PgPoolOptions with max_connections(1)

**What:** `PgPoolOptions::new().max_connections(1)` configures sqlx to open exactly one connection — appropriate for a short-lived CLI that runs one set of queries and exits.

**When to use:** Any CLI that uses sqlx. Default pool size (10) is designed for long-lived servers.

```rust
// Source: docs.rs/sqlx/0.8.6/sqlx/pool/struct.PoolOptions — verified
use sqlx::postgres::PgPoolOptions;

let pool = PgPoolOptions::new()
    .max_connections(1)
    .connect(&database_url)
    .await
    .with_context(|| "Failed to connect to database (check DATABASE_URL)")?;
```

> **Note:** `PgPoolOptions` is the type alias accessible via `sqlx::postgres::PgPoolOptions`. With sqlx 0.8, `use sqlx::postgres::PgPoolOptions` imports the postgres-specific alias directly.

### Anti-Patterns to Avoid

- **`database_url` in error messages:** `with_context(|| format!("Failed to connect to {url}"))` exposes credentials in stderr. Use a static message: `with_context(|| "Failed to connect to database (check DATABASE_URL)")`.
- **`--database-url` only, no env var:** A flag-only approach means credentials appear in `ps aux` on shared machines. Always pair with `env = "DATABASE_URL"`.
- **No `lib.rs`:** If all code lives in `main.rs`, `cargo test --lib` has no surface area. All logic must be in `lib.rs` or its submodules.
- **Committed `Cargo.lock` omission:** Binary crates must commit `Cargo.lock` for reproducible builds in CI. Libraries should not commit it.
- **Default pool size:** `sqlx::PgPool::connect()` uses a default pool that opens up to 10 connections. For a CLI, this is wasteful. Use `PgPoolOptions::new().max_connections(1)`.
- **sqlx 0.7:** The planning_doc.md specifies `0.7` but this is outdated. Use `0.8.6` (latest stable). The `runtime-tokio-native-tls` combined feature flag from 0.7 is superseded in 0.8 by separate `runtime-tokio` + `tls-native-tls` flags.

---

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| CLI arg parsing with env var fallback | Custom `std::env::var` fallback logic | `clap` with `env` feature | Handles precedence, help text, missing value errors, type coercion |
| Database connection pool | Manual connection management | `sqlx::PgPoolOptions` | Handles TLS negotiation, reconnection, concurrent access |
| Error message chains | Manual `match`/`map_err` everywhere | `anyhow::Context::with_context()` | Adds context without losing the original error; `{e:#}` formats full chain |
| Cross-platform temp file + atomic rename | Manual `rename()`/`fs::write` | `tempfile` crate | `fs::rename` over existing files is non-atomic on Windows; `tempfile` handles this |

**Key insight:** The combination of clap+env+anyhow is the standard Rust CLI skeleton. Every item in this table has subtle platform-specific or correctness edge cases that the ecosystem libraries handle correctly.

---

## Common Pitfalls

### Pitfall 1: Missing `env` Feature in clap

**What goes wrong:** Code compiles, `#[arg(env = "DATABASE_URL")]` is present, but the tool always requires `--database-url` and never reads the environment variable.
**Why it happens:** The `env` attribute in clap 4 is gated behind a non-default feature flag. The derive macro accepts the attribute syntactically even without the feature, but the runtime behavior is absent.
**How to avoid:** `Cargo.toml` must include `features = ["derive", "env"]` for clap.
**Warning signs:** `cargo test` passes but `DATABASE_URL=foo ./pg2pydantic --output out.py` fails with "required argument not provided."

### Pitfall 2: DATABASE_URL in Error Messages

**What goes wrong:** `anyhow::Context::with_context(|| format!("Could not connect to {}", args.database_url))` causes the connection URL (including embedded password) to appear in stderr output, log files, or crash reports.
**Why it happens:** Developers reflexively include context values in error messages for debugging; database URLs look like innocuous strings.
**How to avoid:** Write static context strings. The user knows what URL they provided; they don't need it echoed back.
**Warning signs:** Error output contains `postgres://user:password@host/db`.

### Pitfall 3: No `lib.rs` — Untestable Code

**What goes wrong:** All code in `main.rs` → `cargo test --lib` runs zero tests. Unit tests added with `#[cfg(test)]` in `main.rs` technically compile but are outside the library test surface.
**Why it happens:** Greenfield Rust projects from `cargo new` default to binary-only without a lib.rs.
**How to avoid:** Create `src/lib.rs` immediately. `main.rs` calls `lib::run()`. All modules are declared in `lib.rs`.
**Warning signs:** `cargo test --lib` reports "0 tests."

### Pitfall 4: Cargo.lock Not Committed

**What goes wrong:** CI resolves different dependency versions than local development. A minor version bump in an indirect dependency changes behavior between environments.
**Why it happens:** `.gitignore` templates for Rust sometimes include `Cargo.lock` under the misconception that it's always optional.
**How to avoid:** Commit `Cargo.lock` for binary crates. The Cargo documentation explicitly states binary crates should commit the lock file.
**Warning signs:** `cargo build` succeeds locally but fails in CI with a different error.

### Pitfall 5: sqlx TLS Not Enabled for Supabase

**What goes wrong:** Connection attempt returns `Error: the connection string requires TLS but none was enabled` or similar.
**Why it happens:** Supabase PostgreSQL endpoints require TLS. sqlx 0.8 defaults to `tls-none` if no TLS feature is specified.
**How to avoid:** Always include `tls-native-tls` (or `tls-rustls`) in sqlx features when connecting to cloud PostgreSQL.
**Warning signs:** Builds succeed but connection fails at runtime with a TLS-related error.

### Pitfall 6: sqlx 0.8 Feature Flag Changes from 0.7

**What goes wrong:** Copy-pasting `runtime-tokio-native-tls` from planning_doc.md (a 0.7-era combined flag) works in 0.8 but is the legacy form. The preferred 0.8 pattern separates them: `runtime-tokio` + `tls-native-tls`.
**Why it happens:** 0.8 restructured feature flags to allow mixing runtimes and TLS backends independently.
**How to avoid:** Use the 0.8 feature list from docs.rs/crate/sqlx/0.8.6/features.
**Warning signs:** Compiler warning about deprecated/unknown feature flags.

---

## Code Examples

Verified patterns from official sources:

### Complete Cargo.toml (Phase 1)

```toml
# Source: Verified against docs.rs crate pages for each dependency
[package]
name = "pg2pydantic"
version = "0.1.0"
edition = "2024"

[dependencies]
tokio = { version = "1", features = ["full"] }
sqlx = { version = "0.8", features = ["runtime-tokio", "postgres", "tls-native-tls"] }
anyhow = "1"
clap = { version = "4", features = ["derive", "env"] }
serde = { version = "1", features = ["derive"] }

[dev-dependencies]
insta = "1"
```

### src/main.rs (thin entry point)

```rust
// Source: Standard Rust CLI pattern; tokio::main from docs.rs/tokio
use anyhow::Result;

#[tokio::main]
async fn main() {
    if let Err(e) = pg2pydantic::run().await {
        eprintln!("Error: {e:#}");
        std::process::exit(1);
    }
}
```

### src/lib.rs (module root + run function)

```rust
// Source: Standard lib.rs pattern for testable Rust CLIs
pub mod cli;

use anyhow::{Context, Result};
use clap::Parser;
use cli::Cli;
use sqlx::postgres::PgPoolOptions;

pub async fn run() -> Result<()> {
    let args = Cli::parse();
    connect(&args.database_url).await?;
    // Phase 2+: introspect, generate, write
    Ok(())
}

async fn connect(database_url: &str) -> Result<sqlx::PgPool> {
    PgPoolOptions::new()
        .max_connections(1)
        .connect(database_url)
        .await
        // SECURITY: Never interpolate database_url into error context
        .with_context(|| "Failed to connect to database (check DATABASE_URL)")
}
```

### src/cli.rs (clap Parser struct)

```rust
// Source: docs.rs/clap/4.5.60/clap/_derive — env attribute verified
use clap::Parser;
use std::path::PathBuf;

/// Introspect a PostgreSQL/Supabase schema and generate Pydantic v2 models.
#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Cli {
    /// PostgreSQL connection URL.
    /// Prefer DATABASE_URL env var over this flag to avoid process listing exposure.
    #[arg(long, env = "DATABASE_URL")]
    pub database_url: String,

    /// PostgreSQL schema to introspect.
    #[arg(long, default_value = "public")]
    pub schema: String,

    /// Output path for the generated Python file.
    #[arg(long)]
    pub output: PathBuf,
}
```

### Verifying the build produces Cargo.lock

```bash
# Run once after adding dependencies to generate and commit Cargo.lock
cargo build
git add Cargo.lock
git commit -m "chore: add Cargo.lock for reproducible builds"
```

---

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| `sqlx = { version = "0.7", features = ["runtime-tokio-native-tls", "postgres"] }` | `sqlx = { version = "0.8", features = ["runtime-tokio", "postgres", "tls-native-tls"] }` | sqlx 0.8 (2024) | Feature flags split; runtime and TLS now independently configurable |
| `clap = { version = "4", features = ["derive"] }` (env attr silent) | `clap = { version = "4", features = ["derive", "env"] }` | clap 4.0 | `env` was always a separate feature; easy to miss |

**Deprecated/outdated:**
- `runtime-tokio-native-tls` combined flag: still works in 0.8 as a legacy alias, but the new preferred form is separate `runtime-tokio` + `tls-native-tls` per docs.rs/crate/sqlx/0.8.6/features.
- `sqlx 0.7`: One major version behind; no longer receiving security patches.

---

## Open Questions

1. **Which Rust edition lint set applies for 2024?**
   - What we know: `edition = "2024"` is set in Cargo.toml. Rust 1.89 supports 2024 edition.
   - What's unclear: Whether any 2024-edition-specific lints (e.g., `unsafe_op_in_unsafe_fn` now errors) will trigger on sqlx internals.
   - Recommendation: Run `cargo clippy` after first build; treat any edition-related warnings as blockers before proceeding.

2. **Does `cargo build` succeed without a live DATABASE_URL at build time?**
   - What we know: We are using runtime queries (no `query!` macro), so no `DATABASE_URL` is needed at compile time.
   - What's unclear: Whether any sqlx proc macros in the dependency chain need it.
   - Recommendation: Confirm by running `cargo build` without `DATABASE_URL` set. Should succeed cleanly since no compile-time query checking is used.

---

## Sources

### Primary (HIGH confidence)

- `docs.rs/sqlx/0.8.6/sqlx/` — Top-level sqlx 0.8.6 API, confirmed `PgPool`, `PgPoolOptions`, runtime/TLS feature flags
- `docs.rs/crate/sqlx/0.8.6/features` — Complete sqlx 0.8.6 feature flag list; confirmed `runtime-tokio` and `tls-native-tls` are separate flags; `runtime-tokio-native-tls` is legacy combined alias
- `docs.rs/sqlx/0.8.6/sqlx/pool/struct.PoolOptions.html` — `PoolOptions::max_connections(u32)` method signature and documentation
- `docs.rs/clap/4.5.60/clap/_derive/` — Complete derive reference; confirmed `env` attribute exists and requires `env` feature flag
- `docs.rs/crate/clap/4.5.60/features` — Confirmed `env` is a NON-default feature flag in clap 4; must be explicitly listed
- `crates.io API` — Confirmed sqlx 0.8.6 is latest stable (0.9.0-alpha.1 is pre-release); clap 4.5.60; anyhow 1.0.102; tempfile 3.26.0; insta 1.46.3

### Secondary (MEDIUM confidence)

- Project `CONCERNS.md` (2026-02-24) — Confirmed: max_connections(1), sqlx 0.8 preference, env var over CLI flag, lib.rs requirement, Cargo.lock commitment, itertools skip
- Project `STATE.md` (2026-02-24) — Locked decisions confirmed; architecture notes aligned with research findings

### Tertiary (LOW confidence)

- None — all critical claims verified against official docs

---

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH — all versions fetched live from crates.io and docs.rs
- Architecture: HIGH — patterns derived from official clap/sqlx/tokio documentation; standard Rust CLI conventions
- Pitfalls: HIGH — confirmed against docs (clap env feature, TLS requirement, Cargo.lock guidance from Cargo book)

**Research date:** 2026-02-24
**Valid until:** 2026-08-24 (stable crates — sqlx, clap, tokio move slowly on major versions)

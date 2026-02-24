pub mod cli;
pub mod schema;
pub mod introspect;

use anyhow::{Context, Result};
use clap::Parser;
use cli::Cli;
use sqlx::postgres::PgPoolOptions;

pub async fn run() -> Result<()> {
    let args = Cli::parse();
    let _pool = connect(&args.database_url).await?;
    // Phase 2+: introspect schema, generate models, write output
    Ok(())
}

async fn connect(database_url: &str) -> Result<sqlx::PgPool> {
    PgPoolOptions::new()
        .max_connections(1)
        .connect(database_url)
        .await
        // SECURITY: Static message only — never interpolate database_url here or anywhere in this codebase.
        // Bad: with_context(|| format!("Failed to connect to {database_url}"))  <-- exposes credentials in stderr
        // Good: with_context(|| "Failed to connect to database (check DATABASE_URL)")
        .with_context(|| "Failed to connect to database (check DATABASE_URL)")
}

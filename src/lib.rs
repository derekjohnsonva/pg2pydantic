pub mod cli;
pub mod schema;
pub mod introspect;
pub mod typemap;
pub mod codegen;
pub mod output;

use anyhow::{Context, Result};
use clap::Parser;
use cli::Cli;
use sqlx::postgres::PgPoolOptions;

pub async fn run() -> Result<()> {
    let args = Cli::parse();
    let pool = connect(&args.database_url).await?;
    let db_schema = introspect::introspect(&pool, &args.schema)
        .await
        .with_context(|| "Schema introspection failed")?;

    let content = codegen::generate(&db_schema);
    let written = output::write_output(&args.output, &content)
        .with_context(|| format!("Failed to write output to {}", args.output.display()))?;

    if written {
        println!("Generated {}", args.output.display());
    } else {
        println!("No changes — {} is up to date", args.output.display());
    }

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

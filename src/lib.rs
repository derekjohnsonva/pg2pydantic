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

    // Basic summary — Phase 4 will replace this with full model generation
    println!(
        "Schema '{}': {} table(s), {} enum type(s)",
        args.schema,
        db_schema.tables.len(),
        db_schema.enums.len()
    );
    for table in &db_schema.tables {
        println!(
            "  table '{}': {} column(s), pk={:?}",
            table.name,
            table.columns.len(),
            table.primary_key
        );
    }
    for pg_enum in &db_schema.enums {
        println!("  enum '{}': {:?}", pg_enum.name, pg_enum.variants);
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

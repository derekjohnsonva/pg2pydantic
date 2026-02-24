use clap::Parser;
use std::path::PathBuf;

/// Introspect a PostgreSQL/Supabase schema and generate Pydantic v2 models.
#[derive(Parser, Debug)]
#[command(version, about)]
pub struct Cli {
    /// PostgreSQL connection URL.
    /// Prefer setting DATABASE_URL env var over this flag to avoid process listing exposure.
    #[arg(long, env = "DATABASE_URL")]
    pub database_url: String,

    /// PostgreSQL schema to introspect.
    #[arg(long, default_value = "public")]
    pub schema: String,

    /// Output path for the generated Python file.
    #[arg(long)]
    pub output: PathBuf,
}

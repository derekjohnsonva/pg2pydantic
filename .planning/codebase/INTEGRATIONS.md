# External Integrations

**Analysis Date:** 2026-02-24

## APIs & External Services

**PostgreSQL:**
- Supabase/PostgreSQL database - Source of schema introspection
  - Connection: DATABASE_URL environment variable
  - Client: sqlx with tokio runtime

## Data Storage

**Databases:**
- PostgreSQL - Primary data source for schema introspection
  - Connection: DATABASE_URL environment variable
  - Client: sqlx (async PostgreSQL driver)

**File Storage:**
- Local filesystem - Generated Pydantic models output
  - Path: Configurable output location

**Caching:**
- None currently implemented

## Authentication & Identity

**Auth Provider:**
- PostgreSQL authentication - Database connection credentials
  - Implementation: Standard PostgreSQL authentication via DATABASE_URL

## Monitoring & Observability

**Error Tracking:**
- None currently implemented

**Logs:**
- Standard output - CLI tool logs to console
- Error handling via anyhow crate

## CI/CD & Deployment

**Hosting:**
- GitHub Actions - Planned CI/CD platform

**CI Pipeline:**
- Not yet configured

## Environment Configuration

**Required env vars:**
- DATABASE_URL - PostgreSQL connection string

**Secrets location:**
- Environment variables - Database credentials
- No secrets stored in code

## Webhooks & Callbacks

**Incoming:**
- None

**Outgoing:**
- None

---

*Integration audit: 2026-02-24*
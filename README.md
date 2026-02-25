# pg2pydantic

Introspect a PostgreSQL database and generate typed [Pydantic v2](https://docs.pydantic.dev/) models. One command, one file, always in sync with your schema.

## What it does

Point `pg2pydantic` at a PostgreSQL (or Supabase) database and it produces a Python file with:

- **Four model variants per table** — `Base`, `Create`, `Update`, `Read`
- **Enum classes** for every PostgreSQL enum type
- **Correct type mappings** — `uuid.UUID`, `datetime.datetime`, `list[int]`, `Optional[str]`, etc.
- **Deterministic output** — same schema always produces byte-for-byte identical output

```
DATABASE_URL=postgres://... pg2pydantic --output app/models/generated.py
```

## Example output

Given a database with a `products` table and a `product_status` enum:

```python
# ## AUTO-GENERATED FILE. DO NOT EDIT.

import datetime
import uuid
from enum import Enum
from typing import Any

from pydantic import BaseModel


class ProductStatus(str, Enum):
    active = "active"
    on_hold = "on hold"
    out_of_stock = "out-of-stock"
    _3rd_party = "3rd party"


class ProductsBase(BaseModel):
    id: uuid.UUID
    name: str
    price: float
    description: str | None = None
    is_active: bool
    metadata: dict[str, Any] | None = None
    tags: list[str] | None = None
    category_id: int
    status: ProductStatus
    created_at: datetime.datetime


class ProductsCreate(BaseModel):
    name: str
    price: float
    description: str | None = None
    metadata: dict[str, Any] | None = None
    tags: list[str] | None = None
    category_id: int
    status: ProductStatus


class ProductsUpdate(BaseModel):
    id: uuid.UUID | None = None
    name: str | None = None
    price: float | None = None
    description: str | None = None
    is_active: bool | None = None
    metadata: dict[str, Any] | None = None
    tags: list[str] | None = None
    category_id: int | None = None
    status: ProductStatus | None = None
    created_at: datetime.datetime | None = None


class ProductsRead(BaseModel):
    id: uuid.UUID
    name: str
    price: float
    description: str | None = None
    is_active: bool
    metadata: dict[str, Any] | None = None
    tags: list[str] | None = None
    category_id: int
    status: ProductStatus
    created_at: datetime.datetime
```

### Model variants

| Variant | Fields | Use case |
|---------|--------|----------|
| `Base` | All columns | Shared field definitions |
| `Create` | Excludes PKs and columns with defaults | Insert payloads |
| `Update` | All fields as `Optional[T] = None` | Partial update payloads |
| `Read` | All columns including PKs | API responses |

## Installation

Requires Rust 1.85+ (edition 2024).

```bash
cargo install --path .
```

Or build from source:

```bash
git clone https://github.com/respondr/pg2pydantic.git
cd pg2pydantic
cargo build --release
# Binary at target/release/pg2pydantic
```

## Usage

```
pg2pydantic [OPTIONS] --output <OUTPUT>

Options:
    --database-url <DATABASE_URL>  PostgreSQL connection URL [env: DATABASE_URL]
    --schema <SCHEMA>              Schema to introspect [default: public]
    --output <OUTPUT>              Output path for the generated Python file
-h, --help                         Print help
-V, --version                      Print version
```

### Basic usage

```bash
# Via environment variable (recommended — avoids exposing credentials in ps)
export DATABASE_URL=postgres://user:pass@host:5432/mydb
pg2pydantic --output app/models/generated.py

# Via CLI flag
pg2pydantic --database-url postgres://user:pass@host:5432/mydb --output generated.py

# Specific schema
pg2pydantic --schema myschema --output models.py
```

### Idempotent writes

Running the tool twice against an unchanged schema skips the write:

```
$ pg2pydantic --output generated.py
Generated generated.py

$ pg2pydantic --output generated.py
No changes — generated.py is up to date
```

The output file is written atomically (temp file → rename) so a crash mid-write can never leave a corrupt file.

## Type mappings

| PostgreSQL | Python | Import |
|------------|--------|--------|
| `uuid` | `uuid.UUID` | `import uuid` |
| `integer`, `bigint`, `smallint` | `int` | — |
| `numeric`, `double precision`, `real` | `float` | — |
| `boolean` | `bool` | — |
| `text`, `varchar`, `char` | `str` | — |
| `json`, `jsonb` | `dict[str, Any]` | `from typing import Any` |
| `timestamp`, `timestamptz` | `datetime.datetime` | `import datetime` |
| `date` | `datetime.date` | `import datetime` |
| `time`, `timetz` | `datetime.time` | `import datetime` |
| `interval` | `datetime.timedelta` | `import datetime` |
| `bytea` | `bytes` | — |
| `inet`, `cidr`, `macaddr` | `str` | — |
| `integer[]`, `text[]`, etc. | `list[int]`, `list[str]`, etc. | — |
| Enum types | Generated `(str, Enum)` class | `from enum import Enum` |

Array inner types are resolved via the `pg_type` catalog — not string matching.

## Enum handling

PostgreSQL enum variants are normalized to valid Python identifiers:

| PostgreSQL variant | Python identifier |
|-------------------|-------------------|
| `pending` | `pending` |
| `in progress` | `in_progress` |
| `out-of-stock` | `out_of_stock` |
| `3rd party` | `_3rd_party` |

## Setting up CI drift detection

Commit the generated file to your repo, then add a GitHub Actions workflow that regenerates and checks for differences:

```yaml
# .github/workflows/schema-drift.yml
name: Schema Drift Check

on:
  pull_request:
  push:
    branches: [main]

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4

      - name: Install pg2pydantic
        run: cargo install --path path/to/pg2pydantic  # or install from registry

      - name: Regenerate models
        env:
          DATABASE_URL: ${{ secrets.DATABASE_URL }}
        run: pg2pydantic --output app/models/generated.py

      - name: Check for drift
        run: |
          git diff --exit-code app/models/generated.py || {
            echo "::error::generated.py is out of date. Run pg2pydantic and commit the result."
            exit 1
          }
```

Set `DATABASE_URL` as a [repository secret](https://docs.github.com/en/actions/security-for-github-actions/security-guides/using-secrets-in-github-actions) — it will never appear in workflow logs.

## Supabase

Works with Supabase out of the box. Use the connection pooler URL from your Supabase dashboard:

```bash
export DATABASE_URL=postgresql://postgres.[project-ref]:[password]@aws-0-[region].pooler.supabase.com:6543/postgres
pg2pydantic --output generated.py
```

Use the **pooler** hostname (`*.pooler.supabase.com:6543`), not the direct connection (`db.*.supabase.co:5432`) — the direct hostname may resolve to IPv6-only addresses that aren't reachable from all networks.

## Development

```bash
# Run tests
cargo test

# Run with insta snapshot review (after changing codegen)
cargo insta test
cargo insta review
```

## License

MIT

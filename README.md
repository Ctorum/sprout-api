# sprout-api

HTTP API for sprout-web. Rust, Axum 0.8, PostgreSQL. The behaviour is specified in [CONTRACT.md](CONTRACT.md).

## Run

```sh
cp .env.example .env
openssl rand -hex 32
cargo run
```

Put the generated value in `JWT_SECRET`. The database must exist; migrations are applied at boot.

## Environment

| Variable | Default | Meaning |
| --- | --- | --- |
| `DATABASE_URL` | required | PostgreSQL connection URL. TLS is supported: `?sslmode=require` encrypts, `?sslmode=verify-full` also checks the certificate against public roots (add `sslrootcert=<file>` for a private CA) |
| `JWT_SECRET` | required | at least 32 characters, otherwise the API refuses to boot |
| `PORT` | `8080` | listen port |
| `CORS_ORIGIN` | `http://localhost:3000` | comma separated allowed origins |
| `SEED_DEMO` | `false` | `true` creates `demo@sprout.local` / `sprout-demo` with sample data. The password is public, so never enable it in production |

## Authentication

`POST /auth/register` and `POST /auth/login` return a JWT valid for 30 days. Send it as `Authorization: Bearer <token>`. Handlers under `/scopes/{scope}` take the `Workspace` extractor and filter every query by `workspace.id`.

## Cash cycle

Company scope only. `PATCH /scopes/company/cash-cycle` records in how many days customers pay the company (`receivableDays`) and in how many days it pays suppliers (`payableDays`). `GET /scopes/company` then returns `cashCycle` with the gap in days and an estimate of the cash needed to cover it, based on monthly expenses. Formulas are in [CONTRACT.md](CONTRACT.md).

## Test

```sh
DATABASE_URL=postgres://postgres:postgres@localhost:5432/sprout cargo test
cargo clippy --all-targets -- -D warnings
```

Each `#[sqlx::test]` creates its own temporary database, so the role needs `CREATEDB`.

## Layout

```
migrations/        schema, embedded in the binary
src/main.rs        boot
src/routes.rs      AppState, app(), /health, CORS
src/settings.rs    environment
src/infra/         pool, ids and months, response envelope, AppError, ValidJson
src/auth/          register, login, me, AuthUser and Workspace extractors
src/scopes/        /scopes and the ScopeData aggregate, cashflow, cash cycle and net worth
src/goals/         goals and progress
src/entries/       entries
src/holdings/      holdings
src/accounts/      accounts
src/household/     members
src/planning/      plan and flow
src/seed.rs        demo data
tests/common/      shared test helpers
```

A domain holds `models.rs`, `enums.rs`, `schemas.rs` (inputs implementing `Validate`), `services.rs` (queries) and `routes.rs` (handlers and router).

Project convention: no comments in source code.

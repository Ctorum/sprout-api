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
| `LOGIN_MAX_ATTEMPTS` | `5` | failed logins allowed per window for one email from one address, 1 to 1000 |
| `LOGIN_WINDOW_SECONDS` | `900` | length of that window, 1 to 86400 |
| `TRUSTED_PROXY_HOPS` | `0` | number of reverse proxies in front of the API that append to `X-Forwarded-For`, 0 to 10. `0` ignores the header |

## Authentication

`POST /auth/register` and `POST /auth/login` return a JWT valid for 30 days. Send it as `Authorization: Bearer <token>`. Handlers under `/scopes/{scope}` take the `Workspace` extractor and filter every query by `workspace.id`.

## Login limit

`POST /auth/login` answers 429 with `Retry-After` once an email has had `LOGIN_MAX_ATTEMPTS` failed logins from one address within `LOGIN_WINDOW_SECONDS`, or once an address has had ten times that many across all emails. An attempt is counted before the password is checked, so parallel requests cannot exceed the limit. A successful login clears the count for that email. The window starts at the first attempt and rejected requests do not extend it. IPv6 addresses are counted per /64. At most as many passwords are hashed at once as there are CPUs.

Behind a reverse proxy, set `TRUSTED_PROXY_HOPS`, otherwise every client shares the proxy address and anyone can lock out an email for everyone. Setting it without such a proxy lets clients forge their address.

Not covered:

- counters live in memory: each instance counts on its own and a restart clears them
- there is no per-email total, so guesses spread over many addresses get the full allowance from each; this is deliberate, as a total would let anyone lock out any account
- at most 10000 counters are kept; past that the least used are dropped
- clients behind one NAT share the per-address limit
- `/auth/register` is not rate limited and still reveals whether an email is registered (409)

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

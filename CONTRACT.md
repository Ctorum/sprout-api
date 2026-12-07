# Sprout API contract

Source of truth for sprout-api and sprout-web. It supersedes `TODO.md` where they differ.

## General
- Base URL `http://localhost:8080`. JSON, camelCase keys.
- Envelope (as in tulha-api): `{ "success": bool, "message": string, "data"?: any, "detail"?: string }`. `detail` only on 4xx; never leak database errors.
- Status: 200, 201 (create), 400, 401, 403, 404, 409, 429, 500. DELETE returns 200 with the envelope.
- Money: integers (i64). Only `Holding.change` is a float. Months `YYYY-MM`, dates `YYYY-MM-DD`. A net worth snapshot date in the future or before 1900 is 400.
- Scope: `personal | household | company`. Unknown scope: 404.
- Every route except `/health`, `/auth/register`, `/auth/login` needs `Authorization: Bearer <jwt>`.
- The workspace is resolved from (authenticated user, scope) on every request, never from client input. Every query filters by it. An id from another workspace is 404.
- PATCH: absent field means unchanged.
- Limits: names 1..120 characters; money magnitudes up to 999999999999; `Holding.change` within ±1e9. Snapshot dates may be at most one day ahead of the server's date (timezones). A goal split is cleared by sending `{}`. Entry due dates and goal and contribution months must be within the years 1900..2999 (400).

## Auth
- `POST /auth/register {name,email,password}` (password >= 8) -> 201 `{token,user:{id,email,name}}`; duplicate email 409. Creates the user's three workspaces.
- `POST /auth/login {email,password}` -> `{token,user}`; wrong credentials 401.
  - Too many attempts: 429 with a `Retry-After` header in seconds (listed in `Access-Control-Expose-Headers`), also for correct credentials. The limit is `LOGIN_MAX_ATTEMPTS` failed logins per email and client address in `LOGIN_WINDOW_SECONDS`, and ten times that per address.
- `GET /auth/me` -> `{id,email,name}`.

## Reads
- `GET /health` -> data `{status:"ok"}` (also pings the database).
- `GET /scopes` -> `[{id}]` for the three scopes.
- `GET /scopes/{scope}` -> ScopeData:
  `{netWorth, netWorthHistory:[{date,value}], income, expenses, goals:[Goal], upcoming:[Entry], holdings:[Holding], accounts:[Account], members?:[Member], cashCycle?:CashCycle}`
  - `cashCycle` only for company, and only once configured.
  - `members` only for household. `netWorth` = latest snapshot value, 0 if none.
  - `upcoming` = unsettled entries sorted by dueDate, overdue ones included (negative inDays).

## Types
- Goal `{id,name,target,months,start,history:[int],split?:{memberId:percent},progress:Progress}`
  - `history` is cumulative saved per month from `start` through max(last contribution month, previous calendar month); `[]` if that is before `start` or the goal has not begun.
- Progress `{saved,share,plan:[number],aheadMonths,monthlyNeeded,monthsLeft,deadline,overdue,pace,arrival,skipArrival}`
  - elapsed = history.length; step = target/months; saved = last history value or 0
  - plan has max(months, elapsed) points, plan[i] = min(step*(i+1), target)
  - aheadMonths = elapsed == 0 ? 0 : round((saved - plan[elapsed-1]) / step)
  - monthsLeft = max(months - elapsed, 0)
  - monthlyNeeded = saved >= target ? 0 : ceil((target - saved) / max(monthsLeft, 1))
  - overdue = saved < target and elapsed >= months
  - deadline = start + months - 1
  - pace = average monthly increment over the last up to 3 history months (month before start counts as 0 saved)
  - arrival = saved >= target ? first month history reached target : pace <= 0 ? null : start + elapsed - 1 + ceil((target-saved)/pace)
  - skipArrival = arrival + 1 month while not reached, else same as arrival (null stays null)
- Entry `{id,name,amount,kind:"debt"|"credit"|"invest",dueDate,inDays,confirmed,settled}`
- Holding `{id,name,value,change}`
- Account `{id,name,kind:"checking"|"savings"|"cash"|"card",balance}` (card balance may be negative)
- CashCycle `{receivableDays,payableDays,gapDays,cashNeeded}` — days until customers pay the company and until it pays suppliers; gapDays = receivableDays - payableDays (may be negative); cashNeeded = ceil(max(gapDays,0) * monthly expenses / 30), an estimate.
- Member `{id,name,income,expenses,surplus,put}` — surplus = income - expenses; put = sum over unfinished goals of monthlyNeeded * split[member]/100, rounded.

## Writes (all under `/scopes/{scope}`)
- `/goals`: GET list, POST `{name,target>0,months 1..600,start,split?}`; `/goals/{id}`: GET, PATCH, DELETE.
  - `split` only for household; keys must be members of that workspace; percents are positive integers summing to 100.
  - `GET /goals/{id}/progress` -> Progress.
  - `POST /goals/{id}/contributions {amount>0, month?}` (default current month) -> updated Goal. Same month twice: 409. Month before start or in the future: 400.
  - `GET /goals/{id}/contributions` -> `[{month,amount}]`, ascending by month.
  - `PUT /goals/{id}/contributions/{month} {amount>0}` replaces that month's amount; `DELETE /goals/{id}/contributions/{month}` removes it. Both return the updated Goal; a month with no contribution is 404.
- `/entries`: GET (all, sorted by dueDate), POST `{name,amount>0,kind,dueDate,confirmed?,settled?}`; `/entries/{id}`: PATCH, DELETE.
- `/holdings`: GET, POST `{name,value>=0,change}`; `/holdings/{id}`: PATCH, DELETE.
- `/accounts`: GET, POST `{name,kind,balance}`; `/accounts/{id}`: PATCH, DELETE.
- `PATCH /cashflow {income?>=0,expenses?>=0}` -> `{income,expenses}`.
- `PATCH /cash-cycle {receivableDays?,payableDays?}` (integers 0..365; company only, other scopes 404) -> CashCycle. While unset both are required (400); afterwards an absent field is unchanged.
- `GET /networth` -> `[{date,value}]`; `POST /networth/snapshots {value,date?}` (default today, upsert per date).
- `/members` (household only, other scopes 404): GET, POST `{name,income>=0,expenses>=0}`; `/members/{id}`: PATCH, DELETE. Deleting a member removes them from goal splits (a split left not summing to 100 is cleared). The workspace owner can delete a member linked to another user (403 for anyone else): that user's household goes back to their own workspace, the member row is deleted and the invite code is rotated. The owner's row and your own row cannot be deleted (409).
  - The `/members` responses add `linked` (has a user account) and `isYou` to Member. `ScopeData.members` does not carry them.
- Household sharing: `GET /scopes/household/invite` -> `{code}`, workspace owner only (403 otherwise, which is how a client learns it is not the owner); `POST /scopes/household/join {code}` -> user's household scope now points to the inviter's workspace and they get a member row (bad code 404, already there 409); `POST /scopes/household/leave` -> back to own workspace (409 if already on own). Own data is kept while away. Leaving keeps the member row, unlinked, and rotates the invite code; joining another household while a guest leaves the first the same way.

## Planning
- `GET /scopes/{scope}/plan` -> `{surplus,needed,gap,goals:[{id,name,needed,funded,monthsSlip}]}`
  - surplus = income - expenses; unfinished goals sorted by nearest deadline; needed = sum monthlyNeeded; gap = max(needed - surplus, 0)
  - surplus is allocated in order: funded = min(monthlyNeeded, remaining); monthsSlip = 0 if fully funded, null if funded 0, else max(ceil((target-saved)/funded) - max(monthsLeft,1), 0)
- `GET /scopes/{scope}/flow` -> 4 windows `[{from,to,confirmedIn,expectedIn,out}]` for days 0-7, 8-14, 15-21, 22-30. Unsettled only; overdue counts in the first window. credit confirmed -> confirmedIn, unconfirmed -> expectedIn; debt and invest -> out.

## Environment
- API: `DATABASE_URL`, `JWT_SECRET` (>= 32 chars, refuse to boot otherwise), `PORT` (default 8080), `CORS_ORIGIN` (comma separated, default `http://localhost:3000`), `SEED_DEMO` (`true` creates `demo@sprout.local` / `sprout-demo` with the data from sprout-web's `app/[lang]/data.ts`, names in Portuguese from `dictionaries/pt.json`, dates relative to today so the last history month is the previous month; idempotent). The demo company also has receivableDays 45 and payableDays 15. `LOGIN_MAX_ATTEMPTS` (default 5, 1..1000), `LOGIN_WINDOW_SECONDS` (default 900, 1..86400), `TRUSTED_PROXY_HOPS` (default 0, 0..10); an invalid value refuses to boot.
- Web: `NEXT_PUBLIC_API_URL` (default `http://localhost:8080`).

## Out of scope
pagination, OpenAPI, Docker/deploy.

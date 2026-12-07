CREATE TABLE users (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL CHECK (name <> ''),
    email TEXT NOT NULL UNIQUE CHECK (email = lower(email)),
    password_hash TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE workspaces (
    id TEXT PRIMARY KEY,
    scope TEXT NOT NULL CHECK (scope IN ('personal', 'household', 'company')),
    owner_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    income BIGINT NOT NULL DEFAULT 0 CHECK (income >= 0),
    expenses BIGINT NOT NULL DEFAULT 0 CHECK (expenses >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (owner_id, scope),
    UNIQUE (id, scope)
);

CREATE TABLE memberships (
    user_id TEXT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    scope TEXT NOT NULL,
    workspace_id TEXT NOT NULL,
    PRIMARY KEY (user_id, scope),
    FOREIGN KEY (workspace_id, scope) REFERENCES workspaces (id, scope) ON DELETE CASCADE
);
CREATE INDEX memberships_workspace_idx ON memberships (workspace_id);

CREATE TABLE members (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    user_id TEXT REFERENCES users (id) ON DELETE SET NULL,
    name TEXT NOT NULL CHECK (name <> ''),
    income BIGINT NOT NULL DEFAULT 0 CHECK (income >= 0),
    expenses BIGINT NOT NULL DEFAULT 0 CHECK (expenses >= 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, user_id),
    UNIQUE (id, workspace_id)
);
CREATE INDEX members_user_idx ON members (user_id);

CREATE TABLE goals (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name <> ''),
    target BIGINT NOT NULL CHECK (target > 0),
    months INTEGER NOT NULL CHECK (months BETWEEN 1 AND 600),
    start_month TEXT NOT NULL CHECK (start_month ~ '^(19|2[0-9])[0-9]{2}-(0[1-9]|1[0-2])$'),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (id, workspace_id)
);
CREATE INDEX goals_workspace_idx ON goals (workspace_id);

CREATE TABLE goal_splits (
    goal_id TEXT NOT NULL,
    member_id TEXT NOT NULL,
    workspace_id TEXT NOT NULL,
    percent INTEGER NOT NULL CHECK (percent BETWEEN 1 AND 100),
    PRIMARY KEY (goal_id, member_id),
    FOREIGN KEY (goal_id, workspace_id) REFERENCES goals (id, workspace_id) ON DELETE CASCADE,
    FOREIGN KEY (member_id, workspace_id) REFERENCES members (id, workspace_id) ON DELETE CASCADE
);
CREATE INDEX goal_splits_workspace_idx ON goal_splits (workspace_id);
CREATE INDEX goal_splits_member_idx ON goal_splits (member_id);

CREATE TABLE goal_contributions (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL,
    goal_id TEXT NOT NULL,
    month TEXT NOT NULL CHECK (month ~ '^(19|2[0-9])[0-9]{2}-(0[1-9]|1[0-2])$'),
    amount BIGINT NOT NULL CHECK (amount > 0),
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (goal_id, month),
    FOREIGN KEY (goal_id, workspace_id) REFERENCES goals (id, workspace_id) ON DELETE CASCADE
);
CREATE INDEX goal_contributions_workspace_idx ON goal_contributions (workspace_id);

CREATE TABLE entries (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name <> ''),
    amount BIGINT NOT NULL CHECK (amount > 0),
    kind TEXT NOT NULL CHECK (kind IN ('debt', 'credit', 'invest')),
    due_date DATE NOT NULL,
    confirmed BOOLEAN NOT NULL DEFAULT FALSE,
    settled BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX entries_workspace_due_idx ON entries (workspace_id, due_date);

CREATE TABLE holdings (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name <> ''),
    value BIGINT NOT NULL CHECK (value >= 0),
    change DOUBLE PRECISION NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX holdings_workspace_idx ON holdings (workspace_id);

CREATE TABLE accounts (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    name TEXT NOT NULL CHECK (name <> ''),
    kind TEXT NOT NULL CHECK (kind IN ('checking', 'savings', 'cash', 'card')),
    balance BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX accounts_workspace_idx ON accounts (workspace_id);

CREATE TABLE net_worth_snapshots (
    id TEXT PRIMARY KEY,
    workspace_id TEXT NOT NULL REFERENCES workspaces (id) ON DELETE CASCADE,
    date DATE NOT NULL,
    value BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (workspace_id, date)
);

CREATE TABLE invite_codes (
    workspace_id TEXT PRIMARY KEY REFERENCES workspaces (id) ON DELETE CASCADE,
    code TEXT NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

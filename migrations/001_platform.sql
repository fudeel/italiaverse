-- Shared SQLite / PostgreSQL DDL. Identifiers are application-generated;
-- timestamps are Unix seconds except where the column name says otherwise.
CREATE TABLE IF NOT EXISTS accounts (
    id TEXT PRIMARY KEY NOT NULL,
    email TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    recovery_hash TEXT UNIQUE,
    created BIGINT NOT NULL
);
CREATE TABLE IF NOT EXISTS sessions (
    token_hash TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    expires BIGINT NOT NULL
);
CREATE INDEX IF NOT EXISTS sessions_account ON sessions(account_id);
CREATE TABLE IF NOT EXISTS campaigns (
    id TEXT PRIMARY KEY NOT NULL,
    owner_id TEXT NOT NULL REFERENCES accounts(id),
    title TEXT NOT NULL,
    invite TEXT UNIQUE,
    state TEXT NOT NULL,
    game_minute BIGINT NOT NULL,
    tick_ms BIGINT NOT NULL DEFAULT 0,
    finished INTEGER NOT NULL DEFAULT 0 CHECK(finished IN (0,1)),
    archived INTEGER NOT NULL DEFAULT 0 CHECK(archived IN (0,1)),
    updated BIGINT NOT NULL
);
CREATE TABLE IF NOT EXISTS seats (
    campaign_id TEXT NOT NULL REFERENCES campaigns(id),
    account_id TEXT NOT NULL REFERENCES accounts(id),
    region INTEGER NOT NULL CHECK(region BETWEEN 0 AND 19),
    seen_ms BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (campaign_id,account_id),
    UNIQUE (campaign_id,region)
);
CREATE INDEX IF NOT EXISTS account_seats ON seats(account_id,seen_ms);
CREATE TABLE IF NOT EXISTS purchases (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id),
    mode TEXT NOT NULL CHECK(mode IN ('local','test','live')),
    coins BIGINT NOT NULL CHECK(coins > 0),
    cents BIGINT NOT NULL CHECK(cents > 0),
    checkout TEXT UNIQUE,
    created BIGINT NOT NULL
);
CREATE INDEX IF NOT EXISTS account_purchases ON purchases(account_id,created);
-- A positive entry is backed by exactly one purchase. Negative entries are
-- recorded atomically with the campaign update. Never trust a client balance.
CREATE TABLE IF NOT EXISTS ledger (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id),
    mode TEXT NOT NULL CHECK(mode IN ('local','test','live')),
    amount BIGINT NOT NULL,
    purchase_id TEXT UNIQUE REFERENCES purchases(id),
    campaign_id TEXT REFERENCES campaigns(id),
    description TEXT NOT NULL,
    created BIGINT NOT NULL,
    CHECK ((amount > 0 AND purchase_id IS NOT NULL AND campaign_id IS NULL)
        OR (amount < 0 AND purchase_id IS NULL AND campaign_id IS NOT NULL))
);
CREATE INDEX IF NOT EXISTS account_ledger ON ledger(account_id,mode,created);

CREATE TABLE IF NOT EXISTS suspended_accounts (
    account_id TEXT PRIMARY KEY NOT NULL REFERENCES accounts(id) ON DELETE CASCADE
);
CREATE TABLE IF NOT EXISTS hidden_games (
    campaign_id TEXT NOT NULL,
    account_id TEXT NOT NULL,
    PRIMARY KEY (campaign_id,account_id),
    FOREIGN KEY (campaign_id,account_id) REFERENCES seats(campaign_id,account_id) ON DELETE CASCADE
);

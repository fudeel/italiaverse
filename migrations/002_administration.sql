-- Administrators, wallet corrections, store settings and the clock of each
-- campaign. Shared SQLite / PostgreSQL DDL, applied after 001_platform.sql.
CREATE TABLE IF NOT EXISTS admins (
    account_id TEXT PRIMARY KEY NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    created BIGINT NOT NULL
);
-- Tokens that did not come from a purchase or a boost. The balance of a wallet
-- is the sum of its ledger and its adjustments.
CREATE TABLE IF NOT EXISTS adjustments (
    id TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL REFERENCES accounts(id),
    mode TEXT NOT NULL CHECK(mode IN ('local','test','live')),
    amount BIGINT NOT NULL,
    kind TEXT NOT NULL CHECK(kind IN ('grant','deduct','refund','dispute','restored')),
    purchase_id TEXT REFERENCES purchases(id),
    reason TEXT NOT NULL,
    created BIGINT NOT NULL,
    UNIQUE (purchase_id,kind),
    CHECK ((kind IN ('grant','restored') AND amount > 0) OR (kind NOT IN ('grant','restored') AND amount < 0)),
    CHECK ((kind IN ('grant','deduct')) = (purchase_id IS NULL))
);
CREATE INDEX IF NOT EXISTS account_adjustments ON adjustments(account_id,mode,created);
-- Stripe names refunds and disputes by payment, not by Checkout session.
CREATE TABLE IF NOT EXISTS payments (
    purchase_id TEXT PRIMARY KEY NOT NULL REFERENCES purchases(id),
    intent TEXT NOT NULL UNIQUE
);
-- Campaign minutes per real second. Without a row the clock runs at one.
CREATE TABLE IF NOT EXISTS paces (
    campaign_id TEXT PRIMARY KEY NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
    pace INTEGER NOT NULL CHECK(pace BETWEEN 0 AND 10)
);
CREATE TABLE IF NOT EXISTS settings (
    name TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);
-- What administrators, hosts and Stripe changed. Names are kept as text, so an
-- entry stays readable after the account or the campaign is gone.
CREATE TABLE IF NOT EXISTS audit (
    id TEXT PRIMARY KEY NOT NULL,
    created BIGINT NOT NULL,
    actor TEXT NOT NULL,
    account_id TEXT,
    campaign_id TEXT,
    action TEXT NOT NULL,
    detail TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS audit_created ON audit(created);

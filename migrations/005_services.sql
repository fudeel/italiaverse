-- Firebase and Stripe. Shared SQLite / PostgreSQL DDL, applied after 004_tutorials.sql.
-- The user of Firebase Authentication that belongs to an account. Where one is, the account
-- can have 'firebase' in the place of its password hash: then Firebase keeps the password.
CREATE TABLE IF NOT EXISTS identities (
    account_id TEXT PRIMARY KEY NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    uid TEXT NOT NULL UNIQUE,
    -- The number of the Google account that signs in.
    google TEXT UNIQUE,
    -- Whether the player opened the link that came to the address of the account.
    verified INTEGER NOT NULL DEFAULT 0 CHECK(verified IN (0,1)),
    -- Whether Firebase has a password, and when it last changed as far as this server knows.
    password INTEGER NOT NULL DEFAULT 0 CHECK(password IN (0,1)),
    changed_ms BIGINT NOT NULL DEFAULT 0
);
-- An account that began with a user name instead of an address keeps the name for signing in.
CREATE TABLE IF NOT EXISTS user_names (
    name TEXT PRIMARY KEY NOT NULL,
    account_id TEXT NOT NULL UNIQUE REFERENCES accounts(id) ON DELETE CASCADE
);
-- What Firebase still has to learn: a changed user, administrator or payment, or an email to
-- send. A row says which one and not what changed, so the newest state is what goes out.
CREATE TABLE IF NOT EXISTS outbox (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    -- The language of an email.
    note TEXT NOT NULL,
    due BIGINT NOT NULL,
    tries INTEGER NOT NULL DEFAULT 0,
    -- Changes with every new reason, so a change during the sending is not lost.
    version BIGINT NOT NULL DEFAULT 0,
    PRIMARY KEY (kind,id)
);
CREATE INDEX IF NOT EXISTS outbox_due ON outbox(due);
-- What Stripe sold with a purchase, and how the payment went.
CREATE TABLE IF NOT EXISTS orders (
    purchase_id TEXT PRIMARY KEY NOT NULL REFERENCES purchases(id),
    product TEXT NOT NULL,
    price TEXT NOT NULL,
    currency TEXT NOT NULL,
    status TEXT NOT NULL CHECK(status IN ('open','paid','failed','cancelled','expired','refunded','disputed')),
    updated BIGINT NOT NULL
);
CREATE INDEX IF NOT EXISTS orders_status ON orders(status,updated);

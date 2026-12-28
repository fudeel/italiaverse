-- Tutorials. Shared SQLite / PostgreSQL DDL, applied after 003_public_games.sql.
-- One row for each lesson that an account has begun. The tokens of a lesson are in
-- adjustments, under an id made of the account, the lesson and the wallet.
CREATE TABLE IF NOT EXISTS lessons (
    account_id TEXT NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    lesson TEXT NOT NULL,
    -- How many of its goals are met in the present attempt.
    goal INTEGER NOT NULL CHECK(goal>=0),
    -- The scene of the present attempt, and when it last moved. Without a state it is over.
    state TEXT,
    tick_ms BIGINT NOT NULL,
    -- When the lesson was completed for the first time.
    finished BIGINT,
    PRIMARY KEY (account_id,lesson)
);

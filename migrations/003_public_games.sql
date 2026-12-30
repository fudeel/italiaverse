-- Public games and finer clocks. Shared SQLite / PostgreSQL DDL, applied after
-- 002_administration.sql. An administrator owns a public game and nobody hosts it.
CREATE TABLE IF NOT EXISTS public_games (
    campaign_id TEXT PRIMARY KEY NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
    about TEXT NOT NULL,
    places INTEGER NOT NULL CHECK(places BETWEEN 1 AND 20),
    boosts INTEGER NOT NULL CHECK(boosts IN (0,1)),
    joining INTEGER NOT NULL CHECK(joining IN (0,1))
);
-- Campaign minutes per real minute. Without a row the clock runs at sixty. This table
-- replaces paces, which counted by the second and had no slow speeds.
CREATE TABLE IF NOT EXISTS speeds (
    campaign_id TEXT PRIMARY KEY NOT NULL REFERENCES campaigns(id) ON DELETE CASCADE,
    rate INTEGER NOT NULL CHECK(rate BETWEEN 0 AND 600)
);
INSERT INTO speeds(campaign_id,rate) SELECT campaign_id,pace*60 FROM paces WHERE campaign_id NOT IN (SELECT campaign_id FROM speeds);
DELETE FROM paces;

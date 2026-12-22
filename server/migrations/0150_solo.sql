-- SOLO-01: `solo` marks the user of a server without accounts (KOMPANION_SOLO); the first real account takes it over.
-- `first_start`: this user has not picked a model yet. Users that are there already have.
ALTER TABLE users ADD COLUMN solo INTEGER NOT NULL DEFAULT 0;
ALTER TABLE users ADD COLUMN first_start INTEGER NOT NULL DEFAULT 0;

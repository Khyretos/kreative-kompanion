-- SHIELD-01: whether the commands of this run stay behind the shield on Linux. Only the user turns it off, per start.
ALTER TABLE runs ADD COLUMN shield INTEGER NOT NULL DEFAULT 1;

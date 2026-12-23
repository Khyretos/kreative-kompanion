-- SOLO-01: `solo` marks the user of a server without accounts (KOMPANION_SOLO); the first real account takes it over.
-- `first_start`: this user has not picked a model yet. Users that are there already have.
ALTER TABLE users ADD COLUMN solo INTEGER NOT NULL DEFAULT 0;
ALTER TABLE users ADD COLUMN first_start INTEGER NOT NULL DEFAULT 0;

-- The Overseer is a role too (OVR-01), but the table refused it, so a model picked for it was never saved.
CREATE TABLE user_roles_new (
    user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role        TEXT NOT NULL CHECK (role IN ('orchestrator', 'worker', 'reviewer', 'overseer')),
    provider_id TEXT NOT NULL,
    model_id    TEXT NOT NULL,
    effort      TEXT NOT NULL DEFAULT 'auto',
    PRIMARY KEY (user_id, role)
);
INSERT INTO user_roles_new (user_id, role, provider_id, model_id, effort) SELECT user_id, role, provider_id, model_id, effort FROM user_roles;
DROP TABLE user_roles;
ALTER TABLE user_roles_new RENAME TO user_roles;

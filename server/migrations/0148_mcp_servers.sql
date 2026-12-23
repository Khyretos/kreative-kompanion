-- MCP-ADD: MCP servers a user added in the app, next to the [[mcp]] entries of kompanion.toml. They are the user's own.
-- http: the server asks the address; a key is only named (an environment variable or a secret file), never kept here.
-- program: a paired computer of the user runs argv, exactly as the user allowed it; env_file is a file on that computer.
CREATE TABLE mcp_servers (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    description TEXT,
    kind TEXT NOT NULL CHECK (kind IN ('http', 'program')),
    url TEXT NOT NULL DEFAULT '',
    token_env TEXT,
    token_file TEXT,
    machine_id TEXT REFERENCES machines(id) ON DELETE CASCADE,
    argv TEXT NOT NULL DEFAULT '[]',
    folder TEXT,
    env_file TEXT,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    UNIQUE (user_id, name)
);

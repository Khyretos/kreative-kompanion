-- REVIEW-01: comments on lines of a task's changes. open: written, not sent yet; sent: the worker has it; done: a run that
-- had it finished. side says which numbers `line` counts in: the file before (old) or after (new) the task's work.
CREATE TABLE task_comments (
    id         TEXT PRIMARY KEY,
    task_id    TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    file       TEXT NOT NULL,
    side       TEXT NOT NULL CHECK (side IN ('old', 'new')),
    line       INTEGER NOT NULL,
    quote      TEXT NOT NULL DEFAULT '',
    body       TEXT NOT NULL,
    state      TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'sent', 'done')),
    created_at TEXT NOT NULL
);
CREATE INDEX task_comments_task ON task_comments(task_id, state);
-- When the user said the changes are fine; a new run empties it again.
ALTER TABLE tasks ADD COLUMN reviewed_at TEXT;

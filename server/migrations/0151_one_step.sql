-- UNDO-01: rights a computer has for one step only, with the grant that was there before. A server that stops halfway takes
-- them back when it starts again.
CREATE TABLE one_step_rights (
    machine_id TEXT NOT NULL REFERENCES machines(id) ON DELETE CASCADE,
    target     TEXT NOT NULL,
    user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    earlier    TEXT,
    PRIMARY KEY (machine_id, target)
);

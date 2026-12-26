-- The user let the reviewer of this run read the task's changes without a card. Off unless they ticked it at the start.
ALTER TABLE runs ADD COLUMN review_unasked INTEGER NOT NULL DEFAULT 0;

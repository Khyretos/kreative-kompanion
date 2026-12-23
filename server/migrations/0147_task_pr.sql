-- SHIP-01: the pull request of a task's branch (its page), once there is one.
ALTER TABLE tasks ADD COLUMN pr_url TEXT;

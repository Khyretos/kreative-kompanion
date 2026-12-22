-- TREE-01: a task's own copy (git worktree) in the user's folder. copy_name stays the same when the title changes,
-- so a second run goes on in the same copy; branch and base (the commit it started from) are what the last run used.
-- All NULL: the task works in the folder itself (no git there, or an older runner).
ALTER TABLE tasks ADD COLUMN copy_name TEXT;
ALTER TABLE tasks ADD COLUMN branch TEXT;
ALTER TABLE tasks ADD COLUMN base TEXT;

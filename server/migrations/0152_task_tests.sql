-- TESTS-01: what the newest run knows about tests: passed, failed, none (no test ran) or check (the task's own check command
-- passed). NULL: not known (yet), and the screen claims nothing.
ALTER TABLE tasks ADD COLUMN tests TEXT;

---
name: orchestrator
description: Planning tasks into steps, building job prompts, running the drafting pipeline and PRs.
roles: [orchestrator]
tags: [plan, prompt, pipeline, pr]
repos: [kreative-kompanion]
---
# Orchestrator

Lessons for the orchestrator role. Numbered and dated, newest last.

- Build job prompts with a quoted heredoc (`<<'EOF'`) or a file. In an unquoted heredoc the
  backticks around code names run as shell commands and the model gets a garbled prompt.
- Keep each draft under about 250 lines of output. At 600+ lines the 9B model drops the spec,
  invents code, and copies context files into the output. Split big modules into small files,
  and put signatures in the prompt rather than whole context files.
- Never `pkill -f <pattern>` with a pattern that appears in your own command line: it kills
  your own shell. Use `pgrep -f '[d]ist/name'` (the bracket trick) and kill the pids you see.
- PC agent prompts: tell the model to finish every part of a request (one tool call after
  another), and to claim success only when a result says "done" with "exit: 0", quoting the key
  output line. Give tool results outcome-first ("The step ran. State: done. Output: ..."), and
  the end of long output, where the exit code is.
- Deploy from a clean checkout of origin/main with `docker compose up -d --build`. The server refuses to start on a database with a migration it doesn't
  know: other threads merge too (2026-10-04, a deploy without their 0100 migration
  crash-looped production). Before adding a migration, check the numbers on origin/main
  (`git ls-tree origin/main server/migrations/`); the asset thread uses 0100 and up.
- (2026-10-04, W2 end-to-end) Plan steps are changes, each with a "done when" the worker can see:
  `[{"step": "add char_count to textutil.py", "done_when": "textutil.py defines char_count"}]`.
  Never a step that only opens, reads or finds something, and never "run the tests": the check
  runs by itself after the steps. A small task is one or two steps. The worker gets only its
  step and stops once done_when holds. With 7 fine-grained steps the worker did everything in
  step 1 and re-checked it six times (22 tool calls, 21 min); with this, 7 tool calls, 38 s.
- Test W2 changes on a throwaway instance, not on production: a second container from the new
  image on another port with its own volume, a runner in an Alpine container sharing that
  container's network (`--network container:…`, so `http://127.0.0.1` is allowed) with only a
  test repo mounted, and a project from `kompanion-server import`. Fresh account each run, so
  defaults get tested too.
- (2026-10-04) Qwen3.5 9B still plans "open X and locate Y" steps when told not to, so the
  server drops look-only steps (`parse::look_only`: open, read, find, … and "run/verify the
  tests") unless nothing else is left. The worker gets the task description with every step and
  every fix: without it, it wrote `initials(first, last)` because it never saw the test it had
  to pass. A worker that runs out of tool calls is not a failure: the check and review decide
  (it had made the tests pass, then re-checked until the cap). Demo task, 3 runs in a row: one
  step, 5 approvals, done in round 1, 36–39 s.
- (2026-10-05, M6-03) A CLI path that needs no config or database must run before main loads
  them (`kompanion-server gpu-role` ran a migration on a host database otherwise). Live tests of
  privileged actions go through the same helper the server uses, with the socket path as an
  environment override, not through a second code path.
- (2026-10-05) Drafting logs go to `docs/qwen-log/<branch>.jsonl` (one file per branch): the
  shared docs/qwen-log.jsonl conflicted on almost every merge. Never `git add -A` a folder in a
  worktree: it committed the worktree's web/node_modules symlink into main (#29). Run tools
  from the main checkout's node_modules instead of symlinking.
- (2026-10-06) In a fresh worktree `npx tsc` finds no TypeScript, prints a "not the tsc command"
  banner and exits 0, so a tsc check passed a draft with 20 type errors. Link the main checkout's
  web/node_modules into the worktree first (gitignored, also as a symlink) and add files by name;
  the main checkout's tsc alone cannot resolve the worktree's imports.
- (2026-10-05) `tools/qwen/pipeline.py` takes the model from the worker role in kompanion.toml
  (KOMPANION_CONFIG, else the repo root, else the main checkout for worktrees). When you change
  the pipeline itself, run its jobs with `KOMPANION_CONFIG=<main checkout>/kompanion.toml` so a
  half-finished change cannot stop the job that finishes it.
- (2026-10-05) Mechanical code changes (wrap a call, rename, renumber, move a line) are cheaper and
  safer as a small script than as a model draft: `tools/refactor/supervise_sites.py` wraps a
  `tokio::spawn` body by matching braces. Give models the logic; give scripts the shapes.
- (2026-10-05) Name the task in every PR title: `[TEN-03] ...` (the end of the task id or the start of
  its title). The forge webhook then moves the task to in review, done or queued by itself
  (`docs/forge-webhook.md`).
- (2026-10-05) After a branch's work, add its cost line: `tools/qwen/summary.py <branch> --task <id>`
  (Coder tokens from the drafting log, Claude tokens from the session transcript, counts only).
  It shows when a task type is cheaper to hand off and when it is not.
- (2026-10-06) Splitting cards into layers (`tools/skills/split_layers.py`): tags use the block
  numbers from `split_layers.py list` (the title is block 1, so they are not the lesson numbers).
  A section heading is repeated in every layer that gets one of its items, so a private heading can
  land in `skills/general/`: run `privacy_check.py skills/general` and grep for setup words after
  every split.
- (2026-10-06) Literal code in a job spec (a whole test given in the prompt) is applied by the
  orchestrator: a patch job asked for a one-line change plus a literal test did the change and
  dropped the test.

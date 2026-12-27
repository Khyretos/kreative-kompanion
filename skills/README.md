# Skills (lessons per role)

Lessons belong to roles, not to models: whichever model fills a role reads that
role's skills. There are three places for them:

- `general/`: true for any project, any computer and any model. Every installation has these, and every task gets the
  ones that fit. No names of people, computers, projects or private services.
- the other folders here: how Kompanion itself is written, tested and released. Each of these cards has
  `repos: [kreative-kompanion]` in its header, so only a task in Kompanion's own project gets them.
- your own set-up's private cards, in a folder outside this repo (see Layers).

Inside each: `orchestrator/` (planning, prompts), `worker/<area>/` (how to write the work), `reviewer/` (what to check,
in order), `runner/` (running tools on computers), `shared/` (facts every role needs) and `_model-notes/<model>/`
(known slips of one model). `general/work-habits.md` goes to every role.

Each folder has a `SKILL.md`; lessons are numbered and dated, newest last.

## Cards: small topic files any model can load (2026-10-05)

These files grow with every review, so models get only what a job needs, and every model
(today's 9B, a 27B later) reads the same lessons.

- `<role>/SKILL.md` is the role's core: the rules every job in that role needs. New lessons on a
  topic that has a card go into that card, not the core (SK-01b split the web, rust and
  localization cores). A card in `worker/<area>/` is only given to that area's jobs.
- `<role>/<topic>.md` is a card: one topic, with a header for the loader:

  ```markdown
  ---
  name: shared/colour-themes
  description: One line: when this card helps.
  roles: [worker, reviewer]
  tags: [theme, css, contrast]
  paths: ["**/*.css"]        # files that make this card relevant (optional)
  effort: high              # optional: the level Auto picks for a task that uses this card (low, medium, high)
  models: [qwen3]            # only for _model-notes; leave out for general cards
  repos: [my-app]            # optional: only for tasks in a project whose repo, folder or own name (with dashes) is this
  ---
  ```

- `_model-notes/<family>/SKILL.md` holds only quirks of that model family (settings, speed, typical
  slips). A general rule never lives only there.
- Loading (SK-01): `tools/skills/load.py` gives every job `work-habits.md`, `shared/SKILL.md`, the role
  core, the cards the job names in `"skills"` and the model's notes (`MODEL_NOTES`, default `qwen3`),
  then the cards whose `paths` match the job's files or whose `tags` appear in the task, best match
  first, within `[skills] budget_tokens` in kompanion.toml (default 1500). Each drafting-log line
  lists the files a job got. `tools/skills/index.py` writes `skills/index.json`; with `--check`
  (in CI) it fails on a file without a header.
- Task runs (SK-02) use the same rules in the server (`server/src/skills.rs`, a port of load.py).
  The planner names an area per step (one of the `worker/<x>` folders with a SKILL.md); files the
  step names override it when they match another area core's `paths` globs. Each step's cards are
  listed in the plan note and stored with the run; the worker gets exactly those cards for that
  step, and the reviewer gets `reviewer/SKILL` plus every card the steps used. The server reads the
  folder from `KOMPANION_SKILLS` (default `/app/skills`, which the image contains) and the budget
  from `[skills] budget_tokens`, a number or a table per model name with an optional `default`.
- Edits on the Capabilities page go to the repos in `KOMPANION_SKILLS_REPO` and `KOMPANION_SKILLS_PRIVATE_REPO`, on the
  forge in `KOMPANION_FORGE_URL`. None of them has a default: until they are set, nothing is sent anywhere.
- After a review with findings, the reviewer drafts up to 3 lessons for the cards the steps used and
  proposes each in the project thread. Nothing becomes a rule until the user accepts it there (the
  text can be edited first) or dismisses it. Accepted lessons are appended to
  `<data>/skills/<card>.md` (next to the database, or `KOMPANION_SKILLS_DATA`), one line each with
  the date, and to `<data>/skills/lessons-learned.md`. The next run's worker and reviewer get them
  after that card's text. The skills folder in the image stays read-only.
- Every review finding: a lesson in the right card or core, and a row in
  `docs/lessons-learned.md` (in this repo).

## Layers (SK-03, 2026-10-06)

`tools/skills/load.py` merges three layers, later ones win:

1. general: `skills/general/` (the public `kompas-skills` library, no setup facts);
2. Kompanion: the rest of `skills/` (Kompanion's own coding lessons);
3. private: `$KOMPANION_SKILLS_LOCAL` (default `/skills-local`, read-only mount of the setup's own repo).

Layer 2 only counts for a task in Kompanion's own project: the project's git address or its folder ends in
`kreative-kompanion`. `tools/skills/load.py` counts it always, because it drafts for Kompanion.

A card with the same path in a later layer replaces the earlier one. A card with `overrides: <name>`
in its header replaces that card's body; `extends: <name>` adds its body after it. When an update removes the
card that a private card names, the private card stays, as a card of its own. Before anything
goes into `skills/general/`, `tools/skills/privacy_check.py skills/general` must pass (no IPs, home
paths, emails, or host names from the private layer's `deny-hosts.txt`). `tools/ships/check.py` looks at everything
an installation gets, not only at the cards.

Since SK-03c (2026-10-06) the cards are split: general lessons in `skills/general/`, Kompanion's own in
the rest of `skills/` (`extends:` cards where a card has parts in both), and the setup's private lessons
in a repo of its own, mounted at `/skills-local` (`KOMPANION_SKILLS_LOCAL_DIR` in `.env`;
host tools read `[skills] local` in `kompanion.toml`). `tools/skills/split_layers.py` did the split from
reviewed tags; new lessons go straight into the right layer.

Since SK-03 part 4 (2026-10-06) `skills/general/` is a git subtree of the public `kompas-skills` repo
(squashed). Change general cards in `kompas-skills` and bring them in with
`git subtree pull --prefix skills/general <kompas-skills url> main --squash`, or edit them here and send
them back with `git subtree push --prefix skills/general <kompas-skills url> <branch>`. The loaders read
only `.md` files and skip `README.md`, so the library's README, LICENSE, `tools/` and `.forgejo/` are ignored.

# machine-stats-500: error 500 on runner reports (Coder OVMS)

- Jobs `jobs.json` (4 patch jobs), fix rounds `jobs-try2.json` and `jobs-try3.json`, text check `check.py`,
  log `docs/qwen-log/machine-stats-500.jsonl`.
- Three jobs were right on the first try (knowledge query, database options, GPU samples); Claude only
  moved a function and wrote doc comments.
- `ms500-last-seen` (one function, `report`) failed three times; its result after the second is `wrong-hoststats.patch`:
  `old.map()` before `old.as_ref()`, a lost closing brace, `lock().await` on a std Mutex, and the old
  `seen_saved` not carried over. The third answer invented code and did not apply. Claude finished it.
- The check only looked for text, so it passed all three broken drafts. See lesson 400.

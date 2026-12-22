"""Text checks for the machine-stats-500 drafts: cheap enough to run next to the model.
Compiling and the behaviour tests happen afterwards (cargo nextest)."""

import difflib
import re
import subprocess
import sys

FILES = {
    "knowledge": "server/src/knowledge.rs",
    "main": "server/src/main.rs",
    "gpus": "server/src/gpus/mod.rs",
    "hoststats": "server/src/hoststats.rs",
}
WANT = {
    "knowledge": [
        r"FROM knowledge_vec_rowids v WHERE v\.rowid = k\.id\) ORDER BY k\.id LIMIT \?"
    ],
    "main": [
        r"fn db_options\(",
        r"SqliteSynchronous::Normal",
        r"connect_with\(db_options\(&config\.database\)\?\)",
        r"use sqlx::sqlite::\{[^}]*SqliteSynchronous",
        r"\.with_context\(\|\| format!\(\"opening",
    ],
    "gpus": [
        r"async fn store\(db: &sqlx::SqlitePool",
        r"db\.begin\(\)",
        r"\.execute\(&mut \*tx\)",
        r"tx\.commit\(\)",
        r"async fn prune\(db",
        r"store\(&s\.db, &now\)",
        r"prune\(&s\.db\)",
        r"const PRUNE_EVERY",
    ],
    "hoststats": [
        r"const SEEN_EVERY",
        r"seen_saved: Option<Instant>",
        r"fn seen_due\(",
        r"async fn save_seen\(",
        r"save_seen\(&s\.db, &id, version\.as_deref\(\)\)\.await",
    ],
}
NOT = {
    "gpus": [r"(?s)async fn store.{0,900}DELETE.{0,900}async fn prune"],
    "hoststats": [r"(?s)UPDATE machines SET last_seen.*UPDATE machines SET last_seen"],
}
MAX = {"knowledge": 6, "main": 30, "gpus": 60, "hoststats": 85}
key = sys.argv[1]
path = FILES[key]
text = open(path).read()
bad = [f"missing: {p}" for p in WANT[key] if not re.search(p, text)]
bad += [f"must not be there: {p}" for p in NOT.get(key, []) if re.search(p, text)]
base = subprocess.run(
    ["git", "show", f"HEAD:{path}"], capture_output=True, text=True
).stdout
if base:
    n = sum(
        1
        for d in difflib.unified_diff(base.splitlines(), text.splitlines(), n=0)
        if d[:1] in "+-" and d[:3] not in ("+++", "---")
    )
    if n > MAX[key]:
        bad.append(
            f"{n} changed lines, at most {MAX[key]} expected: change only what was asked"
        )
for b in bad:
    print(f"error: {path}: {b}")
sys.exit(bool(bad))

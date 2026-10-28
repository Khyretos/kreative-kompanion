"""RVW-01: act on PR-Agent's review findings before a merge (drafted by Coder, fixed by Claude).

PR-Agent keeps its open "Recommended focus areas" as JSON in a hidden block of its
"PR Reviewer Guide" comment. This compares them to the ledger
docs/review-findings/pr-<n>.json and gates the merge.

  review_findings.py <pr> --triage       Coder gives each new finding a verdict (bug / false_positive)
  (Claude reads each verdict, corrects it, sets "checked": true)
  review_findings.py <pr> --jobs j.json  pipeline patch jobs for the checked bugs (Claude adds the checks)
  (after the fix commit Claude sets "fixed": "<sha>" and pushes; PR-Agent reviews the push)
  review_findings.py <pr>                the gate: exit 0 all handled, 1 blocked, 2 review pending

The repo owner can answer on the PR with 'accept' (every proposed verdict), 'accept <id>' or
'<id> bug' / '<id> false positive'.
"""

import argparse
import importlib.util
import json
import os
import re
import sys
import urllib.request

# REVIEW_REPO: a checkout of the PR head (CI-MERGE runs main's script against it).
REPO = os.environ.get("REVIEW_REPO") or os.path.dirname(
    os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
)

# Findings on generated drafting logs and on the stored wrong drafts of lessons are never about the change itself.
IGNORED_PATHS = ("docs/qwen-log/", "docs/qwen-situations/")

# Import pipeline only inside the triage function to avoid config needs for tests.
# pylint: disable=import-outside-toplevel


def apply_owner_comments(ledger, comments, owner):
    """Apply owner's verdicts from comments.

    For each comment in order whose user.login equals owner, parse and record
    verdicts so the owner's comment counts as checked.
    """
    spec = importlib.util.spec_from_file_location(
        "owner_decision", os.path.join(REPO, "tools", "owner_decision.py")
    )
    od = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(od)

    for c in comments:
        if c.get("user", {}).get("login") != owner:
            continue
        verdicts = od.parse_verdicts(c["body"], ledger)
        if verdicts:
            od.record_verdicts(ledger, verdicts, owner)


JSONFMT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "jsonfmt.py")


def prettier_json(data):
    """JSON text in Prettier's layout (tools/jsonfmt.py), so the lint job's check passes."""
    spec = importlib.util.spec_from_file_location("jsonfmt", JSONFMT)
    jsonfmt = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(jsonfmt)
    return jsonfmt.dumps(json.loads(json.dumps(data, sort_keys=True)))


def state_from_body(body: str):
    """Parse the hidden JSON block from a PR-Agent comment body.

    Returns the dict if the marker "<!-- pr-agent-review-state:v1\n" + JSON + "\n-->"
    is found, otherwise None.
    """
    pattern = r"<!-- pr-agent-review-state:v1\n(.*?)\n-->"
    match = re.search(pattern, body, re.S)
    if not match:
        return None
    try:
        return json.loads(match.group(1))
    except json.JSONDecodeError:
        return None


def open_findings(state: dict):
    """Return the list of findings with state 'ACTIVE', in order."""
    return [f for f in state.get("findings", []) if f.get("state") == "ACTIVE"]


# What PR-Agent leaves out of a review, copied from its is_valid_file (pr_agent/algo/utils.py, language_extensions.toml
# bad_extensions.default) and ignore.toml (vendor/**). A PR that changes only such files gives it nothing to review: it logs
# "Empty diff" and writes no comment, so the gate would wait for a review that can never come.
SKIPPED_NAMES = {
    "package-lock.json",
    "yarn.lock",
    "pnpm-lock.yaml",
    "composer.lock",
    "Gemfile.lock",
    "poetry.lock",
    "go.sum",
    ".terraform.lock.hcl",
    "uv.lock",
    "Cargo.lock",
    "Pipfile.lock",
    "mix.lock",
    "pubspec.lock",
    "bun.lockb",
}
SKIPPED_SUFFIXES = (".min.js", ".min.css", ".js.map", ".ts.map", ".css.map")
SKIPPED_EXTENSIONS = {
    "app",
    "bin",
    "bmp",
    "bz2",
    "class",
    "csv",
    "dat",
    "db",
    "dll",
    "dylib",
    "egg",
    "eot",
    "exe",
    "gif",
    "gitignore",
    "glif",
    "gradle",
    "gz",
    "ico",
    "jar",
    "jpeg",
    "jpg",
    "lo",
    "lock",
    "log",
    "mp3",
    "mp4",
    "nar",
    "o",
    "ogg",
    "otf",
    "p",
    "pdf",
    "png",
    "pickle",
    "pkl",
    "pyc",
    "pyd",
    "pyo",
    "rkt",
    "so",
    "ss",
    "svg",
    "tar",
    "tgz",
    "tsv",
    "ttf",
    "war",
    "webm",
    "woff",
    "woff2",
    "xz",
    "zip",
    "zst",
    "snap",
    "lockb",
}


def pr_agent_skips(filename: str) -> bool:
    """True when PR-Agent leaves this file out of a review."""
    path = filename.replace("\\", "/")
    return (
        path.split("/")[-1] in SKIPPED_NAMES
        or path.endswith(SKIPPED_SUFFIXES)
        or path.split(".")[-1].lower() in SKIPPED_EXTENSIONS
        or path.startswith("vendor/")
    )


def nothing_to_review(files: list) -> bool:
    """True when the PR changes files and PR-Agent leaves out every one of them (a bare lockfile bump, for one)."""
    names = [f.get("filename") or "" for f in files]
    return bool(names) and all(pr_agent_skips(n) for n in names)


def changed_files(
    base_url: str, owner: str, repo: str, pr_num: int, headers: dict
) -> list:
    """The PR's changed files (all pages); an empty list when they cannot be read, so the gate then keeps waiting."""
    files: list = []
    try:
        for page in range(1, 41):
            got = get_json(
                f"{base_url}/repos/{owner}/{repo}/pulls/{pr_num}/files?limit=50&page={page}",
                headers,
            )
            files += got
            if len(got) < 50:
                return files
    except (OSError, ValueError):
        pass
    return []  # unreadable, or more than 2000 files: not "nothing to review"


def clean_review(comments: list, head_date: str) -> bool:
    import datetime

    def parse(x: str) -> datetime.datetime:
        return datetime.datetime.fromisoformat(x.replace("Z", "+00:00"))

    reviews = [c for c in comments if "<!-- pr-agent:review" in c.get("body", "")]
    if not reviews:
        return False

    # PR-Agent edits its review comment in place for a new head, so updated_at is the review time.
    def when(c):
        return parse(c.get("updated_at") or c["created_at"])

    newest = max(reviews, key=when)
    if "<!-- pr-agent-review-state:v1" in newest["body"]:
        return False
    if "No major issues detected" not in newest["body"]:
        return False
    return when(newest) >= parse(head_date)


def title(finding: dict) -> str:
    """Extract the title from a finding's body.

    The first line should be "**Title**". Falls back to the stripped first line.
    """
    body = finding.get("body", "")
    lines = body.split("\n")
    if not lines:
        return ""
    first_line = lines[0]
    # Try to extract text between ** and **
    match = re.match(r"\*\*(.+?)\*\*", first_line)
    if match:
        return match.group(1)
    return first_line.strip()


def repeat_of(finding: dict, ledger: dict):
    """Id of a checked false positive with the same title on the same file, else None.

    Every push reviews again and the model words the same point anew (new id), so the gate
    and --triage both treat such a repeat as already handled.
    """
    return next(
        (
            k
            for k, e in ledger.items()
            if e.get("checked")
            and e.get("verdict") == "false_positive"
            and e.get("title") == title(finding)
            and e.get("path") == finding.get("path")
        ),
        None,
    )


def blocking(findings: list, ledger: dict) -> list:
    """Return a list of (finding_id, why) for each non-cleared finding.

    Findings in IGNORED_PATHS never block. A finding is cleared if:
      - verdict is "false_positive" and checked is True, OR
      - verdict is "bug", checked is True and fixed is set (non-empty).
    """
    results = []
    for f in findings:
        fid = f["finding_id"]
        if f.get("path", "").startswith(IGNORED_PATHS):
            continue
        entry = ledger.get(fid)
        if entry is None:
            if repeat_of(f, ledger) is None:
                results.append((fid, "not triaged"))
            continue

        checked = entry.get("checked", False)
        verdict = entry.get("verdict")
        fixed = entry.get("fixed", "")

        if verdict == "false_positive" and checked:
            continue
        if entry.get("checked") is not True:
            results.append((fid, "verdict not checked by Claude"))
        elif verdict == "bug" and not fixed:
            results.append((fid, "bug not fixed yet"))

    return results


def parse_verdict(text: str) -> dict:
    """Parse the first {...} JSON object from text into {"verdict", "reason"}.

    Raises ValueError if no JSON object is found or verdict is invalid.
    """
    match = re.search(r"\{.*?\}", text, re.S)
    if not match:
        raise ValueError("No JSON object found")
    try:
        obj = json.loads(match.group())
    except json.JSONDecodeError:
        raise ValueError("Invalid JSON object")

    if "verdict" not in obj:
        raise ValueError("Missing verdict key")

    verdict = obj["verdict"]
    if verdict not in ("bug", "false_positive"):
        raise ValueError(f"Invalid verdict: {verdict}")

    reason = obj.get("reason", "")
    return {"verdict": verdict, "reason": reason}


def excerpt(path: str, start: int, end: int, radius: int = 40, cap: int = 400) -> str:
    """Return a numbered excerpt of a file.

    Lines are formatted as "<n>: <line>" (1-based).
    If start/end are None, returns the first `cap` lines.
    If the file does not exist, returns exactly "(file not in this checkout)".
    """
    full_path = path
    if not os.path.isfile(full_path):
        return "(file not in this checkout)"

    try:
        with open(full_path, "r", encoding="utf-8") as f:
            lines = f.readlines()
    except Exception:
        return "(file not in this checkout)"

    if start is None and end is None:
        limit = min(cap, len(lines))
        return "".join(f"{i + 1}: {lines[i]}" for i in range(limit))

    start_idx = max(0, start - radius - 1)
    end_idx = min(len(lines), end + radius)

    result_lines = []
    for i in range(start_idx, end_idx):
        line_content = lines[i]
        # Strip trailing newline but keep internal newlines if any
        line_content = line_content.rstrip("\n\r")
        result_lines.append(f"{i + 1}: {line_content}")

    return "\n".join(result_lines) + "\n"


def locate(path: str, body: str):
    """The first line (1-based) of the file that holds a `name` the finding quotes, else None.
    Findings without line numbers would otherwise show only the top of a long file."""
    # Longest first: `overseer-interject` says more than `answer`.
    names = sorted(
        set(re.findall(r"[`\"']([A-Za-z_][A-Za-z0-9_-]{2,})[`\"']", body)),
        key=len,
        reverse=True,
    )
    try:
        lines = open(path, encoding="utf-8").read().splitlines()
    except OSError:
        return None
    for name in names:
        for i, line in enumerate(lines):
            if re.search(r"\b" + re.escape(name) + r"\b", line):
                return i + 1
    return None


def role_for(path: str) -> str:
    """Determine the worker role for a file path."""
    ext = os.path.splitext(path)[1].lower()
    if ext == ".rs":
        return "worker/rust"
    if ext in (".ts", ".tsx", ".js", ".css", ".html"):
        return "worker/web"
    return "worker"


def fix_jobs(findings: list, ledger: dict) -> list:
    """Generate pipeline jobs for unchecked, unfixed bugs.

    Only includes findings where:
      - verdict is "bug"
      - checked is True
      - fixed is empty/missing
    """
    jobs = []
    for f in findings:
        fid = f["finding_id"]
        entry = ledger.get(fid)
        if not entry:
            continue
        if entry.get("verdict") != "bug":
            continue
        if not entry.get("checked", False):
            continue
        if entry.get("fixed"):
            continue

        path = f["path"]
        prompt_parts = [
            f"Fix issue: {title(f)}",
            f"Body: {f['body']}",
            f"Claude's reason: {entry.get('reason', '')}",
            f"Lines:\n{excerpt(os.path.join(REPO, path), f.get('line_start'), f.get('line_end'))}",
            "Fix only this problem, change nothing else.",
        ]
        jobs.append(
            {
                "name": f"fix-{fid}",
                "role": role_for(path),
                "mode": "patch",
                "prompt": "\n".join(prompt_parts),
                "context": [path],
                "out": path,
                "check": "",
            }
        )
    return jobs


def triage(pr: dict, findings: list, ledger: dict, repo_root: str):
    """Triage new findings by asking the model for a verdict."""
    # Import pipeline here to avoid needing config for unit tests.
    import pipeline

    new_findings = [f for f in findings if f["finding_id"] not in ledger]

    for f in new_findings:
        fid = f["finding_id"]
        # Every push reviews again and the model words the same point anew (new id): a
        # repeat of a checked false positive on the same file keeps that verdict.
        same = repeat_of(f, ledger)
        if same:
            ledger[fid] = dict(ledger[same], by=f"repeat of {same}")
            print(f"{fid} false_positive: {title(f)} ({f['path']}) - repeat of {same}")
            continue
        path = f["path"]
        line_start = f.get("line_start")
        line_end = f.get("line_end")

        full = os.path.join(repo_root, path)
        if line_start is None:
            line_start = line_end = locate(full, f.get("body", ""))
        excerpt_text = excerpt(full, line_start, line_end)

        system = 'You triage code review findings. Answer only with JSON: {"verdict": "bug" or "false_positive", "reason": "one sentence"}. A bug is a real defect in the code shown that a test could show. Vague advice, style, missing logging, things already handled in the code shown, and claims about code not shown are false_positive.'
        user = f"Finding:\n{f['body']}\n\nPath: {path}\nCode:\n{excerpt_text}"

        verdict_entry = None
        for attempt in range(2):
            try:
                text, secs, tokens = pipeline.ask(system, user, max_tokens=512)
                verdict_entry = parse_verdict(text)
                break
            except Exception:
                if attempt == 0:
                    continue
                # Retry failed; record default verdict
                verdict_entry = {
                    "verdict": "bug",
                    "reason": "unparsed model answer, Claude decides",
                }

        entry = {
            "title": title(f),
            "path": path,
            "verdict": verdict_entry["verdict"],
            "reason": verdict_entry["reason"],
            "by": "coder",
            "checked": False,
            "fixed": "",
        }
        ledger[fid] = entry

        print(
            f"{fid} {entry['verdict']}: {entry['title']} ({entry['path']}) - {entry['reason']}"
        )


def main():
    parser = argparse.ArgumentParser(description="Act on PR-Agent review findings.")
    parser.add_argument("pr", type=int, help="PR number")
    parser.add_argument(
        "--repo", default="khyretos/kreative-kompanion", help="Owner/repo"
    )
    parser.add_argument(
        "--triage", action="store_true", help="Run triage and update ledger"
    )
    parser.add_argument("--jobs", help="Write fix jobs as JSON to this path")
    parser.add_argument(
        "--allow-stale",
        action="store_true",
        help="Use the last review even when it is for an older commit (a push review that failed)",
    )
    args = parser.parse_args()

    # Kees's Forgejo by default; FORGEJO_API and PR_AGENT_ENV point it at another setup.
    base_url = os.environ.get(
        "FORGEJO_API", "https://git.kreative-kompas.com/api/v1"
    ).rstrip("/")
    env_file = os.environ.get(
        "PR_AGENT_ENV", "/home/khyretos/Docker/Services/pr-agent/.env"
    )

    # Read token
    token = os.environ.get("FORGEJO_TOKEN")
    if not token and os.path.exists(env_file):
        with open(env_file, "r", encoding="utf-8") as f:
            for line in f:
                line = line.strip()
                if line.startswith("GITEA__PERSONAL_ACCESS_TOKEN="):
                    token = line.split("=", 1)[1].strip("\"'")
                    break

    if not token:
        print("Error: GITEA__PERSONAL_ACCESS_TOKEN not found", file=sys.stderr)
        sys.exit(1)

    headers = {"Authorization": f"token {token}"}

    owner, repo = args.repo.split("/")
    pr_num = args.pr

    head_sha = get_json(f"{base_url}/repos/{owner}/{repo}/pulls/{pr_num}", headers)[
        "head"
    ]["sha"]
    comments_data = get_json(
        f"{base_url}/repos/{owner}/{repo}/issues/{pr_num}/comments?limit=50", headers
    )

    # The newest PR-Agent review comment
    state = None
    for c in reversed(comments_data):
        if "<!-- pr-agent-review-state:v1" in c.get("body", ""):
            state = state_from_body(c["body"])
            if state:
                break

    if not state:
        # A review without findings carries no state block, only "No major issues detected".
        head = get_json(
            f"{base_url}/repos/{owner}/{repo}/git/commits/{head_sha}", headers
        )
        if clean_review(comments_data, head["commit"]["committer"]["date"]):
            print("review findings: PR-Agent found no issues for the head")
            sys.exit(0)
        if nothing_to_review(changed_files(base_url, owner, repo, pr_num, headers)):
            print(
                "review findings: every changed file is one PR-Agent leaves out (a lockfile, a binary), nothing to review"
            )
            sys.exit(0)
        print("review pending: no PR-Agent review yet")
        sys.exit(2)

    last_run = state.get("last_run", {})
    if (
        last_run.get("head_sha") != head_sha
        and not args.allow_stale
        and not ledger_only(last_run.get("head_sha", ""), head_sha)
    ):
        old_sha = last_run.get("head_sha", "")[:7]
        new_sha = head_sha[:7]
        print(f"review pending: last review is for {old_sha}, head is {new_sha}")
        sys.exit(2)

    # Load ledger
    repo_root = REPO
    ledger_path = os.path.join(
        repo_root, "docs", "review-findings", f"pr-{pr_num}.json"
    )
    ledger = {}
    if os.path.exists(ledger_path):
        with open(ledger_path, "r", encoding="utf-8") as f:
            ledger = json.load(f)

    # Get repo owner and apply their comments (only in memory)
    owner_info = get_json(f"{base_url}/repos/{owner}/{repo}", headers)
    owner_login = owner_info["owner"]["login"]
    apply_owner_comments(ledger, comments_data, owner_login)

    findings = open_findings(state)

    if args.triage:
        triage({"number": pr_num}, findings, ledger, repo_root)
        os.makedirs(os.path.dirname(ledger_path), exist_ok=True)
        with open(ledger_path, "w", encoding="utf-8") as f:
            f.write(prettier_json(ledger))

    if args.jobs:
        jobs = fix_jobs(findings, ledger)
        with open(args.jobs, "w", encoding="utf-8") as f:
            json.dump(jobs, f, indent=2)

    # Gate check
    blocking_list = blocking(findings, ledger)
    if blocking_list:
        by_id = {f["finding_id"]: f for f in findings}
        for fid, why in blocking_list:
            print(
                f"BLOCK {fid} {why}: {title(by_id[fid])} ({by_id[fid].get('path', '?')})"
            )
        sys.exit(1)

    print(f"review findings: all {len(findings)} open findings handled")
    sys.exit(0)


def ledger_only(reviewed: str, head: str) -> bool:
    """True when the commits after the reviewed one only touch the ledger or the drafting log:
    such a push needs no new review (otherwise every ledger commit waits for one more).
    """
    import subprocess

    r = subprocess.run(
        ["git", "-C", REPO, "diff", "--name-only", reviewed, head],
        capture_output=True,
        text=True,
    )
    files = r.stdout.split()
    return (
        r.returncode == 0
        and bool(files)
        and all(
            f.startswith(("docs/review-findings/", "docs/qwen-log/")) for f in files
        )
    )


def get_json(url: str, headers: dict):
    """GET a Forgejo API URL and decode the JSON answer."""
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.load(resp)


if __name__ == "__main__":
    main()

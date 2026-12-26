"""When a heavy check runs, and what the merge robot makes of it. Run: python3 -m unittest tools/test_checks_once.py"""

import os
import re
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
WHEN = os.path.join(HERE, "fresh_install_when.sh")
FLOWS = os.path.join(HERE, "..", ".forgejo", "workflows")


def robot_may_merge(draft, statuses):
    """The rule of the merge robot: no draft, and nothing on the newest commit that failed or still runs.
    A skipped check counts as fine there."""
    return not draft and all(
        s in ("success", "skipped", "warning") for s in statuses.values()
    )


class Repo:
    def __init__(self, folder):
        self.folder = folder
        self.git("init", "-q", "-b", "main")
        self.commit("server/a.rs", "one")
        self.git("checkout", "-q", "-b", "work")

    def git(self, *args):
        who = ["-c", "user.name=T", "-c", "user.email=t@example.com"]
        return subprocess.run(
            ["git", *who, *args],
            cwd=self.folder,
            check=True,
            capture_output=True,
            text=True,
        ).stdout

    def commit(self, name, text):
        path = os.path.join(self.folder, name)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w") as f:
            f.write(text)
        self.git("add", "-A")
        self.git("commit", "-q", "-m", name)

    def main_goes_on(self, name):
        self.git("checkout", "-q", "main")
        self.commit(name, "from main")
        self.git("checkout", "-q", "work")
        self.git("merge", "-q", "--no-edit", "main")

    def ask(
        self,
        draft="false",
        title="A change",
        event="pull_request",
        main="main",
        done="",
    ):
        env = {
            **os.environ,
            "EVENT": event,
            "DRAFT": draft,
            "TITLE": title,
            "DONE": done,
        }
        r = subprocess.run(
            ["sh", WHEN, main, "server", "web"],
            cwd=self.folder,
            env=env,
            capture_output=True,
            text=True,
        )
        return r.stdout.strip() if r.returncode == 0 else "failed"


class ChecksOnce(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.repo = Repo(tmp.name)

    def test_builds_once_when_the_draft_mark_goes(self):
        self.repo.commit("server/a.rs", "two")
        for title in (
            "WIP: a change",
            "wip: a",
            "[WIP] a",
            "Draft: a",
            "[draft] a",
            "  wip: a",
        ):
            self.assertEqual(self.repo.ask(title=title), "failed", title)
        self.assertEqual(self.repo.ask(draft="true"), "failed")
        self.assertEqual(self.repo.ask(), "build")
        self.assertEqual(self.repo.ask(title="Wipe the old files"), "build")

    def test_a_new_description_builds_nothing_twice(self):
        self.repo.commit("server/a.rs", "two")
        self.assertEqual(self.repo.ask(done="true"), "nothing")
        for done in ("false", "", "null"):
            self.assertEqual(self.repo.ask(done=done), "build")
            self.assertEqual(self.repo.ask(draft="true", done=done), "failed")

    def test_main_always_builds(self):
        self.assertEqual(self.repo.ask(event="push", title="", done="true"), "build")
        self.assertEqual(self.repo.ask(event="push", title=""), "build")

    def test_the_whole_pull_request_counts_and_not_one_push(self):
        self.repo.commit("docs/a.md", "text")
        self.assertEqual(self.repo.ask(), "nothing")
        self.repo.main_goes_on("server/b.rs")
        self.assertEqual(
            self.repo.ask(), "nothing", "what main brought was checked on main"
        )
        self.repo.commit("web/a.ts", "x")
        self.repo.commit("docs/a.md", "more text")
        self.assertEqual(
            self.repo.ask(),
            "build",
            "the last push left the paths alone, the pull request did not",
        )

    def test_not_being_able_to_tell_means_it_runs(self):
        self.assertEqual(self.repo.ask(main="no-such-branch"), "build")

    def test_the_robot_cannot_merge_before_it_has_run(self):
        """From a draft to a merge, with everything else green."""
        self.repo.commit("server/a.rs", "two")
        rest, check = {"build / server": "success"}, "fresh-install / fresh-install"
        as_draft = {"failed": "failure"}[self.repo.ask(draft="true", title="WIP: a")]
        self.assertFalse(robot_may_merge(True, {**rest, check: as_draft}))
        # The mark is gone, and the new run has not told anything yet: the old answer still stands.
        self.assertFalse(robot_may_merge(False, {**rest, check: as_draft}))
        self.assertEqual(self.repo.ask(title="a"), "build")
        self.assertFalse(robot_may_merge(False, {**rest, check: "pending"}))
        self.assertFalse(robot_may_merge(False, {**rest, check: "failure"}))
        self.assertTrue(robot_may_merge(False, {**rest, check: "success"}))
        # Why the job is not skipped on a draft:
        self.assertTrue(robot_may_merge(False, {**rest, check: "skipped"}))

    def test_the_workflow_asks_every_time(self):
        with open(os.path.join(FLOWS, "fresh-install.yml")) as f:
            flow = f.read()
        asked = flow[flow.index("  pull_request:") : flow.index("\njobs:")]
        self.assertIn("types: [opened, reopened, synchronize, edited]", asked)
        self.assertNotIn("\n    paths:", asked)
        self.assertIsNone(
            re.search(r"^\s+(- )?if:", flow, re.M), "a skipped job lets the robot merge"
        )
        self.assertLess(
            flow.index("fresh_install_when.sh origin/main"), flow.index("docker build")
        )
        self.assertLess(
            flow.index("--unset http.extraHeader"), flow.index("docker build")
        )


if __name__ == "__main__":
    unittest.main()

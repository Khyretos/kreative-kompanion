"""Tests for tools/integration_gate.py (KG-09). Run: python3 -m unittest tools/test_integration_gate.py"""

import contextlib
import io
import json
import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import integration_gate as g  # noqa: E402


def git(cwd, *a):
    return subprocess.run(
        ["git", *a], cwd=cwd, check=True, capture_output=True, text=True
    ).stdout.strip()


def make_repo(tmp):
    git(tmp, "init", "-q", "-b", "main")
    git(tmp, "config", "user.email", "t@t")
    git(tmp, "config", "user.name", "t")
    with open(os.path.join(tmp, "ok"), "w") as f:
        f.write("1")
    git(tmp, "add", "-A")
    git(tmp, "commit", "-qm", "base")
    git(tmp, "tag", "gate-ok")


def merge_commit(tmp, n, title):
    git(tmp, "checkout", "-q", "-b", f"b{n}")
    with open(os.path.join(tmp, f"f{n}"), "w") as f:
        f.write(str(n))
    git(tmp, "add", "-A")
    git(tmp, "commit", "-qm", f"work {n}")
    git(tmp, "checkout", "-q", "main")
    git(
        tmp,
        "merge",
        "--no-ff",
        "-qm",
        f"Merge pull request '{title}' (#{n}) from b{n} into main",
        f"b{n}",
    )


class Gate(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.TemporaryDirectory()
        self.tmp = self.d.name
        make_repo(self.tmp)

    def tearDown(self):
        self.d.cleanup()

    def test_counts_merges_since_the_last_good_gate(self):
        self.assertEqual(g.merges_since(self.tmp, "gate-ok"), [])
        merge_commit(self.tmp, 1, "[A-1] one")
        merge_commit(self.tmp, 2, "[A-2] two")
        m = g.merges_since(self.tmp, "gate-ok")
        self.assertEqual([x["pr"] for x in m], ["1", "2"])
        self.assertEqual(m[0]["title"], "[A-1] one")

    def test_waits_for_n_merges(self):
        merge_commit(self.tmp, 1, "[A-1] one")
        self.assertFalse(g.due(self.tmp, "gate-ok", 3))
        merge_commit(self.tmp, 2, "[A-2] two")
        merge_commit(self.tmp, 3, "[A-3] three")
        self.assertTrue(g.due(self.tmp, "gate-ok", 3))

    def test_passing_checks_move_the_tag_and_make_no_task(self):
        merge_commit(self.tmp, 1, "[A-1] one")
        cfg = {
            "every": 1,
            "checks": [
                {"name": "build", "cmd": "true"},
                {"name": "tests", "cmd": "echo 'tests: 12 passed'"},
            ],
        }
        out = g.run_gate(self.tmp, cfg, "gate-ok", baseline={"tests": 12})
        self.assertTrue(out["ok"])
        self.assertIsNone(out["task"])
        self.assertEqual(
            git(self.tmp, "rev-parse", "gate-ok"), git(self.tmp, "rev-parse", "HEAD")
        )

    def test_a_broken_merge_becomes_a_task_with_the_commit_range(self):
        merge_commit(self.tmp, 1, "[A-1] one")
        merge_commit(self.tmp, 2, "[A-2] breaks the build")
        head = git(self.tmp, "rev-parse", "--short", "HEAD")
        base = git(self.tmp, "rev-parse", "--short", "gate-ok")
        cfg = {
            "every": 1,
            "project": "kreative-kompanion",
            "checks": [{"name": "build", "cmd": "echo boom >&2; exit 3"}],
        }
        out = g.run_gate(self.tmp, cfg, "gate-ok", baseline={})
        self.assertFalse(out["ok"])
        t = out["task"]
        self.assertIn("Integration gate failed: build", t["title"])
        self.assertIn(f"{base}..{head}", t["description"])
        self.assertIn("[A-2] breaks the build", t["description"])
        self.assertIn("boom", t["description"])
        # the tag stays on the last good commit
        self.assertEqual(git(self.tmp, "rev-parse", "--short", "gate-ok"), base)

    def test_a_drop_below_the_baseline_fails(self):
        merge_commit(self.tmp, 1, "[A-1] one")
        cfg = {
            "every": 1,
            "checks": [{"name": "tests", "cmd": "echo 'tests: 10 passed'"}],
        }
        out = g.run_gate(self.tmp, cfg, "gate-ok", baseline={"tests": 12})
        self.assertFalse(out["ok"])
        self.assertIn("10 < baseline 12", out["task"]["description"])

    def test_the_task_is_an_import_file_for_kompanion(self):
        t = {"title": "Integration gate failed: build", "description": "x"}
        f = g.import_file(t, "kreative-kompanion", "2026-10-12")
        p = f["projects"][0]
        self.assertEqual(p["name"], "kreative-kompanion")
        self.assertEqual(p["tasks"][0]["state"], "queued")
        self.assertTrue(p["tasks"][0]["id"].startswith("gate-"))
        json.dumps(f)

    def test_long_output_is_cut(self):
        self.assertLessEqual(len(g.tail("x\n" * 5000)), 1500)

    def test_a_long_output_names_the_failed_tests_first(self):
        noise = "warning: unused\n" * 500
        for line, name in [
            ("test tasks::tests::a_b ... FAILED", "tasks::tests::a_b"),
            (
                "        FAIL [   2.920s] (467/839) srv::bin/srv a::b",
                "srv::bin/srv a::b",
            ),
            ("        FAIL [   2.920s] srv a::b", "srv a::b"),
            ("FAIL: test_x (t.T.test_x)", "test_x (t.T.test_x)"),
        ]:
            out = g.tail(f"test ok_one ... ok\n{line}\n{line}\n{noise}")
            self.assertTrue(
                out.startswith(f"Failed tests:\n- {name}\n...\n"), out[:200]
            )
            self.assertLessEqual(len(out), 1500)
        many = "".join(f"test a::t{i} ... FAILED\n" for i in range(9))
        self.assertIn("- and 4 more\n", g.tail(many + noise))


class ConfiguredChecks(unittest.TestCase):
    """The checks in .forgejo/integration-gate.json must carry a real exit code (2026-10-12: `| tail` hid it)."""

    def test_no_check_hides_its_exit_code(self):
        root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        with open(os.path.join(root, ".forgejo", "integration-gate.json")) as f:
            checks = json.load(f)["checks"]
        self.assertTrue(checks)
        for c in checks:
            self.assertNotIn("|", c["cmd"], c["name"])

    def test_web_check_installs_its_dependencies(self):
        root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        with open(os.path.join(root, ".forgejo", "integration-gate.json")) as f:
            web = [c for c in json.load(f)["checks"] if c["name"] == "web"][0]
        self.assertIn("npm ci", web["cmd"])

    def test_tools_check_runs_every_test_in_a_container_with_its_dependencies(self):
        root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        with open(os.path.join(root, ".forgejo", "integration-gate.json")) as f:
            cmd = [c for c in json.load(f)["checks"] if c["name"] == "tools"][0]["cmd"]
        self.assertEqual(cmd, "sh tools/gate-tools.sh")
        path = os.path.join(root, "tools", "gate-tools.sh")
        with open(path) as f:
            script = f.read()
        # the runner image has no Pillow, numpy, OpenCV or ffmpeg: the script installs them and runs every test
        for word in (
            "docker run",
            "ffmpeg",
            "python3-pil",
            "python3-numpy",
            "python3-opencv",
            "pillow>=10.1",
            "unittest discover -s tools",
        ):
            self.assertIn(word, script)
        self.assertNotIn("| tail", script)
        subprocess.run(["sh", "-n", path], check=True)

    def test_a_failed_gate_prints_the_check_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            make_repo(tmp)
            merge_commit(tmp, 1, "[A-1] one")
            cfg = {
                "every": 1,
                "checks": [{"name": "build", "cmd": "echo boom >&2; exit 3"}],
            }
            with open(os.path.join(tmp, "gate.json"), "w") as f:
                json.dump(cfg, f)
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                code = g.main(
                    [
                        "--repo",
                        tmp,
                        "--config",
                        "gate.json",
                        "--task-out",
                        os.path.join(tmp, "task.json"),
                        "--force",
                    ]
                )
            self.assertEqual(code, 1)
            self.assertIn("boom", buf.getvalue())

    def test_due_only_says_whether_and_runs_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            make_repo(tmp)
            merge_commit(tmp, 1, "[A-1] one")
            for every, more, said in (
                (1, [], "due=true"),
                (9, [], "due=false"),
                (9, ["--force"], "due=true"),
            ):
                cfg = {
                    "every": every,
                    "checks": [{"name": "build", "cmd": "touch ran; exit 3"}],
                }
                with open(os.path.join(tmp, "gate.json"), "w") as f:
                    json.dump(cfg, f)
                buf = io.StringIO()
                with contextlib.redirect_stdout(buf):
                    code = g.main(
                        ["--repo", tmp, "--config", "gate.json", "--due", *more]
                    )
                self.assertEqual((code, buf.getvalue()), (0, said + "\n"))
            self.assertFalse(os.path.exists(os.path.join(tmp, "ran")))


if __name__ == "__main__":
    unittest.main()

"""Tests of tools/ships/check.py: it finds a private word in what ships, and only there."""

import os
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check

WORDS = {check.digest("jane"), check.digest("jane box")}


def found(path, text, allowed=()):
    return [p.split(": ")[0] for p in check.findings(path, text, WORDS, allowed)]


class ShipsTest(unittest.TestCase):
    def test_finds_a_word_in_every_way_of_writing(self):
        text = "for Jane\nok\n/home/jane/x\nyour jane_box and jane-box\njanet, janes\n"
        self.assertEqual(
            found("skills/a.md", text),
            ["skills/a.md:1", "skills/a.md:3", "skills/a.md:4", "skills/a.md:4"],
        )

    def test_comments_and_tests_do_not_ship(self):
        rust = 'let a = "jane"; // jane\n/* jane\njane */\n#[cfg(test)]\npub(crate) mod tests { "jane" }\n'
        self.assertEqual(found("server/src/a.rs", rust), ["server/src/a.rs:1"])
        self.assertEqual(
            found("web/src/a.ts", 'x("https://jane.example"); // jane'),
            ["web/src/a.ts:1"],
        )
        # A card is given to the model as it is, and a set-up example is read by a person.
        self.assertEqual(found("skills/a.md", "// jane"), ["skills/a.md:1"])
        self.assertEqual(found(".env.example", "# jane"), [".env.example:1"])

    def test_code_after_a_test_file_and_after_a_star_in_a_string_is_read(self):
        rust = '#[cfg(test)]\nmod tests;\nlet a = "jane";\n'
        self.assertEqual(found("server/src/a.rs", rust), ["server/src/a.rs:3"])
        code = 'accept("image/*");\nname("jane");\n/* jane */\n'
        self.assertEqual(found("web/src/a.ts", code), ["web/src/a.ts:2"])
        code = "x = `image/*`;\ny = `jane`;\n/* jane */\n"
        self.assertEqual(found("web/src/a.js", code), ["web/src/a.js:2"])
        code = 'a = "on # jane"  # jane\nb = 1  # jane\n'
        self.assertEqual(found("studio/a.toml", code), ["studio/a.toml:1"])

    def test_a_string_over_more_lines_is_read_to_its_end(self):
        rust = 'let a = "one\n see // jane";\nlet b = r#"a "q"\n // jane"#; // jane\n'
        self.assertEqual(
            found("server/src/a.rs", rust), ["server/src/a.rs:2", "server/src/a.rs:4"]
        )
        code = 'a = """one\n # jane"""\nb = 1  # jane\n'
        self.assertEqual(found("studio/a.py", code), ["studio/a.py:2"])

    def test_code_after_a_test_module_is_read(self):
        rust = '#[cfg(test)]\nmod tests {\n    fn a() { "jane" }\n}\nlet a = "jane";\n'
        self.assertEqual(found("server/src/a.rs", rust), ["server/src/a.rs:5"])

    def test_a_pattern_starts_no_comment(self):
        code = 'u.replace(/\\/*$/, "");\nname("jane");\n/* jane */\n'
        self.assertEqual(found("web/src/a.ts", code), ["web/src/a.ts:2"])

    def test_a_file_name_in_another_script_is_read(self):
        with tempfile.TemporaryDirectory() as d:
            subprocess.run(["git", "init", "-q", d], check=True)
            os.mkdir(os.path.join(d, "skills"))
            with open(os.path.join(d, "skills", "é.md"), "w", encoding="utf-8") as f:
                f.write("x")
            self.assertEqual(check.shipped(d), ["skills/é.md"])

    def test_an_exception_is_for_one_word_in_one_place(self):
        allowed = [{"path": "web/src/api/*.ts", "word": check.digest("jane")}]
        self.assertEqual(found("web/src/api/a.ts", '"jane"', allowed), [])
        self.assertEqual(len(found("web/src/api/a.ts", '"jane-box"', allowed)), 1)
        self.assertEqual(len(found("web/src/b.ts", '"jane"', allowed)), 1)

    def test_an_exception_for_the_image_is_none_for_the_sources(self):
        built, source = {"path": "web/*.js", "image": True}, {"path": "web/src/a.ts"}
        self.assertEqual(check.exceptions([built, source], True), [built])
        self.assertEqual(check.exceptions([built, source], False), [source])

    def test_cards_hold_no_address(self):
        self.assertEqual(len(found("skills/a.md", "ask 10.1.2.3 or a@b.example")), 2)
        self.assertEqual(found("skills/a.md", "127.0.0.1"), [])

    def test_what_ships_is_clean(self):
        files = check.shipped()
        for must in (
            "skills/general/work-habits.md",
            ".env.example",
            "web/src/api/mock.ts",
        ):
            self.assertIn(must, files)
        self.assertEqual(check.main([]), 0)

    def test_every_exception_is_still_needed(self):
        known = check.settings()
        for a in known["allowed"]:
            if a.get("image"):
                continue  # only in a built image; the fresh-install job looks there
            hits = [
                f
                for f in check.shipped()
                if check.fnmatch.fnmatch(f, a["path"])
                and check.findings(
                    f, check.read(os.path.join(check.ROOT, f)) or "", {a["word"]}
                )
            ]
            self.assertTrue(hits, a["why"])


if __name__ == "__main__":
    unittest.main()

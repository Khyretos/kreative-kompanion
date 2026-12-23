"""Run: python3 tools/shield-test/test_profile.py  (the profile is Docker's own file plus five system calls)."""

import hashlib
import json
import os
import unittest

PROFILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "seccomp.json")
DOCKERS = "785b2429264afba4d594320337cb17f144f3c7d51585f9805eef72e28f4f9334"


class Profile(unittest.TestCase):
    def test_only_the_last_block_is_ours(self):
        with open(PROFILE, encoding="utf-8") as f:
            text = f.read()
        start, end = text.rindex(",\n\t\t{"), text.rindex("\n\t]\n}")
        self.assertEqual(
            hashlib.sha256((text[:start] + text[end:]).encode()).hexdigest(), DOCKERS
        )
        ours = json.loads(text[start + 1 : end])
        self.assertEqual(
            ours["names"], ["clone", "mount", "pivot_root", "umount2", "unshare"]
        )
        self.assertEqual(ours["action"], "SCMP_ACT_ALLOW")


if __name__ == "__main__":
    unittest.main()

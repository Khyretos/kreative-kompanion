"""Run: python3 tools/shield-test/test_profile.py  (the profile is Docker's own file plus five system calls)."""

import hashlib
import json
import os
import unittest

PROFILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "seccomp.json")
# Of the settings, not of the layout: json.dumps(profile, sort_keys=True).
DOCKERS = "59e4a4b99e0bfef53a0518b982fcba0db8a074b1e10c7ff2654ff0430b5cd3c2"


class Profile(unittest.TestCase):
    def test_only_the_last_block_is_ours(self):
        with open(PROFILE, encoding="utf-8") as f:
            profile = json.load(f)
        ours = profile["syscalls"].pop()
        rest = json.dumps(profile, sort_keys=True)
        self.assertEqual(hashlib.sha256(rest.encode()).hexdigest(), DOCKERS)
        self.assertEqual(
            ours["names"], ["clone", "mount", "pivot_root", "umount2", "unshare"]
        )
        self.assertEqual(set(ours), {"names", "action", "comment"})
        self.assertEqual(ours["action"], "SCMP_ACT_ALLOW")


if __name__ == "__main__":
    unittest.main()

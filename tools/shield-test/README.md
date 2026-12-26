# The test container of the shield

`run.sh` runs the tests that start real programs behind the shield (`runner/src/shield_tests.rs`, module `real`). They need a
container that may do slightly more than a normal one:

* `seccomp.json`: Docker's own profile, plus five system calls in its last block (`clone` with new namespaces, `unshare`,
  `mount`, `umount2`, `pivot_root`). bubblewrap builds the shield with them.
* `systempaths=unconfined`: the container sees its own `/proc` without covers. Otherwise the kernel refuses a new `/proc`.

Everything else is stricter than usual: an ordinary user, no capabilities, no new privileges, no network, no token, no build
cache and no Docker socket.

`seccomp.json` comes from <https://github.com/moby/profiles>, file `seccomp/default.json`, commit
`245180c51918481c0525424b3ee025d2b435d46c` (`seccomp/v0.2.4`, the one in Docker 29.9.2). Licence: Apache-2.0, see `LICENSE`.
Only the last block is ours; `test_profile.py` checks that the rest is Docker's file, setting for setting.

#!/usr/bin/env python3
"""Issue 440: what a new installation gets names no person, computer, project or private service of the makers.

It reads the files the image and the set-up examples are made of, without the tests. Comments count too: telling them
from text in every language needs a parser, and a check that skips something can miss it. The words to look for are not in this public repo: words.json holds only a hash of each, so this check
can say "line 12 names one of them" without a list for everybody to read. `check.py --hash WORD` gives the line for a
new word. A hash of a short word can be guessed by trying; it keeps the words out of sight, it is not a secret.

With --folder DIR it reads every text file in DIR instead, such as the files copied out of a built image.
"""

import fnmatch
import hashlib
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
# What the Dockerfile copies or builds in, and what somebody copies to set Kompanion up.
SHIPPED = [
    "skills/*.md",
    "studio/*",
    "server/src/*.rs",
    "server/kompanion.example.toml",
    "runner/src/*.rs",
    "machine-stats/src/*.rs",
    "desktop/*",
    "gpu-helper/*",
    "gpu-role/*",
    ".forgejo/workflows/release.yml",
    "web/index.html",
    "web/public/*",
    "web/src/*",
    "docker-compose.yml",
    "docker-compose.override.example.yml",
    ".env.example",
    "README.md",
]
NOT_SHIPPED = ["*_tests.rs", "*/tests/*", "*.lock"]
# The public home of the project itself: its source, its releases and its library of general cards.
PUBLIC = re.compile(
    r"https://git\.kreative-kompas\.com/khyretos/(kreative-kompanion|kompas-skills)\b(?!-)|com\.kreative-kompas\.kompanion"
)
ADDRESS = re.compile(r"\b(?:\d{1,3}\.){3}\d{1,3}\b")
MAIL = re.compile(r"[\w.+-]+@[\w-]+\.[A-Za-z]{2,}\b")


def digest(word):
    return hashlib.sha256(("kompanion ships " + word).encode()).hexdigest()[:16]


# A test module with a body, up to its closing brace; "mod tests;" names a file of its own.
TESTS = re.compile(
    r"(?m)^#\[cfg\(test\)\]\n(?:pub(?:\([a-z]+\))? )?mod \w+\s*\{(?:[^\n]*\}$|[\s\S]*?^\})"
)


def settings():
    with open(os.path.join(HERE, "words.json"), encoding="utf-8") as f:
        return json.load(f)


def without_tests(path, text):
    """A Rust file without its test modules, which are not in the built program; line numbers stay."""
    if not path.endswith(".rs"):
        return text
    return TESTS.sub(lambda m: re.sub(r"[^\n]", " ", m.group()), text)


def words(line):
    """Every word of the line and every two neighbours as one, so "my-engine", "my engine" and "my_engine" are the same."""
    line = line.lower()
    pairs = re.findall(r"(?<![a-z0-9])(?=([a-z0-9]+)[-_. ]+([a-z0-9]+))", line)
    return re.findall(r"[a-z0-9]+", line) + [f"{a} {b}" for a, b in pairs]


def exceptions(allowed, image):
    """Those for the built image ("image": true) say nothing about the sources, and the other way round."""
    return [a for a in allowed if a.get("image", False) == image]


def findings(path, text, hashes, allowed=()):
    out = []
    for number, line in enumerate(without_tests(path, text).splitlines(), 1):
        line = PUBLIC.sub(" ", line)
        for word in dict.fromkeys(words(line)):
            if digest(word) in hashes and not any(
                fnmatch.fnmatch(path, a["path"]) and a["word"] == digest(word)
                for a in allowed
            ):
                out.append(
                    f"{path}:{number}: names a person, computer, project or service of the makers: {word!r}"
                )
        if path.startswith("skills/"):
            for m in ADDRESS.findall(line):
                if m not in ("127.0.0.1", "0.0.0.0"):
                    out.append(f"{path}:{number}: an address: {m}")
            out += [f"{path}:{number}: a mail address: {m}" for m in MAIL.findall(line)]
    return out


def shipped(root=ROOT):
    files = subprocess.run(
        [
            "git",
            "-c",
            "safe.directory=*",
            "-C",
            root,
            "ls-files",
            "-coz",
            "--exclude-standard",
        ],
        capture_output=True,
        encoding="utf-8",
        check=True,
    ).stdout.split("\0")
    return [
        f
        for f in files
        if any(fnmatch.fnmatch(f, p) for p in SHIPPED)
        and (f == "README.md" or not any(fnmatch.fnmatch(f, p) for p in NOT_SHIPPED))
        and os.path.exists(os.path.join(root, f))
    ]


def read(path):
    with open(path, "rb") as f:
        data = f.read()
    return None if b"\0" in data else data.decode("utf-8", "replace")


def main(args):
    if args[:1] == ["--hash"]:
        for word in args[1:]:
            parts = re.findall(r"[a-z0-9]+", word.lower())
            if len(parts) not in (1, 2):
                print(f"{word!r}: give one word or two, no longer name")
                return 1
            print(digest(" ".join(parts)))
        return 0
    known = settings()
    hashes = set(known["words"])
    image = args[:1] == ["--folder"]
    allowed = exceptions(known["allowed"], image)
    if image:
        root = args[1]
        files = [
            os.path.relpath(os.path.join(d, f), root).replace(os.sep, "/")
            for d, _, fs in os.walk(root)
            for f in fs
        ]
    else:
        root, files = ROOT, shipped()
    problems = []
    seen = 0
    for name in sorted(files):
        text = read(os.path.join(root, name))
        if text is None:
            continue
        seen += 1
        problems += findings(name, text, hashes, allowed)
    for p in problems:
        print(p)
    if not seen:
        print("no files to look at")
        return 1
    print(f"{len(problems)} problems in {seen} files that ship")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

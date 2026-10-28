#!/usr/bin/env python3
"""Writes the web app's fonts and its Nerd Font glyph table.

Inputs (get them once, see docs/third-party-notices.md):
  --fira DIR      the unpacked npm package @fontsource/fira-code (the folder holding files/)
  --symbols DIR   the unpacked NerdFontsSymbolsOnly.zip (holds SymbolsNerdFont-Regular.ttf)
  --web DIR       the repo's web/ folder
Needs: pip install fonttools brotli

Writes:
  web/src/fonts/fira-code-400.woff2, fira-code-700.woff2   (Fira Code, Latin, with its ligatures)
  web/src/fonts/symbols-nerd.woff2                          (all Nerd Font symbols, one file; loads only when a glyph is drawn)
  web/src/views/nerd.ts                                     (glyph names -> characters, file types -> glyphs)

Add a glyph: add its name (the Nerd Fonts cheat-sheet name without the "nf-" prefix) to GLYPHS and run again.
A name the font does not have stops the script, so a wrong name never ships.
"""

import argparse
import os
import shutil
import sys

from fontTools import subset
from fontTools.ttLib import TTFont

# name used in the app -> glyph name in the font
GLYPHS = {
    "file": "cod-file",
    "folder": "cod-folder",
    "folderOpen": "cod-folder_opened",
    "branch": "oct-git_branch",
    "commit": "oct-git_commit",
    "merge": "oct-git_merge",
    "pullRequest": "oct-git_pull_request",
    "repo": "oct-repo",
    "terminal": "cod-terminal",
    "gear": "cod-gear",
    "key": "cod-key",
    "lock": "cod-lock",
    "package": "cod-package",
    "globe": "cod-globe",
    "edit": "cod-edit",
    "search": "cod-search",
    "play": "cod-play",
    "check": "cod-check",
    "error": "cod-error",
    "warning": "cod-warning",
    "info": "cod-info",
    "sync": "cod-sync",
    "cloud": "cod-cloud",
    "database": "cod-database",
    "chip": "cod-chip",
    "server": "cod-server",
    "github": "cod-github",
}

# file extension (or exact file name, lower case) -> glyph name in the font (Seti set)
FILES = {
    "rs": "seti-rust",
    "ts": "seti-typescript",
    "tsx": "seti-react",
    "js": "seti-javascript",
    "mjs": "seti-javascript",
    "jsx": "seti-react",
    "py": "seti-python",
    "md": "seti-markdown",
    "html": "seti-html",
    "htm": "seti-html",
    "css": "seti-css",
    "scss": "seti-sass",
    "sass": "seti-sass",
    "less": "seti-less",
    "sh": "seti-shell",
    "bash": "seti-shell",
    "zsh": "seti-shell",
    "toml": "seti-config",
    "ini": "seti-config",
    "conf": "seti-config",
    "cfg": "seti-config",
    "json": "seti-config",
    "yml": "seti-yml",
    "yaml": "seti-yml",
    "xml": "seti-xml",
    "svg": "seti-svg",
    "txt": "seti-text",
    "log": "seti-text",
    "csv": "seti-csv",
    "lock": "seti-lock",
    "pdf": "seti-pdf",
    "png": "seti-image",
    "jpg": "seti-image",
    "jpeg": "seti-image",
    "gif": "seti-image",
    "webp": "seti-image",
    "bmp": "seti-image",
    "ico": "seti-image",
    "psd": "seti-photoshop",
    "ai": "seti-illustrator",
    "mp3": "seti-audio",
    "wav": "seti-audio",
    "ogg": "seti-audio",
    "flac": "seti-audio",
    "mp4": "seti-video",
    "mov": "seti-video",
    "mkv": "seti-video",
    "webm": "seti-video",
    "zip": "seti-zip",
    "gz": "seti-zip",
    "tar": "seti-zip",
    "7z": "seti-zip",
    "rar": "seti-zip",
    "ttf": "seti-font",
    "otf": "seti-font",
    "woff": "seti-font",
    "woff2": "seti-font",
    "doc": "seti-word",
    "docx": "seti-word",
    "xls": "seti-xls",
    "xlsx": "seti-xls",
    "c": "seti-c",
    "h": "seti-c",
    "cpp": "seti-cpp",
    "hpp": "seti-cpp",
    "cc": "seti-cpp",
    "cs": "seti-c_sharp",
    "go": "seti-go",
    "java": "seti-java",
    "kt": "seti-kotlin",
    "lua": "seti-lua",
    "php": "seti-php",
    "rb": "seti-ruby",
    "swift": "seti-swift",
    "zig": "seti-zig",
    "wasm": "seti-wasm",
    "wat": "seti-wat",
    "sql": "seti-db",
    "db": "seti-db",
    "gd": "seti-godot",
    "tscn": "seti-godot",
    "tres": "seti-godot",
    "godot": "seti-godot",
    "vue": "seti-vue",
    "svelte": "seti-svelte",
    "tf": "seti-terraform",
    "gradle": "seti-gradle",
    "dockerfile": "seti-docker",
    "makefile": "seti-makefile",
    "license": "seti-license",
    ".gitignore": "seti-git_ignore",
    ".gitattributes": "seti-git_ignore",
    ".editorconfig": "seti-editorconfig",
    "tsconfig.json": "seti-tsconfig",
    "package.json": "seti-npm_ignored",
    "cargo.toml": "seti-config",
    "cargo.lock": "seti-lock",
}

# Private-use areas (and the few symbols outside them) the symbols font covers.
RANGE = "U+E000-F8FF,U+F0000-FFFFD,U+23FB-23FE,U+2665,U+2B58"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--fira", required=True)
    ap.add_argument("--symbols", required=True)
    ap.add_argument("--web", required=True)
    a = ap.parse_args()

    fonts = os.path.join(a.web, "src", "fonts")
    os.makedirs(fonts, exist_ok=True)
    for w in ("400", "700"):
        shutil.copyfile(
            os.path.join(a.fira, "files", f"fira-code-latin-{w}-normal.woff2"),
            os.path.join(fonts, f"fira-code-{w}.woff2"),
        )

    src = os.path.join(a.symbols, "SymbolsNerdFont-Regular.ttf")
    f = TTFont(src)
    # Left out on purpose: Font Logos (linux-*) has no licence, Pomicons (pom-*) has a reserved font name.
    LEAVE_OUT = ("linux-", "pom-")
    by_name = {
        g: cp for cp, g in f.getBestCmap().items() if not g.startswith(LEAVE_OUT)
    }
    missing = [
        n for n in list(GLYPHS.values()) + list(FILES.values()) if n not in by_name
    ]
    if missing:
        sys.exit("not in the font: " + ", ".join(sorted(set(missing))))

    opts = subset.Options()
    opts.flavor = "woff2"
    opts.layout_features = []
    opts.name_IDs = [0, 1, 2, 3, 4, 5, 6]
    opts.notdef_outline = True
    sub = subset.Subsetter(opts)
    sub.populate(unicodes=list(by_name.values()))
    sub.subset(f)
    f.flavor = "woff2"
    f.save(os.path.join(fonts, "symbols-nerd.woff2"))

    def ch(n: str) -> str:
        return "\\u{" + format(by_name[n], "x") + "}"

    out = [
        '// Nerd Fonts glyphs (https://www.nerdfonts.com, v3.5.1, "Symbols Only"): file types, folders, git and tool icons.',
        "// Icon sets inside keep their own licences (MIT, OFL, CC BY 4.0, Apache-2.0): see docs/third-party-notices.md.",
        "// Generated by tools/gen-fonts.py: do not edit by hand; add a name there and run it again.",
        '// The glyphs are characters of the bundled "Symbols Nerd Font" (see styles.css); a command\'s own output that',
        "// uses them (ls icons, a prompt with branch glyphs) draws through the same font.",
        'import { html, type SafeHtml } from "../core/html";',
        "",
        "export const NF = {",
    ]
    out += [f'  {k}: "{ch(v)}",' for k, v in GLYPHS.items()]
    out += [
        "} as const;",
        "",
        "export type NfName = keyof typeof NF;",
        "",
        "const FILE_GLYPHS: Record<string, string> = {",
    ]
    out += [f'  "{k}": "{ch(v)}",' for k, v in FILES.items()]
    out += [
        "};",
        "",
        "/** The glyph for a file name by its extension (or its whole name, like Dockerfile); a plain file when unknown. */",
        "export function fileGlyph(name: string): string {",
        '  const base = (name.split(/[\\\\/]/).pop() ?? "").toLowerCase();',
        '  const dot = base.lastIndexOf(".");',
        "  return FILE_GLYPHS[base] ?? (dot > 0 ? FILE_GLYPHS[base.slice(dot + 1)] : undefined) ?? NF.file;",
        "}",
        "",
        "/** A Nerd Font glyph as an inline span (hidden from screen readers: the text next to it says what it is). */",
        "export function nf(name: NfName): SafeHtml {",
        '  return html`<span class="nf" aria-hidden="true">${NF[name]}</span>`;',
        "}",
        "",
        "/** The icon of a file by its name. */",
        "export function fileIcon(name: string): SafeHtml {",
        '  return html`<span class="nf nf-file" aria-hidden="true">${fileGlyph(name)}</span>`;',
        "}",
        "",
        f"/** unicode-range of the symbols font (kept here so styles.css and the tests agree): {RANGE} */",
        f'export const NF_RANGE = "{RANGE}";',
        "",
    ]
    with open(
        os.path.join(a.web, "src", "views", "nerd.ts"), "w", encoding="utf-8"
    ) as f:
        f.write("\n".join(out))
    for n in os.listdir(fonts):
        print(n, os.path.getsize(os.path.join(fonts, n)))


main()

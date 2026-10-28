# Third-party notices

## Font Awesome Free 7.3.1 (icons)

Some icons in the web app (step cards, toasts; see `web/src/views/faicons.ts`) are from
[Font Awesome Free](https://fontawesome.com), solid set.

- Icons: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Copyright 2026 Fonticons, Inc.
- Fonts: SIL OFL 1.1. Code: MIT. (Only the icon shapes are used, copied as inline SVG paths; no font file is shipped.)
- The set is written by `tools/gen-fa-icons.py` from the npm package `@fortawesome/fontawesome-free`.
  To add an icon, add its name to that script and run it again.

The app's other icons (`web/src/views/icons.ts`) are its own.

## Fira Code 6 (code font)

The code font of the web app (code blocks, step cards, command output): [Fira Code](https://github.com/tonsky/FiraCode),
Latin subset, weights 400 and 700, from the npm package `@fontsource/fira-code` 5.3.0.

- Licence: [SIL Open Font License 1.1](https://openfontlicense.org). Copyright 2014-2020 The Fira Code Project Authors.
  The licence text is in `web/src/fonts/FiraCode-OFL.txt` and is copied next to the fonts in the built app (`/fonts/FiraCode-OFL.txt`).
- Used as it comes: the files are not modified.
- Its ligatures (`->`, `!=`, `>=` ...) can be turned off under Settings, Appearance.

## Nerd Fonts, Symbols Only 3.5.1 (file, folder and git glyphs)

Glyphs in front of file names, folders and branches, and for any glyph a command prints: [Nerd Fonts](https://www.nerdfonts.com)
"Symbols Only" release v3.5.1 (`SymbolsNerdFont-Regular.ttf`). Nerd Fonts itself is MIT licensed
(`web/src/fonts/NerdFonts-MIT.txt`, also copied to `/fonts/NerdFonts-MIT.txt`). The glyphs come from these icon sets, each under its own licence:

| Icon set | Upstream | Licence |
|---|---|---|
| Codicons | github.com/microsoft/vscode-codicons | CC BY 4.0 (Copyright Microsoft Corporation) |
| Devicons | github.com/devicons/devicon | MIT |
| extraglyphs | github.com/source-foundry/Hack | MIT |
| Font Awesome 6.5.1 | github.com/FortAwesome/Font-Awesome | CC BY 4.0 (Copyright Fonticons, Inc.) |
| Font Awesome Extension | github.com/AndreLZGava/font-awesome-extension | MIT |
| Material Design | github.com/Templarian/MaterialDesign-Font | Apache 2.0 |
| Octicons | github.com/primer/octicons | MIT (Copyright GitHub, Inc.) |
| Seti and original | github.com/jesseweed/seti-ui | MIT |
| Powerline Extra, Powerline Symbols | github.com/ryanoasis/powerline-extra-symbols, github.com/powerline/powerline | MIT |
| Power Symbols IEC | github.com/jloughry/Unicode | MIT |
| Weather Icons | github.com/erikflowers/weather-icons | SIL OFL 1.1 |

Left out of the font file on purpose: Font Logos (`linux-*`, "unlicensed") and Pomicons (`pom-*`, OFL with a reserved font name).
The file is repacked as WOFF2 with those two sets removed and is loaded only when a private-use character is drawn (`unicode-range`).

To regenerate the fonts and `web/src/views/nerd.ts`: `pip install fonttools brotli`, unpack `@fontsource/fira-code` and
`NerdFontsSymbolsOnly.zip`, then `python3 tools/gen-fonts.py --fira <dir> --symbols <dir> --web web`. To add a glyph, add its name to
`GLYPHS` or `FILES` in that script: a name the font does not have stops it.

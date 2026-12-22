---
extends: worker/web/css-layout
---
5. (2026-10-03) Colours: use the tokens (`--accent`, `--accent-strong`, `--accent-soft`, `--on-accent`); never white text on orange; orange text on light only as `--accent-strong` (#8f4700).

422. (2026-12-22) One shared look for each role (`views/look.css`): `.page-title` (one per screen, the largest text), `.section-head`, `.item-title`, `.item-detail`. Selected is a fill, a 3px bar in `--accent` and bolder text, with `aria-current` or `aria-selected`; hover is only a lighter fill; keyboard focus is only an outline. Orange (`--attn`) is only for what needs the user. `tests/look.spec.ts` checks this (LOOK-01).
424. (2026-12-22) Check the element tree before you use `+` or `>`: panes are inside `.shell`, so a rule on the shell's state needs a space (LOOK-01).
428. (2026-12-22) A bar on the left means "selected" and nothing else. Warnings, notes, toasts and cards get an even 1px border in their colour and their label; `tests/look.spec.ts` fails on any other left bar (LOOK-01, asked in review).

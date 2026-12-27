---
extends: worker/web/css-layout
repos: [kreative-kompanion]
---
5. (2026-10-03) Colours: use the tokens (`--accent`, `--accent-strong`, `--accent-soft`, `--on-accent`); never white text on orange; orange text on light only as `--accent-strong` (#8f4700).

422. (2026-12-22) One shared look for each role (`views/look.css`): `.page-title` (one per screen, the largest text), `.section-head`, `.item-title`, `.item-detail`. Selected is a fill, a 3px bar in `--accent` and bolder text, with `aria-current` or `aria-selected`; hover is only a lighter fill; keyboard focus is only an outline. Orange (`--attn`) is only for what needs the user. `tests/look.spec.ts` checks this (LOOK-01).
424. (2026-12-22) Check the element tree before you use `+` or `>`: panes are inside `.shell`, so a rule on the shell's state needs a space (LOOK-01).
428. (2026-12-22) A bar on the left means "selected" and nothing else. Warnings, notes, toasts and cards get an even 1px border in their colour and their label; `tests/look.spec.ts` fails on any other left bar (LOOK-01, asked in review).
19. Long lists (thousands of rows) are virtualised: a spacer with the full height, and only the
    visible rows plus two above and below in the DOM, positioned with `transform`; fetch pages of
    200 by offset and drop answers from an older filter (a generation counter). See
    `src/views/assets.ts` (47,000 assets, 20 cards in the DOM).
29. (2026-10-04) A class that sets `display` (`.btn` is inline-flex) beats the `hidden` attribute, so
    `el.hidden = true` showed nothing. `.btn[hidden] { display: none; }` is in styles.css; for any
    other displayed class you toggle with `hidden`, add the same `[hidden]` rule. Test hidden state
    with `toBeHidden()`.
51. (2026-10-06) A new control placed inside an existing line inherits that line's phone rules: the
    composer hint was `display: none` under 760 px, so the effort chip vanished on phones. Before
    adding to a container, grep its class in every media query; hide the parts, not the container.
    After a re-mount or a closed menu removes the focused element, focus falls to `<body>`: note
    whether focus was inside before the mount and give it back to the trigger after.
294. (2026-10-18) MACHINES-CARDS unit B (Claude's spec): the job asked for `overflow: hidden` on a card inside the pane's scrolling grid (`.task-groups`). Overflow hidden sets the item's automatic minimum height to 0, so the grid squashed every card and cut off its forms; the Coder followed the spec and every check passed. Never put overflow hidden on an item of a fixed-height grid or flex scroller; round a header band with its own top radius instead, and add a test that each card's scrollHeight equals its clientHeight.

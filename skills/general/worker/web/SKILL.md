---
name: worker/web
description: Writing web pages and web apps (TypeScript, CSS, HTML) and their Playwright tests.
roles: [worker, reviewer]
tags: [typescript, web, css, html, playwright]
paths: ["web/**", "**/*.ts", "**/*.tsx", "**/*.css", "**/*.html"]
---
# Worker: web pages and apps

Topic lessons are in cards of their own (playwright, css-layout), loaded when a job needs them.

47. (2026-10-05) A `.js` or `.mjs` file is plain JavaScript: never a type annotation (`function f(a)`, not
    `function f(a: string): string`), or it does not load. Types only in `.ts` files. Run `node --check` on it.
60. (2026-12-27) Import only what is there: a package in `package.json` or a file you have seen. Never import a
    helper you would like to exist; write it in the same file.
48. (2026-10-06) Helpers that use a function's parameters or its elements (api, callbacks, the
    sheet's nodes) are closures inside that function, never module-level functions: a draft moved
    them out and every name was undefined. Await an API call before reading its result.
58. (2026-10-06) A patch replaces its whole SEARCH text: every line in SEARCH that you keep must be
    in REPLACE too. A draft searched the import lines to add one name and dropped another import;
    three fix rounds didn't restore it. Search only the line you change.
73. (2026-10-07) To give a `.map()` result a declared type, annotate the callback's return,
    `.map((w): StudioType => ({ ... }))`. Never cast mid-chain (`.map(...) as T[]` followed by
    `.sort(...)` on the next line): it does not parse (TS1128), and four fix rounds did not see why.

- (2026-10-18) In a template literal, an inserted `${...}` goes exactly where the task says, never inside an attribute string. Edit only the lines the task names. Delegated click handlers use `e.target.closest(selector)`. Never declare the same name twice in one scope; in a repair round, change the broken lines and do not add a second copy of a block.

- (2026-10-19) Read a JSON error body with `r.json().catch(() => ({})).then(j => ...)`; `r.json()` is a Promise, never a value. Count braces in a `.then(r => { ... })` chain before answering. When asked to move code out of a long one-line function into a new function, write the whole new function, every call site the task names and the export; replacing only one call site leaves an undefined name.
- Canvas UIs: positions for drawing and picking come from one full-size view; keep UI state in named variables, not in label text; one place logs user actions.

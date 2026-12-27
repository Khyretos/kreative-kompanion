---
name: worker/web/css-layout
description: CSS and layout in the web app: colour tokens, bright text, @import order, grids, display and hidden, long lists.
roles: [worker, reviewer]
tags: [css, style, styles, colour, colours, color, layout, grid, contrast, scroll, virtualised]
paths: ["**/*.css"]
---
# Worker: web pages: CSS and layout

18. A CSS file pulled in with `@import` comes before every rule of the file that imports it. With
    equal specificity the later `.pane { display: flex }` beat `.assets-pane { display: none }`, so
    the hidden section showed. Raise the selector (`.shell .assets-pane`) instead of `!important`.
21. An `<img>` in a fixed-height grid cell (`display: grid`) can stretch the cell. Give the box
    `position: relative; overflow: hidden` and the img `position: absolute; inset: 0; object-fit: contain`.
44. (2026-10-04) CSS that looks fine in review but is wrong on screen: a conic-gradient checkerboard
    needs hard stops, `box-shadow: inset 0 0 0 0` is invisible, an icon button needs `fill`.
45. (2026-10-03) DOM: insert the wrapper before the node, then move the node in; `appendChild(pre)`
    followed by `replaceChild(..., pre)` throws.
19. Long lists (thousands of rows) are virtualised: a spacer with the full height, and only the visible rows plus
    a few above and below in the DOM; fetch pages by offset and drop answers from an older filter.
29. (2026-10-04) A class that sets `display` beats the `hidden` attribute, so `el.hidden = true` shows nothing
    new. Add `.name[hidden] { display: none; }` for each such class and test it with `toBeHidden()`.
51. (2026-10-06) A new control inside an existing line inherits that line's phone rules: search the container's
    class in every media query first. When a redraw removes the focused element, give the focus back.
294. (2026-10-18) Never put `overflow: hidden` on an item of a fixed-height grid or flex scroller: its smallest
    height becomes 0 and its content is cut off.

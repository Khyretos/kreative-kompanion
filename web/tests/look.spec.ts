// LOOK-01: the work list, the route line, the Devices page, the phone's bottom bar, and the one shared
// look for what is selected, a page title, a section head, an item title and a detail (Robin, 2026-12-22:
// "make sure for it to differentiate what is selected, what is a header and a title").
import { expect, test, type Locator, type Page } from "@playwright/test";

async function start(page: Page, scheme: "dark" | "light" = "dark", size = { width: 1440, height: 900 }): Promise<void> {
  await page.emulateMedia({ colorScheme: scheme });
  await page.setViewportSize(size);
  await page.goto("/?demo");
  await page.click("button.found-server");
  await page.locator("#left .work-row").first().waitFor({ state: "attached" });
}
const PHONE = { width: 390, height: 844 };
const work = (page: Page, id: string) => page.locator(`#left .work-row[data-id="${id}"]`);

/** What the eye gets of an element: its text style, its fill and its bar, and the contrast of both on what is behind. */
async function look(el: Locator) {
  return el.evaluate((node) => {
    const canvas = document.createElement("canvas").getContext("2d", { willReadFrequently: true })!;
    const rgba = (c: string): number[] => { canvas.clearRect(0, 0, 1, 1); canvas.fillStyle = c; canvas.fillRect(0, 0, 1, 1); return [...canvas.getImageData(0, 0, 1, 1).data]; };
    const over = (a: number[], b: number[]): number[] => [0, 1, 2].map((i) => a[i] * (a[3] / 255) + b[i] * (1 - a[3] / 255)).concat(255);
    const behind = (n: Element | null): number[] => {
      if (!n) return [255, 255, 255, 255];
      const c = rgba(getComputedStyle(n).backgroundColor);
      return c[3] === 255 ? c : over(c, behind(n.parentElement));
    };
    const lum = (c: number[]): number => { const f = c.slice(0, 3).map((v) => { const x = v / 255; return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; }); return 0.2126 * f[0] + 0.7152 * f[1] + 0.0722 * f[2]; };
    const ratio = (a: number[], b: number[]): number => { const [x, y] = [lum(a), lum(b)].sort((m, n) => n - m); return (x + 0.05) / (y + 0.05); };
    const s = getComputedStyle(node), fill = behind(node);
    const bar = /^(rgba?\([^)]*\)|color\([^)]*\)|oklab\([^)]*\)) (-?[\d.]+)px (-?[\d.]+)px .*inset/.exec(s.boxShadow);
    return {
      size: parseFloat(s.fontSize), weight: Number(s.fontWeight), color: s.color, fill: fill.map(Math.round).join(), text: ratio(rgba(s.color), fill),
      bar: bar ? { x: Number(bar[2]), y: Number(bar[3]), contrast: Math.min(ratio(rgba(bar[1]), fill), ratio(rgba(bar[1]), behind(node.parentElement))) } : null,
      outline: s.outlineStyle === "none" ? 0 : parseFloat(s.outlineWidth),
    };
  });
}

for (const scheme of ["dark", "light"] as const) {
  test.describe(`one look for each state (${scheme})`, () => {
    test("a selected row has a fill, a bar and bolder text; hover and focus look different", async ({ page }) => {
      await start(page, scheme);
      const row = work(page, "t2"), other = work(page, "t1");
      const rest = await look(row), restTitle = await look(row.locator(".work-title"));
      await row.click();
      await expect(row).toHaveAttribute("aria-current", "true");
      await expect(page.locator("#left .work-row[aria-current]")).toHaveCount(1);
      await page.mouse.move(700, 450);
      const on = await look(row);
      expect(on.fill).not.toBe(rest.fill);
      expect(on.bar?.x).toBeGreaterThanOrEqual(3);
      expect(on.bar?.contrast).toBeGreaterThanOrEqual(3);
      expect((await look(row.locator(".work-title"))).weight).toBeGreaterThan(restTitle.weight);
      await other.hover();
      const over = await look(other);
      expect(over.bar).toBeNull();
      expect(over.fill).not.toBe(rest.fill);
      expect(over.fill).not.toBe(on.fill);
      await page.mouse.move(700, 450);
      await page.keyboard.press("Tab");
      await other.focus();
      const focused = await look(other);
      expect(focused.outline).toBeGreaterThanOrEqual(2);
      expect(focused.bar).toBeNull();
      expect(focused.fill).toBe(rest.fill);
    });

    test("the open page and the open tab are marked in the same way", async ({ page }) => {
      await start(page, scheme);
      for (const id of ["devices", "capabilities", "studio", "assets", "settings"]) {
        const link = page.locator(`#left .page-link[data-action="${id}"]`);
        await link.click();
        await expect(link).toHaveAttribute("aria-current", "page");
        await expect(page.locator("#left .page-link[aria-current]")).toHaveCount(1);
        const l = await look(link);
        expect(l.bar?.contrast, id).toBeGreaterThanOrEqual(3);
        expect(l.weight, id).toBeGreaterThanOrEqual(600);
        await expect(page.locator("#left [aria-current]"), "a page is open, so only that page is marked").toHaveCount(1);
      }
      await page.locator('#left .page-link[data-action="devices"]').click();
      const on = page.locator('#devices [role="tab"][aria-selected="true"]'), off = page.locator('#devices [role="tab"][aria-selected="false"]');
      await page.mouse.move(900, 700);
      const a = await look(on), b = await look(off);
      expect(a.bar?.y, "a line under the tab").toBeLessThanOrEqual(-3);
      expect(a.bar?.contrast).toBeGreaterThanOrEqual(3);
      expect(b.bar).toBeNull();
      expect(a.weight).toBeGreaterThan(b.weight);
    });

    test("page title, section head, item title and detail never look alike", async ({ page }) => {
      await start(page, scheme);
      const head = await look(page.locator("#left .section-head", { hasText: "Working" }));
      const attn = await look(page.locator("#left .section-head", { hasText: "Needs you" }));
      const item = await look(work(page, "t1").locator(".work-title"));
      const detail = await look(work(page, "t1").locator(".work-detail"));
      expect(head.size).toBeLessThan(item.size);
      expect(head.color).not.toBe(item.color);
      expect(attn.color, "only what needs you is orange").not.toBe(head.color);
      expect(detail.size).toBeLessThan(item.size);
      expect(detail.weight).toBeLessThan(item.weight);
      for (const [n, l] of Object.entries({ head, attn, item, detail })) expect(l.text, n).toBeGreaterThanOrEqual(4.5);
      for (const [id, pane] of [["devices", "#devices"], ["capabilities", "#caps"], ["studio", "#studio"], ["assets", "#assets"], ["settings", "#settings"]]) {
        await page.locator(`#left .page-link[data-action="${id}"]`).click();
        await expect(page.locator(`${pane} h1`)).toHaveCount(1);
        // A page is drawn again when its data arrives; an element measured at that moment is gone and has no size.
        await expect(async () => {
          const title = await look(page.locator(`${pane} h1`));
          const largest = await page.locator(pane).evaluate((p) => Math.max(...[...p.querySelectorAll("*")].filter((e) => e.tagName !== "H1" && !e.closest("h1") && !e.closest("svg") && e.checkVisibility() && [...e.childNodes].some((c) => c.nodeType === 3 && c.textContent!.trim())).map((e) => parseFloat(getComputedStyle(e).fontSize))));
          expect(title.size, `${id}: the title is the largest text`).toBeGreaterThan(largest);
          expect(title.weight).toBeGreaterThanOrEqual(700);
        }).toPass({ timeout: 20_000 });
      }
    });
  });
}

test("a bar on the left means selected, and nothing else has one", async ({ page }) => {
  await start(page);
  const bars = () => page.evaluate(() => [...document.querySelectorAll("body *")].filter((e) => {
    if (!e.checkVisibility() || e.closest("blockquote, [aria-current], [aria-selected=true], [aria-checked=true]")) return false;
    const s = getComputedStyle(e), px = (v: string) => parseFloat(v) || 0;
    const edge = px(s.borderLeftWidth) >= 2 && px(s.borderLeftWidth) > px(s.borderRightWidth);
    return edge || / [2-9]px 0px 0px 0px inset/.test(s.boxShadow);
  }).map((e) => `${e.tagName}.${e.getAttribute("class")}`));
  await work(page, "t2").click();
  await expect(page.locator("#right .warn")).toBeVisible();
  expect(await bars(), "task").toEqual([]);
  await page.locator('#right [data-action="close-task"]').click();
  for (const tab of ["activity", "facts", "agents"]) {
    await page.locator(`#right [data-action="tab"][data-tab="${tab}"]`).click();
    expect(await bars(), tab).toEqual([]);
  }
  for (const id of ["devices", "capabilities", "studio", "assets", "settings"]) {
    await page.locator(`#left .page-link[data-action="${id}"]`).click();
    await page.waitForTimeout(500);
    expect(await bars(), id).toEqual([]);
  }
});

test("the work list groups by what a task needs, and a task opens with its chat and its route", async ({ page }) => {
  await start(page);
  const group = (name: string) => page.locator("#left .work-group", { has: page.locator(".section-head", { hasText: name }) });
  await expect(group("Needs you").locator('.work-row[data-id="t5"]')).toBeVisible();
  await expect(group("Working").locator('.work-row[data-id="t1"]')).toBeVisible();
  await expect(group("Ready to review").locator('.work-row[data-id="t2"]')).toBeVisible();
  await expect(work(page, "t3")).toHaveCount(0);
  await group("Done").locator(".work-fold").click();
  await expect(work(page, "t3")).toBeVisible();
  await page.reload();
  await page.click("button.found-server");
  await expect(work(page, "t3"), "an opened group stays open on this device").toBeVisible();

  await work(page, "t2").click();
  await expect(page.locator("#conv-head h1")).toHaveText("Write unit tests for ModuleLoader");
  await expect(page.locator("#conv-head .eyebrow")).toHaveText("my-engine");
  await expect(page.locator("#route-slot .route-stop.s-done")).toHaveCount(4);
  await expect(page.locator('#route-slot [aria-current="step"]')).toContainText("Look at the changes");
  await expect(page.locator("#route-slot .route-stop").nth(2)).toContainText("Tests passed");
  await expect(page.locator("#right .detail-title")).toHaveText("Write unit tests for ModuleLoader");
  await expect(page.locator("#right .route"), "the route shows once").toHaveCount(0);

  // A task without a chat of its own: its route is in the side panel, and the header keeps naming the open chat.
  await work(page, "t5").click();
  await expect(page.locator("#right .route")).toBeVisible();
  await expect(page.locator("#conv-head h1")).toHaveText("Write unit tests for ModuleLoader");
  await page.locator('#left [data-action="new-chat"]').first().click();
  await expect(page.locator("#route-slot")).toBeEmpty();
});

test("a chip in the composer never sends the message", async ({ page }) => {
  await start(page);
  await page.fill("#prompt", "not yet");
  const before = await page.locator("#msg-list .msg").count();
  for (const sel of [".effort-chip", ".autorun-chip", ".web-chip", ".tools-chip", ".overseer-chip"]) await page.locator(`#composer ${sel}`).click();
  await page.locator("#composer .effort-chip").click();
  await page.locator('#composer [data-action="effort-set"]').first().click();
  await expect(page.locator("#prompt")).toHaveValue("not yet");
  expect(await page.locator("#msg-list .msg").count()).toBe(before);
});

for (const scheme of ["dark", "light"] as const) {
  test(`phone: the work list is a screen of its own with a bottom bar (${scheme})`, async ({ page }) => {
    await start(page, scheme, PHONE);
    await expect(page.locator("#bottom-bar"), "the chat keeps the whole screen").toBeHidden();
    await page.locator('#conv-head [data-pane="left"]').click();
    await expect(page.locator("#left h1")).toHaveText("Work");
    await expect(page.locator("#bottom-bar button")).toHaveText(["Work", "Devices", "Studio", "Settings"]);
    const current = page.locator("#bottom-bar [aria-current]");
    await expect(current).toHaveText("Work");
    expect((await look(current)).bar?.contrast).toBeGreaterThanOrEqual(3);
    for (const b of await page.locator("#bottom-bar button").all()) expect((await b.boundingBox())!.height).toBeGreaterThanOrEqual(44);
    await work(page, "t2").click();
    await expect(page.locator("#conv-head h1")).toHaveText("Write unit tests for ModuleLoader");
    await expect(page.locator("#route-slot .route-text")).toContainText("Your turn.");
    await expect(page.locator("#route-slot .route-name").first()).toBeHidden();
    await page.locator('#conv-head [data-pane="left"]').click();
    for (const [name, title] of [["Devices", "Devices"], ["Studio", "Studio"], ["Settings", "Settings"]]) {
      await page.locator("#bottom-bar button", { hasText: name }).click();
      await expect(page.locator(".page-title:visible")).toHaveText(title);
      await expect(current).toHaveText(name);
    }
    await page.locator("#bottom-bar button", { hasText: "Work" }).click();
    await expect(page.locator("#left h1")).toBeVisible();
    expect(await page.evaluate(() => [document.scrollingElement!.scrollWidth, document.querySelector(".shell")!.scrollLeft])).toEqual([PHONE.width, 0]);
  });
}

// TESTS-01: the route never calls a task checked when no test ran, and a failing test needs you, by name.
for (const [name, size] of [["desktop", undefined], ["phone", PHONE]] as const) {
  test(`the route says what really happened with the tests (${name})`, async ({ page }) => {
    if (size) await page.setViewportSize(size);
    for (const [tests, words, state] of [["none", "No tests ran", "s-skip"], ["failed", "Tests failed", "s-failed"], ["passed", "Tests passed", "s-done"]]) {
      await page.goto(`/?demo&tests=${tests}`);
      await page.click("button.found-server");
      if (size) await page.locator('#conv-head [data-pane="left"]').click();
      const row = work(page, "t2");
      if (tests === "failed") await expect(row).toContainText("loads_twice");
      await row.click();
      await expect(page.locator("#route-slot .route-stop").nth(2)).toHaveClass(new RegExp(state));
      await expect(page.locator("#route-slot .route-text")).toContainText(words);
      await expect(page.locator("#route-slot")).not.toContainText(/checked/i);
    }
  });
}

// KG-03: a card that waits is the user's turn, also while the task is at its tests or its review.
for (const [name, size] of [["desktop", undefined], ["phone", PHONE]] as const) {
  test(`the route says that a card waits for you (${name})`, async ({ page }) => {
    if (size) await page.setViewportSize(size);
    await page.goto("/?demo&agents=card");
    await page.click("button.found-server");
    if (size) await page.locator('#conv-head [data-pane="left"]').click();
    await expect(page.locator("#left .work-group", { has: page.locator(".section-head", { hasText: "Needs you" }) }).locator('.work-row[data-id="t1"]')).toBeVisible();
    await work(page, "t1").click();
    const route = page.locator(".route:visible");
    await expect(route.locator(".route-stop").nth(4)).toHaveClass(/s-you/);
    await expect(route.locator(".route-text .attn")).toHaveText("Your turn.");
    await expect(route.locator('[aria-current="step"]')).toHaveCount(1);
    await expect(route.locator('[aria-current="step"]')).toContainText("Answer the card");
    await expect(route).not.toContainText("No tests ran");
  });
}

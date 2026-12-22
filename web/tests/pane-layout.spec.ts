import { test, expect, type Page } from "@playwright/test";

async function openDemo(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1700, height: 700 });
  await page.goto("/?demo");
  await page.click("button.found-server");
  await expect(page.locator("#left")).toBeVisible();
}

test.describe("Right pane and composer layout", () => {
  for (const tab of ["activity", "facts"]) {
    test(`${tab}: the header keeps its height and the content scrolls`, async ({ page }) => {
      await openDemo(page);
      await page.click(`[data-action="tab"][data-tab="${tab}"]`);
      const head = page.locator("#right .pane-head");
      await expect(head).toBeVisible();
      // The tab's content comes a moment after its header (the facts are fetched): measure the pane, not the old tab's list
      // or the "nothing yet" line.
      await expect(page.locator(`#right [role="tab"][data-tab="${tab}"]`)).toHaveAttribute("aria-selected", "true");
      await expect(page.locator("#right .pane-head + .facts-empty")).toHaveCount(0);
      const m = await page.evaluate(() => {
        const h = document.querySelector("#right .pane-head") as HTMLElement;
        const body = h.nextElementSibling as HTMLElement;
        return { headH: h.clientHeight, headNeeds: h.scrollHeight, overflowY: getComputedStyle(body).overflowY, bodyTop: body.getBoundingClientRect().top, headBottom: h.getBoundingClientRect().bottom };
      });
      expect(m.headNeeds).toBeLessThanOrEqual(m.headH);
      expect(m.overflowY).toBe("auto");
      expect(m.bodyTop).toBeGreaterThanOrEqual(m.headBottom - 1);
    });
  }

  test("facts: a long list can be scrolled to its end", async ({ page }) => {
    await openDemo(page);
    await page.setViewportSize({ width: 1700, height: 400 });
    await page.click('[data-action="tab"][data-tab="facts"]');
    const pane = page.locator(".facts-pane");
    await expect(pane).toBeVisible();
    const r = await pane.evaluate((el) => { el.scrollTop = el.scrollHeight; return { top: el.scrollTop, can: el.scrollHeight > el.clientHeight }; });
    expect(r.can).toBe(true);
    expect(r.top).toBeGreaterThan(0);
  });

  test("facts fields are styled like the access ones", async ({ page }) => {
    await openDemo(page);
    await page.click('[data-action="tab"][data-tab="facts"]');
    const bg = (sel: string) => page.locator(sel).first().evaluate((e) => getComputedStyle(e).backgroundColor);
    const a = await bg(".facts-search");
    const b = await bg(".fact-add input");
    expect(a).toBe(b);
    expect(a).not.toBe("rgba(0, 0, 0, 0)");
  });

  test("the Computer picker sits inside the message box", async ({ page }) => {
    await openDemo(page);
    await page.click("#left .new-chat");
    const box = async (sel: string) => page.locator(sel).first().evaluate((e) => { const r = e.getBoundingClientRect(); return { l: Math.round(r.left), r: Math.round(r.right) }; });
    const pick = await box(".pc-pick");
    const composer = await box("#composer");
    // LOOK-01: the picker is one of the chips in the box, no longer a row of its own above it.
    expect(pick.l).toBeGreaterThan(composer.l);
    expect(pick.r).toBeLessThan(composer.r);
  });
});

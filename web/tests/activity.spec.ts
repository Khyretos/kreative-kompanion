import { test, expect, type Page } from "@playwright/test";

async function openDemo(page: Page): Promise<void> {
  await page.goto("/?demo");
  await page.click("button.found-server");
  await expect(page.locator("#left")).toBeVisible();
}

test.describe("Activity tab demo", () => {
  test.beforeEach(async ({ page }) => {
    await openDemo(page);
    page.on("dialog", (d) => d.accept());
  });

  test("a step and its grant render as one card", async ({ page }) => {
    await page.click('[data-action="tab"][data-tab="activity"]');
    
    // The card details.act-card with text "Edit hyprland.lua" contains the text "allowed once"
    const card = page.locator("details.act-card").filter({ hasText: "Edit hyprland.lua" }).first();
    await expect(card).toBeVisible();
    await expect(card.locator("summary")).toContainText("Edit hyprland.lua");
    await expect(card.locator(".act-grant")).toContainText("allowed once · 10 min · removed after");

    // There is no separate card whose text is just the one-step grant
    await expect(page.locator(".act-note", { hasText: "one step" })).toHaveCount(0);

    await page.screenshot({ path: "test-results/activity-1280.png" });
  });

  test("the standalone always-allow grant has its own compact card", async ({ page }) => {
    await page.click('[data-action="tab"][data-tab="activity"]');
    
    await expect(page.locator(".act-note", { hasText: "always allow" })).toBeVisible();
  });

  test("a refused entry is a card like a step: header, dark body, footer", async ({ page }) => {
    await page.click('[data-action="tab"][data-tab="activity"]');
    const card = page.locator(".act-note.refused", { hasText: "kk-engine" });
    await expect(card).toBeVisible();
    await expect(card.locator(".act-head .act-ico")).toBeVisible();
    await expect(card.locator(".act-head .act-text")).toContainText("Refused /media/development/Software/kk-engine");
    await expect(card.locator(".act-head .chip.refused")).toHaveText("Refused");
    await expect(card.locator(".act-peek")).toHaveText("shell");
    await expect(card.locator(".act-foot")).toContainText("soucouyant");
    await expect(card.locator(".act-foot time")).toBeVisible();
    // The body is the same dark strip as a step's.
    const peek = await card.locator(".act-peek").evaluate((el) => getComputedStyle(el).backgroundColor);
    const stepPeek = await page.locator(".act-step:not(.act-note) .act-peek").first().evaluate((el) => getComputedStyle(el).backgroundColor);
    expect(peek).toBe(stepPeek);
  });

  test("failed only hides the done step", async ({ page }) => {
    await page.click('[data-action="tab"][data-tab="activity"]');
    
    await page.check("#activity-failed");
    await expect(page.locator("details.act-card", { hasText: "Edit hyprland.lua" })).toHaveCount(0);
    
    // "Read /etc/shadow" is visible
    await expect(page.locator("details.act-card", { hasText: "Read /etc/shadow" })).toBeVisible();
  });

  test("clicking a step shows its output", async ({ page }) => {
    await page.click('[data-action="tab"][data-tab="activity"]');
    const card = page.locator("details.act-card", { hasText: "Edit hyprland.lua" });
    await card.locator("summary").click();
    await expect(card.locator("figure.output.diff")).toBeVisible();
  });

  test("a step is a card like a fact: header, body and footer, and it opens and closes", async ({ page }) => {
    await page.click('[data-action="tab"][data-tab="activity"]');
    const card = page.locator(".act-step", { hasText: "Edit hyprland.lua" }).first();
    await expect(card.locator("summary .act-ico")).toBeVisible();
    await expect(card.locator(".act-foot")).toContainText("soucouyant");
    await expect(card.locator(".act-foot .act-kind")).toBeVisible();
    // The icon is a plain glyph in the card colour: no square behind it.
    const ico = await card.locator(".act-ico").evaluate((el) => ({ bg: getComputedStyle(el).backgroundColor, color: getComputedStyle(el).color }));
    expect(ico.bg).toBe("rgba(0, 0, 0, 0)");
    // Closed: the first line of the output; the whole output is hidden.
    await expect(card.locator(".act-peek")).toBeVisible();
    await expect(card.locator("figure.output")).toBeHidden();
    // Open: the whole output, no peek; the footer stays.
    await card.locator("summary").click();
    await expect(card.locator("figure.output")).toBeVisible();
    await expect(card.locator(".act-peek")).toBeHidden();
    await expect(card.locator(".act-foot")).toBeVisible();
    // Open again to minimise: back to the peek.
    await card.locator("summary").click();
    await expect(card.locator("figure.output")).toBeHidden();
    await expect(card.locator(".act-peek")).toBeVisible();
    // The peek opens it too.
    await card.locator(".act-peek").click();
    await expect(card.locator("figure.output")).toBeVisible();
  });
});

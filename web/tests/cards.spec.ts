import { test, expect } from "@playwright/test";

test.describe("PC Action Cards", () => {
  test.beforeEach(async ({ page }) => {
    await page.emulateMedia({ colorScheme: "dark" });
    await page.goto("/?demo");
    await page.click("button.found-server");
    await page.selectOption("#pc-machine", { label: "workstation" });
    await page.fill("#prompt", "install htop");
    await page.press("#prompt", "Enter");
  });

  test("an approval card has a coloured header by action type and says it needs approval", async ({ page }) => {
    const card = page.locator(".pc-action").last();
    
    // Check text content
    await expect(card.locator(".card-kind")).toContainText("Package / system");
    await expect(card.locator(".card-kind .need")).toHaveText("needs your approval");

    // A dark tint with the kind colour as the top edge (a left bar means selected), and bright text (Robin: no squinting).
    const edge = await card.locator(".card-kind").evaluate((el) => getComputedStyle(el).borderTopColor);
    const color = await card.locator(".card-kind").evaluate((el) => getComputedStyle(el).color);
    expect(edge).toBe("rgb(191, 78, 255)");
    expect(color).toBe("rgb(255, 255, 255)");
  });

  test("a colour changed in Settings shows at once", async ({ page }) => {
    // Open settings
    await page.click('[data-action="settings"]');
    await expect(page.locator("#settings")).toBeVisible();

    // Fill the label field (triggers change event)
    await page.fill("#card-label-system", "System");
    await page.keyboard.press("Tab");

    // Close settings
    await page.keyboard.press("Escape");
    await expect(page.locator("#settings")).toBeHidden();

    // Verify the card header updated immediately
    await expect(page.locator(".pc-action").last().locator(".card-kind")).toContainText("System");

    // Re-open settings and reset
    await page.click('[data-action="settings"]');
    await expect(page.locator("#settings")).toBeVisible();
    await page.click('[data-action="card-reset"]');
    await page.keyboard.press("Escape");
    await expect(page.locator("#settings")).toBeHidden();

    // Verify the original text is back
    await expect(page.locator(".pc-action").last().locator(".card-kind")).toContainText("Package / system");
  });
});

// AUDIT: a waiting card is three rows: header, the step with its computer, the buttons side by side.
for (const width of [390, 1280]) {
  test(`a waiting card is compact at ${width} px: one line for the step, one row of buttons`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await page.goto("/?demo");
    await page.click("button.found-server");
    await page.selectOption("#pc-machine", { label: "workstation" });
    await page.fill("#prompt", "show me every card type");
    await page.press("#prompt", "Enter");
    const card = page.locator(".pc-action.pending").first();
    await expect(card.locator(".pc-line code")).toHaveText("Cargo.toml");
    await expect(card.locator(".pc-line")).not.toContainText("`");
    await expect(card.locator(".pc-line")).toContainText("on workstation");
    await expect(card.locator(".chip")).toHaveCount(0); // the header badge already says it waits
    const tops = await card.locator(".actions .btn").evaluateAll((els) => els.map((e) => Math.round(e.getBoundingClientRect().top)));
    expect(tops).toHaveLength(3);
    expect(new Set(tops).size).toBe(1);
    expect((await card.boundingBox())!.height).toBeLessThan(140);
  });
}

test("Settings shows each card type's icon in front of its colour", async ({ page }) => {
  await page.goto("/?demo");
  await page.click("button.found-server");
  await page.click('[data-action="settings"]');
  const rows = page.locator(".card-kinds li");
  await expect(rows.first()).toBeVisible();
  const n = await rows.count();
  expect(n).toBeGreaterThan(3);
  await expect(page.locator(".card-kinds li .kind-ico svg")).toHaveCount(n);
  const box = await page.locator(".card-kinds li .kind-ico svg").first().boundingBox();
  expect(box!.width).toBeLessThan(18);
});

import { test, expect, type Page } from "@playwright/test";

// VISION-01: whether a model sees pictures is shown with how that is known, and an admin can say it or test it. A model
// behind an alias (OVMS "Coder" is a Qwen3.5 with a vision encoder) was wrongly treated as blind because of its name;
// that case is tested against a fake server in model_vision_tests.rs.
async function settings(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1500, height: 900 });
  await page.goto("/?demo");
  await page.click("button.found-server");
  await page.locator('[data-action="settings"]').first().click();
  await expect(page.locator(".providers-settings")).toBeVisible();
}

const row = (page: Page, model: string) => page.locator(`.model-row:has(code:text-is("${model}"))`);

test("VISION-01: each model says whether it sees pictures and how that is known", async ({ page }) => {
  await settings(page);
  await expect(row(page, "qwen3.5-9b")).toContainText("sees pictures · guessed from its name");
  await expect(row(page, "deepseek-chat")).toContainText("text only · guessed from its name");
  await expect(page.locator('.provider[data-provider="anthropic"] .model-row').first()).toContainText("sees pictures · guessed from its name");
});

test("VISION-01: an admin's word wins and automatic goes back to the guess", async ({ page }) => {
  await settings(page);
  const coder = row(page, "deepseek-chat");
  await coder.locator(".vis-select").selectOption("yes");
  await expect(coder).toContainText("sees pictures · set by you");
  await expect(coder.locator(".vis-select")).toHaveValue("yes");
  await coder.locator(".vis-select").selectOption("no");
  await expect(coder).toContainText("text only · set by you");
  await coder.locator(".vis-select").selectOption("auto");
  await expect(coder).toContainText("text only · guessed from its name");
});

test("VISION-01: Test shows the model pictures and keeps what it found", async ({ page }) => {
  await settings(page);
  const coder = row(page, "deepseek-chat");
  await coder.locator('[data-action="vis-test"]').click();
  await expect(coder).toContainText("sees pictures · tested with a picture");
  await expect(coder.locator(".chips .chip", { hasText: "tested with a picture" })).toHaveAttribute("title", /red: "Red"; green: "Green"/);
  // The admin's word still wins over the test.
  await coder.locator(".vis-select").selectOption("no");
  await expect(coder).toContainText("text only · set by you");
});

test("VISION-01: the controls fit a phone", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 800 });
  await page.goto("/?demo");
  await page.click("button.found-server");
  await page.locator('[data-action="pane"][data-pane="left"]').first().click().catch(() => undefined);
  await page.locator('[data-action="settings"]').first().click();
  const coder = row(page, "deepseek-chat");
  await expect(coder.locator(".vis-select")).toBeVisible();
  await expect(async () => {
    const box = (await coder.boundingBox())!;
    expect(box.x + box.width).toBeLessThanOrEqual(390 + 1);
    expect(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)).toBe(false);
  }).toPass({ timeout: 5000 });
});

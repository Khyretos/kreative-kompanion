import { test, expect, type Page } from "@playwright/test";

// SOLO-01: the first start finds the models on this computer.
async function open(page: Page, query: string): Promise<void> {
  await page.goto(`/?demo&${query}`);
  await page.click("button.found-server");
  await expect(page.getByRole("heading", { level: 1, name: "Pick a model" })).toBeVisible();
}

test("a found model is picked with the keyboard and fills the roles", async ({ page }) => {
  await open(page, "first=1");
  const models = page.getByRole("radio");
  await expect(models).toHaveCount(3);
  await expect(models.first()).toBeChecked();
  await models.first().focus();
  await page.keyboard.press("ArrowDown");
  await expect(page.getByRole("radio", { name: "gemma4:12b" })).toBeChecked();
  await expect(page.getByRole("radio", { name: "gemma4:12b" })).toBeFocused();
  await page.getByRole("button", { name: "Use this model" }).click();
  await expect(page.locator("#left")).toBeVisible();
  expect(await page.evaluate(() => (globalThis as { __kkFirst?: object }).__kkFirst)).toEqual({ server: "ollama", model: "gemma4:12b" });
});

test("nothing found: it says how, looks again, and can be skipped", async ({ page }) => {
  await open(page, "first=none");
  await expect(page.locator("#first-start")).toContainText("No models found on this computer");
  await expect(page.getByRole("button", { name: "Use this model" })).toHaveCount(0);
  await expect(page.locator(".first-steps li").first()).toHaveCSS("list-style-type", "decimal");
  await expect(page.getByRole("button", { name: "Look again" })).toHaveClass(/primary/);
  await page.getByRole("button", { name: "Look again" }).click();
  await expect(page.getByRole("radio")).toHaveCount(3);
  await page.getByRole("button", { name: "Skip for now" }).click();
  await expect(page.locator("#left")).toBeVisible();
});

test("the picked model is marked, and a phone needs no sideways scrolling", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, "first=1");
  const style = (n: number) => page.locator(".first-model").nth(n).evaluate((e) => { const c = getComputedStyle(e); return [c.backgroundColor, c.boxShadow !== "none", Number(c.fontWeight)]; });
  await expect(page.getByRole("radio").first()).toBeChecked();
  const [on, off] = [await style(0), await style(1)];
  expect(on[0]).not.toBe(off[0]);
  expect([on[1], off[1]]).toEqual([true, false]);
  expect(on[2]).toBeGreaterThan(off[2] as number);
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
});

test("a server without accounts, opened elsewhere, says where it works; here it has no Sign out", async ({ page }) => {
  const status = { name: "Kompanion", version: "1", setupNeeded: false, solo: true, user: null };
  await page.route("**/api/status", (r) => r.fulfill({ json: status }));
  await page.goto("/");
  await expect(page.locator(".connect-card")).toContainText("opens only on the computer it runs on");
  await expect(page.locator("input")).toHaveCount(0);
});

import { test, expect, type Page } from "@playwright/test";
import { openPage } from "./nav";

// PC-MODELS: the models of Ollama on another paired computer.
async function openModels(page: Page, query: string): Promise<void> {
  await page.goto(`/?demo${query}`);
  await page.click("button.found-server");
  await openPage(page, "settings");
  await expect(page.locator(".providers-settings")).toBeVisible();
}

test("Ollama on a paired computer is offered, used and removed", async ({ page }) => {
  await openModels(page, "&ollama=pc");
  const offer = page.locator(".pc-models li");
  await expect(offer).toContainText("Ollama runs on workstation");
  await offer.getByRole("button", { name: "Use its models" }).click();
  const own = page.locator('.provider[data-provider="ollama-on-workstation"]');
  await expect(own).toContainText("reached through its runner");
  await expect(own).toContainText("qwen3.5:9b");
  await expect(offer).toHaveCount(0);
  await expect(own.locator('[data-action="provider-edit"]'), "there is nothing to change").toHaveCount(0);
  // Its models can be picked like any other.
  await expect(page.locator('option[value="ollama-on-workstation::qwen3.5:9b"]').first()).toBeAttached();
  page.on("dialog", (d) => d.accept());
  await own.locator('[data-action="provider-remove"]').click();
  await expect(own).toHaveCount(0);
  await expect(offer).toHaveCount(1);
});

test("without one, the page says how to get it", async ({ page }) => {
  await openModels(page, "");
  await expect(page.locator(".pc-models")).toHaveCount(0);
  await expect(page.locator(".providers-settings")).toContainText("Pair it in Devices and start Ollama on it");
});

test("the settings page fits a phone", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await openModels(page, "&ollama=pc");
  await expect(page.locator(".pc-models li")).toBeVisible();
  await expect(async () => {
    expect(await page.locator("#settings").evaluate((e) => e.scrollWidth - e.clientWidth)).toBe(0);
  }).toPass();
});

import { test, expect, type Page } from "@playwright/test";
import { openPage } from "./nav";

// MCP-ADD: MCP servers the user adds in the app.
async function openMcp(page: Page): Promise<void> {
  await page.goto("/?demo");
  await page.click("button.found-server");
  await page.locator('[data-action="capabilities"]').first().click();
  await expect(page.locator("#caps-mcp")).toBeVisible();
}
const card = (page: Page, name: string) => page.locator(".caps-group:has(#caps-mcp) li.cap", { hasText: name });
const dialog = (page: Page) => page.locator("dialog.mcp-dialog");

test("a program is added only after its exact command is read and allowed", async ({ page }) => {
  await openMcp(page);
  await page.click('[data-action="mcp-add"]');
  await expect(page.locator("#mcp-name")).toBeFocused();
  await page.fill("#mcp-name", "Git");
  await page.selectOption("#mcp-machine", { label: "workstation" });
  await page.fill("#mcp-command", "uvx   mcp-server-git");
  await page.fill("#mcp-folder", "/home/ada/app");
  await dialog(page).getByRole("button", { name: "Next" }).click();
  await expect(dialog(page).locator("h2")).toHaveText("Let workstation run this command?");
  await expect(dialog(page).locator(".mcp-command")).toHaveText("uvx mcp-server-git");
  await expect(dialog(page)).toContainText("/home/ada/app");
  await expect(dialog(page).locator('[data-mcp="back"]'), "Enter does not allow it by accident").toBeFocused();
  // Back keeps what was typed.
  await dialog(page).locator('[data-mcp="back"]').click();
  await expect(page.locator("#mcp-folder")).toHaveValue("/home/ada/app");
  await page.fill("#mcp-command", "uvx mcp-server-git --verbose");
  await dialog(page).getByRole("button", { name: "Next" }).click();
  await expect(dialog(page).locator(".mcp-command")).toHaveText("uvx mcp-server-git --verbose");
  await dialog(page).locator('[data-mcp="allow"]').click();
  await expect(dialog(page)).toHaveCount(0);
  await expect(card(page, "Git").locator(".chip.state")).toHaveText("ok");
  await expect(card(page, "Git")).toContainText("on workstation: uvx mcp-server-git --verbose");
  await expect(card(page, "Git").locator('[data-action="mcp-edit"]')).toBeFocused();
});

test("an address is added, changed, switched off and removed", async ({ page }) => {
  await openMcp(page);
  await page.click('[data-action="mcp-add"]');
  await page.fill("#mcp-name", "Wiki");
  await page.check('[name="kind"][value="http"]');
  await expect(page.locator("#mcp-name"), "the name stays").toHaveValue("Wiki");
  await page.fill("#mcp-url", "wiki.example.com");
  await dialog(page).getByRole("button", { name: "Add" }).click();
  await expect(dialog(page).getByRole("alert")).toContainText("starts with https://");
  await page.fill("#mcp-url", "https://wiki.example.com/mcp");
  await page.fill("#mcp-token-env", "WIKI_TOKEN");
  await dialog(page).getByRole("button", { name: "Add" }).click();
  await expect(card(page, "Wiki")).toContainText("https://wiki.example.com/mcp");
  await card(page, "Wiki").getByRole("button", { name: "Turn off" }).click();
  await expect(card(page, "Wiki").locator(".chip.state")).toHaveText("off");
  await expect(card(page, "Wiki").getByRole("button", { name: "Check now" })).toHaveCount(0);
  await card(page, "Wiki").getByRole("button", { name: "Turn on" }).click();
  await card(page, "Wiki").getByRole("button", { name: "Change" }).click();
  await expect(page.locator("#mcp-token-env")).toHaveValue("WIKI_TOKEN");
  await page.fill("#mcp-name", "Team wiki");
  await dialog(page).getByRole("button", { name: "Save" }).click();
  await expect(card(page, "Team wiki")).toBeVisible();
  page.on("dialog", (d) => d.accept());
  await card(page, "Team wiki").getByRole("button", { name: "Remove" }).click();
  await expect(card(page, "Team wiki")).toHaveCount(0);
  await expect(page.locator('[data-action="mcp-add"]')).toBeFocused();
});

test("an added server is in a chat's Tools, one of the config file has no buttons", async ({ page }) => {
  await openMcp(page);
  await expect(card(page, "Stack Overflow").locator("button")).toHaveCount(0);
  await card(page, "Browser").getByRole("button", { name: "Check now" }).click();
  await expect(page.locator(".toast")).toContainText("Browser answers: 3 tools.");
  await page.locator('#left [data-action="new-chat"]').first().click();
  await page.locator('[data-action="tools-menu"]').click();
  await expect(page.locator('[role="menuitemcheckbox"][data-name="Browser"]')).toBeVisible();
});

test("the form fits a phone and Escape closes it", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 700 });
  await page.goto("/?demo");
  await page.click("button.found-server");
  await openPage(page, "capabilities");
  await page.click('[data-action="mcp-add"]');
  const box = await dialog(page).boundingBox();
  expect(box!.x).toBeGreaterThanOrEqual(0);
  expect(box!.x + box!.width).toBeLessThanOrEqual(390);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(true);
  await page.keyboard.press("Escape");
  await expect(dialog(page)).toHaveCount(0);
});

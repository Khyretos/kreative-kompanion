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
  await expect(page.getByRole("heading", { level: 1, name: "May it work on a computer?" })).toBeVisible();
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

test("after the model: a folder, then the first task, and the app opens on it", async ({ page }) => {
  await open(page, "first=1");
  await page.getByRole("button", { name: "Use this model" }).click();
  await expect(page.getByLabel("Folder", { exact: true })).toBeFocused();
  await page.keyboard.type("projects");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("alert")).toHaveText("Use a whole path, like /home/you/projects/app or C:\\Users\\you\\app.");
  await page.getByLabel("Folder", { exact: true }).fill("/home/robin/nowhere");
  await page.getByRole("button", { name: "Allow this folder" }).click();
  await expect(page.getByRole("alert")).toContainText("Folder not found");
  await expect(page.getByLabel("Folder", { exact: true })).toHaveValue("/home/robin/nowhere");
  await page.getByLabel("Folder", { exact: true }).fill("/home/robin/projects/kompanion/");
  await page.getByRole("button", { name: "Allow this folder" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "What should it do first?" })).toBeVisible();
  await expect(page.getByLabel("First task")).toBeFocused();
  // A long folder wraps: nothing in the card gets wider than the card.
  const wide = await page.locator("#first-work").evaluate((card) => {
    const code = card.querySelector("code")!, was = code.textContent;
    code.textContent = `/home/${"averylongname/".repeat(12)}app`;
    const over = card.scrollWidth - card.clientWidth;
    code.textContent = was;
    return over;
  });
  expect(wide).toBeLessThanOrEqual(0);
  await page.keyboard.type("Write a README");
  await page.getByRole("button", { name: "Start" }).click();
  // Not its row on the left: the demo task is done after 2 seconds, and then it leaves that list.
  await expect(page.locator("#messages")).toContainText("Started Write a README on workstation.");
  await expect(page.locator("h2, h1, h3", { hasText: "Write a README" }).first()).toBeVisible();
});

test("without a connected computer: the line to run, and it goes on by itself", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, "first=1&pc=none");
  await page.getByRole("button", { name: "Use this model" }).click();
  await expect(page.getByLabel("Install command")).toHaveValue(/^curl -fsSL http.*\/install\.sh \| sh -s -- DEMO-C0DE$/);
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
  await expect(page.getByLabel("Folder", { exact: true })).toBeVisible();
  await page.getByRole("button", { name: "Skip for now" }).click();
  await expect(page.locator("#conv-head")).toBeVisible();
});

test("Browse walks through the folders with the keyboard, and what is open is what gets allowed", async ({ page }) => {
  await open(page, "first=1");
  await page.getByRole("button", { name: "Use this model" }).click();
  const box = page.getByLabel("Folder", { exact: true }), browse = page.getByRole("button", { name: "Browse" });
  await browse.click();
  const list = page.locator(".first-folders");
  await expect(list.getByRole("button")).toHaveText(["Up to /home", "notes", "projects"]);
  await expect(box).toHaveValue("/home/robin");
  await expect(browse).toHaveAttribute("aria-expanded", "true");
  await list.getByRole("button", { name: "projects" }).focus();
  await page.keyboard.press("Enter");
  await expect(list.getByRole("button")).toHaveText(["Up to /home/robin", "my-engine", "kompanion"]);
  await expect(list.getByRole("button").first()).toBeFocused();
  await list.getByRole("button", { name: "kompanion" }).click();
  await expect(box).toHaveValue("/home/robin/projects/kompanion");
  await browse.click();
  await expect(list).toHaveCount(0);
  await expect(box).toHaveValue("/home/robin/projects/kompanion");
  // A folder that is not there says so, and what was typed stays.
  await box.fill("/home/robin/nowhere");
  await browse.click();
  await expect(page.getByRole("alert")).toContainText("that folder is not there");
  await expect(box).toHaveValue("/home/robin/nowhere");
  await box.fill("/home/robin/projects");
  await browse.click();
  await list.getByRole("button", { name: "my-engine" }).click();
  await expect(box).toHaveValue("/home/robin/projects/my-engine");
  await page.getByRole("button", { name: "Allow this folder" }).click();
  await expect(page.getByRole("heading", { level: 1, name: "What should it do first?" })).toBeVisible();
  await expect(page.locator(".connect-card code")).toHaveText("/home/robin/projects/my-engine");
});

test("a Windows PC gets its own line, for PowerShell", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page, "first=1&pc=never");
  await page.getByRole("button", { name: "Use this model" }).click();
  const line = page.getByLabel("Install command");
  await expect(line).toHaveValue(/^curl /);
  await page.getByRole("radio", { name: "Linux" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("radio", { name: "Windows" })).toBeChecked();
  await expect(page.getByRole("radio", { name: "Windows" })).toBeFocused();
  await expect(line).toHaveValue(/^& \(\[scriptblock\]::Create\(\(irm http.*\/install\.ps1\)\)\) DEMO-C0DE$/);
  await expect(page.locator(".first-start")).toContainText("not as administrator");
  await expect(page.locator(".first-start")).toContainText("A Mac can't run jobs yet.");
  expect(await page.evaluate(() => document.documentElement.scrollWidth - innerWidth)).toBeLessThanOrEqual(0);
});

test("a server without the program for Windows shows no line that would fail", async ({ page }) => {
  await open(page, "first=1&pc=never&windows=none");
  await page.getByRole("button", { name: "Use this model" }).click();
  await expect(page.getByLabel("Install command")).toBeVisible();
  await page.getByRole("radio", { name: "Windows" }).check();
  await expect(page.locator(".first-start")).toContainText("has no program for Windows PCs");
  await expect(page.getByLabel("Install command")).toHaveCount(0);
  await page.getByRole("radio", { name: "Linux" }).check();
  await expect(page.getByLabel("Install command")).toHaveValue(/^curl /);
});

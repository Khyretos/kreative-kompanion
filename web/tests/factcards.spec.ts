import { test, expect, type Page } from "@playwright/test";

// FACT-CARD: a fact is a card like a command: header (icon, name, edit, delete), a dark body (the first line while it
// is closed, the whole value formatted as what it is when opened) and a footer (kind, who and when, format, copy).
async function openBlenderFacts(page: Page, width = 1500): Promise<void> {
  await page.setViewportSize({ width, height: 900 });
  await page.goto("/?demo");
  await page.click("button.found-server");
  if (width < 768) await page.locator('[data-action="pane"][data-pane="left"]').first().click().catch(() => undefined);
  await page.locator('#left [data-action="open-chat"]', { hasText: "Blender scene" }).click();
  await page.click('[data-action="open-facts"]');
  await expect(page.locator('[role="tab"][data-tab="facts"]')).toHaveAttribute("aria-selected", "true");
  await expect(page.locator(".fact", { hasText: "Render settings" })).toBeVisible();
}

const card = (page: Page, name: string) => page.locator(".fact", { has: page.locator(".fact-key", { hasText: new RegExp(`^${name}$`) }) });
const open = async (page: Page, name: string) => {
  await card(page, name).locator("summary").click();
  await expect(card(page, name).locator("details")).toHaveAttribute("open", "");
};

test("a closed card shows its name and the first line, with the rest one click away", async ({ page }) => {
  await openBlenderFacts(page);
  const md = card(page, "Render settings");
  await expect(md.locator(".fact-key")).toHaveText("Render settings");
  // The first line says something ("Cycles", not "## Cycles"), and how many lines follow it.
  await expect(md.locator(".fact-peek .fact-value")).toHaveText("Cycles");
  await expect(md.locator(".fact-peek .fact-more")).toHaveText("+3 lines");
  await expect(md.locator(".fact-full")).toBeHidden();
  await expect(md.locator(".fact-foot")).toContainText("Set by you");
  const py = card(page, "Export script");
  await expect(py.locator(".fact-peek .fact-value")).toHaveText("import bpy");
  await expect(py.locator(".fact-peek .fact-more")).toHaveText("+1 line");
  // A plain note of two lines: one more.
  await expect(card(page, "Reminder").locator(".fact-peek .fact-more")).toHaveText("+1 line");
});

test("a card has a header, a dark body and a footer", async ({ page }) => {
  await openBlenderFacts(page);
  const c = card(page, "Redeploy");
  for (const part of [".fact-head", ".fact-peek", ".fact-foot"]) await expect(c.locator(part)).toBeVisible();
  const bg = (sel: string) => c.locator(sel).evaluate((e) => getComputedStyle(e).backgroundColor);
  expect(await bg(".fact-peek")).not.toBe(await c.evaluate((e) => getComputedStyle(e).backgroundColor));
  // The icon sits on the colour of its kind, like a command card's.
  await expect(c.locator(".fact-ico svg")).toHaveCount(1);
  // "Other" follows what the value is: a terminal for a command, a document for Markdown, the box for the rest.
  const glyph = (name: string) => card(page, name).locator(".fact-ico path").getAttribute("d");
  expect(await glyph("Redeploy")).toBe(await glyph("Export script"));
  expect(await glyph("Redeploy")).not.toBe(await glyph("Reminder"));
  expect(await c.locator(".fact-ico").evaluate((e) => getComputedStyle(e).backgroundColor)).not.toBe("rgba(0, 0, 0, 0)");
  await open(page, "Redeploy");
  for (const part of [".fact-head", ".fact-full", ".fact-foot"]) await expect(c.locator(part)).toBeVisible();
  await expect(c.locator(".fact-peek")).toBeHidden();
  expect(await c.locator(".fact-full").evaluate((e) => getComputedStyle(e).backgroundColor)).toBe(await bg(".fact-full"));
});

test("opened, the value is shown as what it is: Markdown, highlighted code in its language, plain words", async ({ page }) => {
  await openBlenderFacts(page);
  // Markdown is rendered.
  await open(page, "Render settings");
  const md = card(page, "Render settings").locator(".fact-md");
  await expect(md.locator("h2")).toHaveText("Cycles");
  await expect(md.locator("strong")).toHaveText("128");
  await expect(md.locator("li")).toHaveCount(2);
  await expect(md.locator("a")).toHaveAttribute("href", "https://docs.blender.org/manual");
  await expect(md.locator("code")).toHaveText("OptiX");
  await expect(card(page, "Render settings").locator(".fact-shape")).toHaveText("Markdown");
  // Code is highlighted, and the footer names its language.
  for (const [name, lang, token] of [["Export script", "python", ".hljs-keyword"], ["Redeploy", "bash", ""], ["Scene config", "json", ".hljs-attr"], ["Compose", "yaml", ".hljs-attr"]] as const) {
    await open(page, name);
    const full = card(page, name).locator(".fact-full");
    await expect(card(page, name).locator(".fact-shape")).toHaveText(lang);
    await expect(full).toHaveClass(/hljs/);
    // (Plain commands have no keywords to colour: bash is named by the footer and set in the code body.)
    if (token) expect(await full.locator(token).count(), `${name}: highlighted`).toBeGreaterThan(0);
  }
  // The fence is not shown, the code is.
  await expect(card(page, "Export script").locator(".fact-full")).not.toContainText("```");
  await expect(card(page, "Export script").locator(".fact-full")).toContainText('bpy.ops.export_scene.gltf(filepath="/tmp/scene.glb")');
  // Plain words keep their line breaks.
  await open(page, "Reminder");
  const plain = card(page, "Reminder").locator(".fact-plain");
  await expect(plain).toContainText("Ask Kees about the licence.");
  expect(await plain.evaluate((e) => getComputedStyle(e).whiteSpace)).toBe("pre-wrap");
  await expect(card(page, "Reminder").locator(".fact-shape")).toHaveText("Text");
});

test("a card opens from its name or its first line, closes again, and stays as you left it when the list is redrawn", async ({ page }) => {
  await openBlenderFacts(page);
  const c = card(page, "Compose");
  await c.locator(".fact-peek").click();
  await expect(c.locator("details")).toHaveAttribute("open", "");
  await c.locator("summary").click();
  await expect(c.locator("details")).not.toHaveAttribute("open", "");
  await c.locator("summary").click();
  // Adding a fact redraws the list: the opened card stays open and the others stay closed.
  const group = page.locator('.facts-group[data-scope="chat"]');
  await group.locator('input[name="key"]').fill("Another");
  await group.locator('input[name="value"]').fill("one more");
  await group.locator('button[type="submit"]').click();
  await expect(card(page, "Another")).toBeVisible();
  await expect(c.locator("details")).toHaveAttribute("open", "");
  await expect(card(page, "Reminder").locator("details")).not.toHaveAttribute("open", "");
});

test("Edit and Delete do not open the card, and Copy puts the raw value on the clipboard", async ({ page, context }) => {
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await openBlenderFacts(page);
  const c = card(page, "Redeploy");
  await c.locator('[data-action="fact-edit"]').click();
  await expect(page.locator("form.fact-edit")).toBeVisible();
  // The editor is a roomy mono box with the value as saved.
  await expect(page.locator('form.fact-edit textarea[name="value"]')).toHaveValue("docker compose up -d --no-deps kompanion\ndocker logs -f kompanion");
  await page.locator('form.fact-edit [data-action="fact-cancel"]').click();
  await expect(c.locator("details")).not.toHaveAttribute("open", "");
  await c.locator(".fact-copy").click();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe("docker compose up -d --no-deps kompanion\ndocker logs -f kompanion");
  await expect(c.locator("details")).not.toHaveAttribute("open", "");
});

test("the keyboard opens and closes a card, and a script in a fact is shown as text", async ({ page }) => {
  await openBlenderFacts(page);
  const summary = card(page, "Reminder").locator("summary");
  await summary.focus();
  await page.keyboard.press("Enter");
  await expect(card(page, "Reminder").locator("details")).toHaveAttribute("open", "");
  await page.keyboard.press("Space");
  await expect(card(page, "Reminder").locator("details")).not.toHaveAttribute("open", "");
  // Markup in a fact is never run.
  const group = page.locator('.facts-group[data-scope="chat"]');
  await group.locator('input[name="key"]').fill("Danger");
  await group.locator('input[name="value"]').fill("**bold** <img src=x onerror=window.__pwned=1> [x](javascript:alert(1))");
  await group.locator('button[type="submit"]').click();
  await open(page, "Danger");
  await expect(card(page, "Danger").locator(".fact-md strong")).toHaveText("bold");
  await expect(card(page, "Danger").locator(".fact-md img")).toHaveCount(0);
  await expect(card(page, "Danger").locator(".fact-md a[href^='javascript']")).toHaveCount(0);
  expect(await page.evaluate(() => (window as unknown as { __pwned?: number }).__pwned)).toBeUndefined();
});

for (const scheme of ["light", "dark"] as const) {
  test(`at 390 px the cards fit with long code, and read well (${scheme})`, async ({ page }) => {
    await page.emulateMedia({ colorScheme: scheme });
    await openBlenderFacts(page, 390);
    for (const name of ["Export script", "Redeploy", "Render settings", "Scene config"]) await open(page, name);
    await page.waitForFunction(() => document.getAnimations().length === 0);
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
    for (const name of ["Export script", "Redeploy", "Render settings"]) {
      const box = (await card(page, name).boundingBox())!;
      expect(box.x + box.width, name).toBeLessThanOrEqual(391);
    }
    // Text on the dark (or light) body stays readable.
    const ratio = await card(page, "Redeploy").locator(".fact-full").evaluate((e) => {
      const lum = (c: string) => {
        const [r, g, b] = (c.match(/\d+(\.\d+)?/g) ?? ["0", "0", "0"]).slice(0, 3).map(Number).map((v) => { const s = v / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; });
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      const st = getComputedStyle(e);
      const [a, b] = [lum(st.color), lum(st.backgroundColor)].sort((x, y) => y - x);
      return (a + 0.05) / (b + 0.05);
    });
    expect(ratio).toBeGreaterThanOrEqual(4.5);
    await expect(async () => { await card(page, "Redeploy").screenshot({ path: `test-results/fact-card-${scheme}.png`, timeout: 2000 }); }).toPass({ timeout: 10_000 });
  });
}

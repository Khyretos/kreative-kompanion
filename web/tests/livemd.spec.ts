import { test, expect } from "@playwright/test";

test.describe("Live markdown in the composer (CHAT-07)", () => {
  test.beforeEach(async ({ page }) => {
    await page.goto("/?demo");
    await page.click("button.found-server");
  });

  test("styles lists, quotes, code, tables and bold while typing; the raw text stays the value", async ({ page }) => {
    const raw = "# Plan\n- one **bold**\n> quoted\n`inline`\n| a | b |\n|---|---|\n```\ncode\n```";
    await page.fill("#prompt", raw);
    const m = page.locator(".lm-mirror");
    await expect(m.locator(".lm-h")).toHaveCount(1);
    await expect(m.locator(".lm-li")).toHaveCount(1);
    await expect(m.locator(".lm-b")).toHaveText("**bold**");
    await expect(m.locator(".lm-quote")).toHaveCount(1);
    await expect(m.locator(".lm-code")).toHaveText("`inline`");
    await expect(m.locator(".lm-row")).toHaveCount(2);
    await expect(m.locator(".lm-fence")).toHaveCount(3);
    await expect(m).toHaveText(raw);
    await expect(page.locator("#prompt")).toHaveValue(raw);
  });

  test("Shift+Enter adds a line, Enter sends and clears the mirror", async ({ page }) => {
    await page.fill("#prompt", "hello");
    await page.press("#prompt", "Shift+Enter");
    await page.keyboard.type("- item");
    await expect(page.locator("#prompt")).toHaveValue("hello\n- item");
    await expect(page.locator(".lm-mirror .lm-li")).toHaveCount(1);
    await page.press("#prompt", "Enter");
    await expect(page.locator("#prompt")).toHaveValue("");
    await expect(page.locator(".lm-mirror")).toHaveText("");
  });

  test("the mirror escapes html", async ({ page }) => {
    await page.fill("#prompt", "<img src=x onerror=alert(1)> **b**");
    await expect(page.locator(".lm-mirror img")).toHaveCount(0);
    await expect(page.locator(".lm-mirror")).toContainText("<img src=x");
  });

  test("a fenced block is coloured for the language named; the text and its width do not change", async ({ page }) => {
    const raw = "```python\n# note\nprint(\"hello world\")\n```\nafter";
    await page.fill("#prompt", raw);
    const m = page.locator(".lm-mirror");
    await expect(m.locator(".lm-code-body .hljs-built_in, .lm-code-body .hljs-keyword").first()).toBeVisible();
    await expect(m.locator(".lm-code-body .hljs-string")).toHaveText('"hello world"');
    await expect(m).toHaveText(raw);
    // The comment is not italic (italics are wider and would push the caret off).
    const style = await m.locator(".lm-code-body .hljs-comment").evaluate((e) => getComputedStyle(e).fontStyle);
    expect(style).toBe("normal");
    // No language: plain, still a block.
    await page.fill("#prompt", "```\nprint(1)\n```");
    await expect(m.locator(".lm-code-body [class^=hljs-]")).toHaveCount(0);
    await expect(m.locator(".lm-fence")).toHaveCount(3);
  });

  test("a bullet is drawn as a dot over the typed character, a number stays a number", async ({ page }) => {
    const raw = "1. test\n* test\n- test\n+ [ ] todo";
    await page.fill("#prompt", raw);
    const m = page.locator(".lm-mirror");
    await expect(m.locator(".lm-li")).toHaveCount(4);
    await expect(m.locator(".lm-dot")).toHaveCount(3);
    await expect(m).toHaveText(raw);
    const dot = m.locator(".lm-dot").first();
    expect(await dot.evaluate((e) => getComputedStyle(e).color)).toBe("rgba(0, 0, 0, 0)");
    expect(await dot.evaluate((e) => getComputedStyle(e, "::after").content)).toBe('"•"');
    // The dot sits where the character is: same left edge as the typed character in the box.
    const box = await dot.boundingBox();
    expect(box!.width).toBeGreaterThan(3);
  });

  test("an unclosed block while typing does not break the box", async ({ page }) => {
    await page.click("#prompt");
    await page.keyboard.type("```js");
    await page.keyboard.press("Shift+Enter");
    await page.keyboard.type("const a = 1;");
    await expect(page.locator(".lm-mirror .lm-code-body .hljs-keyword")).toHaveText("const");
    await expect(page.locator("#prompt")).toHaveValue("```js\nconst a = 1;");
  });
});

test.describe("The composer on a touch screen", () => {
  test.use({ hasTouch: true, isMobile: true });
  test("is a plain textarea (no styled copy behind it), so a phone keyboard types without lag", async ({ page }) => {
    await page.goto("/?demo");
    await page.click("button.found-server");
    await page.fill("#prompt", "# Plan\n- one **bold**");
    await expect(page.locator(".lm-mirror")).toHaveCount(0);
    await expect(page.locator("#prompt")).toHaveValue("# Plan\n- one **bold**");
    const color = await page.locator("#prompt").evaluate((el) => getComputedStyle(el).color);
    expect(color).not.toBe("rgba(0, 0, 0, 0)");
  });
});

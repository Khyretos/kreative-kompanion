import { test, expect, type Page } from "@playwright/test";

async function openDemo(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1500, height: 800 });
  await page.goto("/?demo");
  await page.click("button.found-server");
  await expect(page.locator("#left")).toBeVisible();
}

test.describe("UI polish", () => {
  test("each chat keeps its own unsent text", async ({ page }) => {
    await openDemo(page);
    await page.click("#left .new-chat");
    await page.fill("#prompt", "draft for the new chat");
    await page.locator('#left [data-action="open-chat"]', { hasText: "Blender scene" }).click();
    await expect(page.locator("#prompt")).toHaveValue("");
    await page.fill("#prompt", "draft for blender");
    await page.click("#left .new-chat");
    await expect(page.locator("#prompt")).toHaveValue("draft for the new chat");
    await page.locator('#left [data-action="open-chat"]', { hasText: "Blender scene" }).click();
    await expect(page.locator("#prompt")).toHaveValue("draft for blender");
  });

  test("a long first message is a long title, not one cut at 40", async ({ page }) => {
    await openDemo(page);
    await page.click("#left .new-chat");
    const text = "Please check how the sidebar headers and the toasts are drawn in the app today";
    await page.fill("#prompt", text);
    await page.press("#prompt", "Enter");
    await expect(page.locator(".conv-title h1")).toHaveText(text);
    // One line: the header is as tall as with a short title; the whole title is on hover.
    await expect(page.locator(".conv-title h1")).toHaveAttribute("title", text);
    const lines = await page.locator(".conv-title h1").evaluate((e) => Math.round(e.getBoundingClientRect().height / parseFloat(getComputedStyle(e).lineHeight)));
    expect(lines).toBe(1);
  });

  test("a Settings change shows a closeable toast in the corner", async ({ page }) => {
    await openDemo(page);
    await page.locator('[data-action="settings"]').first().click();
    await page.locator("#voice-input").click();
    const toast = page.locator("#toasts .toast", { hasText: "Saved" });
    await expect(toast).toBeVisible();
    await expect(toast.locator(".toast-ico svg.fa")).toHaveCount(1);
    const box = await toast.boundingBox();
    const vp = page.viewportSize()!;
    expect(box!.x + box!.width).toBeGreaterThan(vp.width - 40);
    expect(box!.y).toBeGreaterThan(vp.height / 2);
    await toast.locator(".toast-x").click();
    await expect(page.locator("#toasts .toast", { hasText: "Saved" })).toHaveCount(0);
  });

  test("checkboxes are a readable size", async ({ page }) => {
    await openDemo(page);
    await page.locator('[data-action="settings"]').first().click();
    const box = await page.locator("#voice-input").boundingBox();
    expect(box!.width).toBeGreaterThanOrEqual(18);
    expect(box!.height).toBeGreaterThanOrEqual(18);
  });

  test("the message box grows with its lines and shrinks back, the list never scrolls sideways", async ({ page }) => {
    await openDemo(page);
    await page.click("#left .new-chat");
    const h = () => page.locator("#prompt").evaluate((e) => (e as HTMLElement).clientHeight);
    const one = await h();
    await page.click("#prompt");
    await page.keyboard.type("a");
    await page.keyboard.press("Shift+Enter");
    await page.keyboard.type("b");
    await page.keyboard.press("Shift+Enter");
    await page.keyboard.type("c");
    const three = await h();
    expect(three).toBeGreaterThan(one + 30);
    await page.fill("#prompt", "");
    await page.keyboard.type("x");
    expect(await h()).toBe(one);
    const ox = await page.locator(".messages").evaluate((e) => getComputedStyle(e).overflowX);
    expect(ox).toBe("hidden");
  });

  test("the sidebar headers carry an icon", async ({ page }) => {
    await openDemo(page);
    for (const name of ["Projects", "Chats"]) {
      // A fold arrow and the section's own icon.
      await expect(page.locator(".nav .label", { hasText: name }).locator("svg.icon")).toHaveCount(2);
    }
  });

  test("the picture viewer uses the whole window and grows a small picture to fill it", async ({ page }) => {
    await openDemo(page);
    await page.click("#left .new-chat");
    const b64 = await page.evaluate(() => {
      const c = document.createElement("canvas");
      c.width = 800; c.height = 60;
      const g = c.getContext("2d")!;
      g.fillStyle = "#c33"; g.fillRect(0, 0, 800, 60);
      return c.toDataURL("image/png").split(",")[1];
    });
    // The demo has no file server: serve the picture the chat links to.
    await page.route("**/api/chats/*/files/*", (route) => route.fulfill({ status: 200, contentType: "image/png", body: Buffer.from(b64, "base64") }));
    await page.setInputFiles("#attach-input", [{ name: "wide.png", mimeType: "image/png", buffer: Buffer.from(b64, "base64") }]);
    await page.fill("#prompt", "look");
    await page.press("#prompt", "Enter");
    const thumb = page.locator("article.msg.user").last().locator(".attach-sent .attach-img");
    await expect(thumb).toHaveCount(1);
    await thumb.click();
    const stage = page.locator("dialog.lightbox .img-stage");
    await expect(stage).toHaveAttribute("data-state", "ready");
    const vp = page.viewportSize()!;
    const st = (await stage.boundingBox())!;
    // About three quarters of the window: big, with room around it to click out of.
    expect(st.width).toBeGreaterThan(vp.width * 0.65);
    expect(st.width).toBeLessThan(vp.width * 0.8);
    const img = (await page.locator("dialog.lightbox .img-layer img").boundingBox())!;
    expect(img.width).toBeGreaterThan(st.width * 0.95);
    expect(img.width).toBeGreaterThan(900);
  });

  test("step cards carry a Font Awesome icon that says what the step is", async ({ page }) => {
    await openDemo(page);
    await page.selectOption("#pc-machine", { label: "workstation" });
    await page.fill("#prompt", "show me command cards");
    await page.press("#prompt", "Enter");
    await expect(page.locator("#messages details.step-card")).toHaveCount(4);
    await expect(page.locator("#msg-list .caret")).toHaveCount(0, { timeout: 15_000 });
    const cards = page.locator("#messages details.step-card");
    for (let i = 0; i < 4; i++) await expect(cards.nth(i).locator(".step-head .step-ico svg.fa")).toHaveCount(1);
    // Not all the same glyph: the icon follows the kind and the state of the step.
    const shapes = await cards.evaluateAll((els) => els.map((e) => e.querySelector(".step-ico path")?.getAttribute("d")?.slice(0, 40)));
    expect(new Set(shapes).size).toBeGreaterThan(1);
  });
});

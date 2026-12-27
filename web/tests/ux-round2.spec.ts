import { test, expect, type Page } from "@playwright/test";
import { readFileSync } from "node:fs";

// UX-ROUND2: foldable sidebar headers, undo and redo in the message box, zoom, the message and picture menus with
// reactions, step cards with a state icon, an editable title, a working Export and a stopping agent that explains itself.
const PNG = Buffer.from("iVBORw0KGgoAAAANSUhEUgAAAEAAAAAwCAIAAAAuKetIAAAAQ0lEQVR42u3PQQkAAAgEsItmGtMZ0gp+hcEKLF3zWgQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQEBAQErhbpB9jiDf0KyAAAAABJRU5ErkJggg==", "base64");

async function openDemo(page: Page, query = "demo", width = 1500, height = 900): Promise<void> {
  await page.setViewportSize({ width, height });
  await page.goto(`/?${query}`);
  await page.click("button.found-server");
  await expect(page.locator("#left")).toBeAttached(); // on a phone the chat shows first
}

async function answeredChat(page: Page): Promise<void> {
  await openDemo(page);
  await page.click('[data-action="new-chat"]');
  await page.fill("#prompt", "hello there");
  await page.press("#prompt", "Enter");
  await expect(page.locator("#msg-list .msg.orchestrator")).toHaveCount(1);
  await expect(page.locator("#msg-list .caret")).toHaveCount(0, { timeout: 15_000 });
}

const fold = (page: Page, section: string) => page.locator(`#left [data-action="nav-fold"][data-section="${section}"]`);

test.describe("sidebar headers", () => {
  test("Pinned, Projects and Chats fold their lists, show a count while folded, and stay folded after a reload", async ({ page }) => {
    await openDemo(page);
    const row = page.locator("#left .chat-row").first();
    await row.hover();
    await row.locator(".chat-more").click();
    await page.locator('#left .menu [data-action="chat-pin"]').click();
    await expect(fold(page, "pinned")).toBeVisible();
    for (const section of ["pinned", "projects", "chats"]) {
      await expect(fold(page, section)).toHaveAttribute("aria-expanded", "true");
      await fold(page, section).click();
      await expect(fold(page, section)).toHaveAttribute("aria-expanded", "false");
      await expect(fold(page, section).locator(".nav-count")).toBeVisible();
    }
    await expect(page.locator("#left ul.projects")).toHaveCount(0);
    await expect(page.locator("#left .nav .chat-row")).toHaveCount(0);
    // Open one again: its list is back, the others stay folded.
    await fold(page, "chats").click();
    await expect(page.locator("#left .nav .chat-row").first()).toBeVisible();
    await expect(fold(page, "projects")).toHaveAttribute("aria-expanded", "false");
    await page.reload();
    await page.click("button.found-server");
    await expect(fold(page, "projects")).toHaveAttribute("aria-expanded", "false");
    await expect(fold(page, "chats")).toHaveAttribute("aria-expanded", "true");
  });

  test("New project opens the Projects list again when it was folded", async ({ page }) => {
    await openDemo(page);
    await fold(page, "projects").click();
    await page.click("#new-project-btn");
    await expect(fold(page, "projects")).toHaveAttribute("aria-expanded", "true");
    await expect(page.locator("#new-project-form")).toBeVisible();
  });

  test("a header works from the keyboard", async ({ page }) => {
    await openDemo(page);
    await fold(page, "chats").focus();
    await page.keyboard.press("Enter");
    await expect(fold(page, "chats")).toHaveAttribute("aria-expanded", "false");
    await expect(fold(page, "chats")).toBeFocused();
    await page.keyboard.press("Space");
    await expect(fold(page, "chats")).toHaveAttribute("aria-expanded", "true");
  });
});

test.describe("message box undo", () => {
  test("Ctrl+Z brings back what was deleted, Ctrl+Y and Ctrl+Shift+Z delete it again", async ({ page }) => {
    await openDemo(page);
    await page.click("#left .new-chat");
    const box = page.locator("#prompt");
    await box.click();
    await page.keyboard.type("alpha beta gamma");
    // Part of it deleted by accident: one Ctrl+Z puts all of it back.
    for (let i = 0; i < 5; i++) await page.keyboard.press("Backspace");
    await expect(box).toHaveValue("alpha beta ");
    await page.keyboard.press("Control+z");
    await expect(box).toHaveValue("alpha beta gamma");
    await page.keyboard.press("Control+y");
    await expect(box).toHaveValue("alpha beta ");
    // Typing is undone a word at a time.
    await page.keyboard.press("Control+z");
    await page.keyboard.press("Control+z");
    await expect(box).toHaveValue("alpha beta");
    await page.keyboard.press("Control+Shift+z");
    await expect(box).toHaveValue("alpha beta gamma");
    // Everything deleted at once.
    await page.keyboard.press("Control+a");
    await page.keyboard.press("Delete");
    await expect(box).toHaveValue("");
    await page.keyboard.press("Control+z");
    await expect(box).toHaveValue("alpha beta gamma");
  });

  test("a draft that comes back starts its own undo list, and sending starts over", async ({ page }) => {
    await openDemo(page);
    await page.click("#left .new-chat");
    const box = page.locator("#prompt");
    await box.click();
    await page.keyboard.type("draft for the new chat");
    await page.locator('#left [data-action="open-chat"]', { hasText: "Blender scene" }).click();
    await page.click("#left .new-chat");
    await expect(box).toHaveValue("draft for the new chat");
    await box.click();
    await page.keyboard.press("End");
    await page.keyboard.type("!!!");
    await expect(box).toHaveValue("draft for the new chat!!!");
    await page.keyboard.press("Control+z");
    await expect(box).toHaveValue("draft for the new chat");
    await page.keyboard.press("Control+z");
    await expect(box).toHaveValue("draft for the new chat"); // the loaded draft is the start of the list
    await page.keyboard.press("Enter");
    await expect(box).toHaveValue("");
    await page.keyboard.press("Control+z");
    await expect(box).toHaveValue(""); // a sent message does not come back through Undo
  });
});

test.describe("zoom", () => {
  const size = (page: Page) => page.evaluate(() => getComputedStyle(document.documentElement).fontSize);

  test("Ctrl plus, minus and 0, and Ctrl+scroll, resize everything and it is remembered", async ({ page }) => {
    await openDemo(page);
    expect(await size(page)).toBe("16px");
    await page.keyboard.press("Control+=");
    expect(await size(page)).toBe("18.4px");
    await page.keyboard.press("Control+-");
    await page.keyboard.press("Control+-");
    expect(await size(page)).toBe("13.6px");
    await page.keyboard.press("Control+0");
    expect(await size(page)).toBe("16px");
    await page.keyboard.down("Control");
    await page.mouse.wheel(0, -120);
    await page.keyboard.up("Control");
    await expect.poll(() => size(page)).toBe("18.4px");
    await expect(page.locator(".toast:not(.leaving)", { hasText: "Text size 115%" })).toBeVisible();
    // Layout still fits, with no sideways scroll, at the biggest size.
    for (let i = 0; i < 8; i++) await page.keyboard.press("Control+=");
    expect(await size(page)).toBe("32px");
    expect(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)).toBe(false);
    await page.keyboard.press("Control+0");
    await page.keyboard.press("Control+=");
    await page.reload();
    await page.click("button.found-server");
    expect(await size(page)).toBe("18.4px");
  });

  test("the size note can be turned off in Settings > Appearance", async ({ page }) => {
    await openDemo(page);
    await page.keyboard.press("Control+=");
    await expect(page.locator(".toast:not(.leaving)", { hasText: "Text size 115%" })).toBeVisible();
    await page.locator('[data-action="settings"]').first().click();
    const box = page.locator("#zoom-note");
    await expect(box).toBeChecked();
    await box.uncheck();
    await page.locator(".toast").evaluateAll((els) => els.forEach((e) => e.remove()));
    await page.click('[data-action="zoom-in"]');
    expect(await size(page)).toBe("20.8px");
    await page.waitForTimeout(300);
    await expect(page.locator(".toast", { hasText: "Text size" })).toHaveCount(0);
    // Remembered, and back on when ticked.
    await page.reload();
    await page.click("button.found-server");
    await page.locator('[data-action="settings"]').first().click();
    await expect(page.locator("#zoom-note")).not.toBeChecked();
    await page.locator("#zoom-note").check();
    await page.click('[data-action="zoom-out"]');
    await expect(page.locator(".toast:not(.leaving)", { hasText: "Text size 115%" })).toBeVisible();
  });

  test("Settings > Appearance has the same size buttons", async ({ page }) => {
    await openDemo(page);
    await page.locator('[data-action="settings"]').first().click();
    const out = page.locator("#zoom-value");
    await expect(out).toHaveText("100%");
    await page.click('[data-action="zoom-in"]');
    await expect(out).toHaveText("115%");
    expect(await size(page)).toBe("18.4px");
    await page.click('[data-action="zoom-out"]');
    await page.click('[data-action="zoom-out"]');
    await expect(out).toHaveText("85%");
    await page.click('[data-action="zoom-reset"]');
    await expect(out).toHaveText("100%");
    expect(await size(page)).toBe("16px");
  });
});

test.describe("message menus and reactions", () => {
  test("the smiley gives a reaction under the message; clicking it again takes it back", async ({ page }) => {
    await answeredChat(page);
    const answer = page.locator("#msg-list .msg.orchestrator").last();
    await answer.hover();
    await answer.locator('[data-action="msg-react-pick"]').first().click();
    const menu = page.locator(".pop-menu");
    await expect(menu).toBeVisible();
    await expect(menu.locator(".pop-emoji-btn")).toHaveCount(16);
    await menu.locator('.pop-emoji-btn[data-emoji="👍"]').click();
    await expect(menu).toHaveCount(0);
    const chip = answer.locator(".msg-reactions .reaction", { hasText: "👍" });
    await expect(chip).toHaveCount(1);
    await expect(chip).toHaveClass(/mine/);
    await expect(chip.locator(".count")).toHaveText("1");
    await expect(chip).toHaveAttribute("aria-pressed", "true");
    await chip.click();
    await expect(answer.locator(".msg-reactions")).toHaveCount(0);
  });

  test("the … menu has quick reactions on top, then copy, Markdown, quote, link, and your own message's Edit", async ({ page, context }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await answeredChat(page);
    const mine = page.locator("#msg-list .msg.user").last();
    await mine.hover();
    await mine.locator('[data-action="msg-more"]').click();
    const menu = page.locator(".pop-menu");
    await expect(menu.locator(".pop-emoji-btn")).toHaveCount(6);
    await expect(menu.locator(".pop-emoji-btn").first()).toHaveText("🦦");
    await expect(menu.locator(".pop-item")).toHaveText(["Copy message", "Copy message as Markdown", "Quote in reply", "Copy link to message", "Edit and resend"]);
    await menu.getByRole("menuitem", { name: "Copy message as Markdown" }).click();
    await expect(menu).toHaveCount(0);
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe("hello there");
    await mine.locator('[data-action="msg-more"]').click();
    await page.locator(".pop-menu").getByRole("menuitem", { name: "Copy link to message" }).click();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toMatch(/#chat=[\w-]+&msg=[\w-]+$/);
    await mine.locator('[data-action="msg-more"]').click();
    await page.locator(".pop-menu").getByRole("menuitem", { name: "Quote in reply" }).click();
    await expect(page.locator("#prompt")).toHaveValue("> hello there\n\n");
    await expect(page.locator("#prompt")).toBeFocused();
    // A reaction from the quick row; the answer has no Edit but has Regenerate.
    const answer = page.locator("#msg-list .msg.orchestrator").last();
    await answer.hover();
    await answer.locator('[data-action="msg-more"]').click();
    await expect(page.locator(".pop-menu .pop-item")).toContainText(["Copy message", "Copy message as Markdown", "Quote in reply", "Copy link to message", "Regenerate this answer"]);
    await page.locator('.pop-menu .pop-emoji-btn[data-emoji="🎉"]').click();
    await expect(answer.locator(".reaction", { hasText: "🎉" })).toHaveClass(/mine/);
  });

  test("Escape and a click outside close a menu; Escape gives the focus back to its button", async ({ page }) => {
    await answeredChat(page);
    const answer = page.locator("#msg-list .msg.orchestrator").last();
    await answer.hover();
    const more = answer.locator('[data-action="msg-more"]');
    await more.click();
    await expect(page.locator(".pop-menu")).toBeVisible();
    await expect(more).toHaveAttribute("aria-expanded", "true");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Escape");
    await expect(page.locator(".pop-menu")).toHaveCount(0);
    await expect(more).toBeFocused();
    await more.click();
    await page.locator("#conv-head h1").click();
    await expect(page.locator(".pop-menu")).toHaveCount(0);
    // A second click on the same button closes it too.
    await more.click();
    await more.click();
    await expect(page.locator(".pop-menu")).toHaveCount(0);
  });

  test("a menu stays on screen at the edge of a small window", async ({ page }) => {
    await openDemo(page, "demo", 390, 700);
    await page.locator('[data-action="pane"][data-pane="left"]').first().click().catch(() => undefined);
    await page.click('[data-action="new-chat"]');
    await page.fill("#prompt", "hello there");
    await page.press("#prompt", "Enter");
    await expect(page.locator("#msg-list .msg.orchestrator")).toHaveCount(1);
    await expect(page.locator("#msg-list .caret")).toHaveCount(0, { timeout: 15_000 });
    await page.locator("#msg-list .msg.orchestrator").last().locator('[data-action="msg-more"]').click();
    const box = (await page.locator(".pop-menu").boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(390);
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(700);
  });
});

test.describe("pictures", () => {
  async function blender(page: Page): Promise<void> {
    await page.route("**/api/chats/*/files/*.png", (r) => r.fulfill({ contentType: "image/png", body: PNG }));
    await openDemo(page);
    await page.locator('#left [data-action="open-chat"]', { hasText: "Blender scene" }).click();
    await expect(page.locator(".msg .body figure.media")).toHaveCount(1);
  }

  test("a picture has a … menu: react to its message, open it, copy it, save it", async ({ page }) => {
    await blender(page);
    const fig = page.locator(".msg .body figure.media");
    await fig.hover();
    await fig.locator(".pic-more").click();
    const menu = page.locator(".pop-menu");
    await expect(menu.locator(".pop-emoji-btn")).toHaveCount(6);
    await expect(menu.locator(".pop-item")).toHaveText(["Open picture", "Copy picture", "Save picture"]);
    await menu.locator('.pop-emoji-btn[data-emoji="❤️"]').click();
    await expect(page.locator(".msg:has(figure.media) .reaction", { hasText: "❤️" })).toHaveClass(/mine/);
    await fig.hover();
    await fig.locator(".pic-more").click();
    await page.locator(".pop-menu").getByRole("menuitem", { name: "Open picture" }).click();
    await expect(page.locator("dialog.lightbox")).toBeVisible();
  });

  test("the viewer is about three quarters of the window, and Esc or a click outside closes it", async ({ page }) => {
    await blender(page);
    const vp = page.viewportSize()!;
    await page.locator(".msg .body figure.media img").click();
    const dialog = page.locator("dialog.lightbox");
    await expect(dialog).toBeVisible();
    const box = (await dialog.boundingBox())!;
    expect(box.width / vp.width).toBeGreaterThan(0.72);
    expect(box.width / vp.width).toBeLessThan(0.84);
    expect(box.height / vp.height).toBeGreaterThan(0.72);
    expect(box.height / vp.height).toBeLessThan(0.84);
    // Room around it: there is backdrop to click on.
    expect(box.x).toBeGreaterThan(vp.width * 0.08);
    await page.keyboard.press("Escape");
    await expect(dialog).toHaveCount(0);
    await page.locator(".msg .body figure.media img").click();
    await expect(dialog).toBeVisible();
    await page.mouse.click(10, 10);
    await expect(dialog).toHaveCount(0);
  });

  test("on a phone the viewer stays big", async ({ page }) => {
    await page.route("**/api/chats/*/files/*.png", (r) => r.fulfill({ contentType: "image/png", body: PNG }));
    await openDemo(page, "demo", 390, 800);
    await page.locator('[data-action="pane"][data-pane="left"]').first().click().catch(() => undefined);
    await page.locator('#left [data-action="open-chat"]', { hasText: "Blender scene" }).click();
    await page.locator(".msg .body figure.media img").click();
    const box = (await page.locator("dialog.lightbox").boundingBox())!;
    expect(box.width).toBeGreaterThan(390 * 0.9);
  });
});

test.describe("step cards", () => {
  test("the left icon is the kind of step whatever its state; the right one is the state, with the words as its tooltip", async ({ page }) => {
    await openDemo(page);
    await page.selectOption("#pc-machine", { label: "workstation" });
    await page.fill("#prompt", "show me command cards");
    await page.press("#prompt", "Enter");
    const cards = page.locator("#messages details.step-card");
    await expect(cards).toHaveCount(4);
    await expect(page.locator("#msg-list .caret")).toHaveCount(0, { timeout: 15_000 });
    // No state words on the right any more.
    await expect(page.locator("#messages details.step-card .chip.done, #messages details.step-card .chip.failed")).toHaveCount(0);
    const failed = page.locator('#messages details.step-card[data-state="failed"]');
    await expect(failed.locator(".step-status.failed")).toHaveAttribute("title", "failed");
    await expect(failed.locator(".step-status.failed")).toHaveText("");
    // The failed step keeps its kind icon on the left; the cross is on the right.
    const left = await failed.locator(".step-ico path").getAttribute("d");
    const right = await failed.locator(".step-status path").getAttribute("d");
    expect(left).not.toBe(right);
    // Each kind has its own colour on its icon.
    const colours = await cards.evaluateAll((els) => els.map((e) => getComputedStyle(e.querySelector(".step-ico")!).color));
    expect(new Set(colours).size).toBeGreaterThan(1);
    // ... and no square behind it.
    expect(await cards.first().locator(".step-ico").evaluate((e) => getComputedStyle(e).backgroundColor)).toBe("rgba(0, 0, 0, 0)");
    // Green tick for done, a spinner for the running one.
    const done = page.locator('#messages details.step-card[data-state="done"]').first();
    await expect(done.locator(".step-status.done")).toHaveAttribute("title", "done");
    expect(await done.locator(".step-status").evaluate((e) => getComputedStyle(e).color)).not.toBe(await done.locator(".step-time").evaluate((e) => getComputedStyle(e).color));
    await expect(page.locator('#messages details.step-card[data-state="running"] .step-status.busy')).toHaveAttribute("title", /running/);
    // The icon is the same one before and after a state change: the left icon of the running card.
    await expect(page.locator('#messages details.step-card[data-state="running"] .step-ico svg.fa')).toHaveCount(1);
  });

  test("a running task's progress does not draw the message and its step cards again", async ({ page }) => {
    await openDemo(page);
    await page.selectOption("#pc-machine", { label: "workstation" });
    await page.fill("#prompt", "show me command cards");
    await page.press("#prompt", "Enter");
    await expect(page.locator("#messages details.step-card")).toHaveCount(4);
    await expect(page.locator("#msg-list .caret")).toHaveCount(0, { timeout: 15_000 });
    // The demo's running tasks tick every 1.2 s; before, each tick replaced the whole reply.
    await page.locator("#messages details.step-card").first().evaluate((e) => { (window as unknown as { kept: Element }).kept = e; });
    await page.waitForTimeout(3_000);
    expect(await page.evaluate(() => (window as unknown as { kept: Element }).kept.isConnected)).toBe(true);
  });
});

test.describe("chat title", () => {
  const h1 = (page: Page) => page.locator("#conv-head h1");

  test("the pencil edits the title: Enter saves it in the header and the sidebar, Escape puts it back", async ({ page }) => {
    await openDemo(page);
    await page.locator('#left [data-action="open-chat"]', { hasText: "Blender scene" }).click();
    await expect(h1(page)).toContainText("Blender scene");
    const old = (await h1(page).textContent())!;
    await page.locator("#conv-head .title-row").hover();
    await page.click("#conv-head .title-edit-btn");
    const input = page.locator("#conv-head form.title-edit input");
    await expect(input).toBeFocused();
    await expect(input).toHaveValue(old);
    await input.fill("A better name");
    await input.press("Enter");
    await expect(h1(page)).toHaveText("A better name");
    await expect(page.locator('#left [data-action="open-chat"]', { hasText: "A better name" })).toHaveCount(1);
    await expect(page.locator(".title-edit-btn")).toBeFocused();
    // Escape cancels.
    await h1(page).dblclick();
    await expect(input).toBeFocused();
    await input.fill("not this");
    await page.keyboard.press("Escape");
    await expect(h1(page)).toHaveText("A better name");
    await expect(page.locator("#conv-head form.title-edit")).toHaveCount(0);
  });

  test("a field being edited is not redrawn under the cursor while a message arrives", async ({ page }) => {
    await answeredChat(page);
    await page.click("#conv-head .title-edit-btn");
    const input = page.locator("#conv-head form.title-edit input");
    await input.fill("half a titl");
    // Send a message without moving the focus: the list and the context meter redraw, the field stays as it is.
    await page.evaluate(() => {
      (document.getElementById("prompt") as HTMLTextAreaElement).value = "another one";
      (document.getElementById("composer") as HTMLFormElement).requestSubmit();
    });
    await expect(page.locator("#msg-list .msg.orchestrator")).toHaveCount(2);
    await expect(page.locator("#msg-list .caret")).toHaveCount(0, { timeout: 15_000 });
    await expect(input).toBeFocused();
    await expect(input).toHaveValue("half a titl");
    await input.press("Enter");
    await expect(h1(page)).toHaveText("half a titl");
  });
});

test.describe("export", () => {
  test("Export saves a JSON file with the messages and the report, and the toast can copy it too", async ({ page, context }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await openDemo(page);
    await page.locator('#left [data-action="open-chat"]', { hasText: "Blender scene" }).click();
    await expect(page.locator("#conv-head h1")).toContainText("Blender scene");
    await expect(page.locator("#msg-list .msg").first()).toContainText("Render a monkey");
    const shown = await page.locator("#msg-list .msg").count();
    const wait = page.waitForEvent("download");
    await page.click("#conv-head .export-btn");
    const file = await wait;
    expect(file.suggestedFilename()).toMatch(/^blender-scene.*-\d{4}-\d\d-\d\d\.json$/);
    const data = JSON.parse(readFileSync((await file.path())!, "utf8"));
    expect(data.chat.title).toContain("Blender scene");
    expect(data.messages).toHaveLength(shown);
    expect(data.messages[0]).toMatchObject({ author: expect.any(String), text: expect.any(String), at: expect.any(String) });
    expect(data.report).toBeTruthy();
    const toast = page.locator(".export-toast");
    await expect(toast).toContainText("Chat exported");
    await expect(toast).toContainText(file.suggestedFilename());
    await toast.getByRole("button", { name: "Copy JSON" }).click();
    expect(JSON.parse(await page.evaluate(() => navigator.clipboard.readText())).messages).toHaveLength(shown);
  });

  test("a reaction is part of the export", async ({ page }) => {
    await answeredChat(page);
    const answer = page.locator("#msg-list .msg.orchestrator").last();
    await answer.hover();
    await answer.locator('[data-action="msg-react-pick"]').first().click();
    await page.locator('.pop-menu .pop-emoji-btn[data-emoji="🚀"]').click();
    await expect(answer.locator(".reaction", { hasText: "🚀" })).toHaveCount(1);
    const wait = page.waitForEvent("download");
    await page.click("#conv-head .export-btn");
    const data = JSON.parse(readFileSync((await (await wait).path())!, "utf8"));
    expect(data.messages.at(-1).reactions).toEqual([{ emoji: "🚀", count: 1 }]);
  });
});

test.describe("agents that keep stopping", () => {
  test("a stopping card shows a spinner and what it waits for, and offers Check again after a while", async ({ page }) => {
    await page.clock.install();
    await openDemo(page, "demo&agents=stuck");
    await page.locator('#right [data-action="tab"][data-tab="agents"]').click();
    const stuck = page.locator(".agent-card", { hasText: "A task that does not end" });
    await expect(stuck).toHaveCount(1);
    await stuck.getByRole("button", { name: /Stop$/ }).click();
    await expect(stuck.locator(".agent-stopping")).toContainText("Stopping…");
    await expect(stuck.locator(".agent-stopping svg")).toHaveCount(1);
    await expect(stuck.locator(".agent-stopping-note")).toContainText("ends after the step it is on");
    await expect(stuck.getByRole("button")).toHaveCount(0); // no dead, greyed-out button
    await page.clock.fastForward(26_000);
    await expect(stuck.getByRole("button", { name: "Check again" })).toBeVisible();
    await expect(stuck.locator(".agent-stopping-note")).toContainText("Still waiting");
    await stuck.getByRole("button", { name: "Check again" }).click();
    await expect(stuck).toHaveCount(1);
  });
});

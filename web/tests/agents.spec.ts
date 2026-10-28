import { test, expect, type Page } from "@playwright/test";

async function openDemo(page: Page, query = "demo"): Promise<void> {
  await page.setViewportSize({ width: 1500, height: 800 });
  await page.goto(`/?${query}`);
  await page.click("button.found-server");
  await expect(page.locator("#left")).toBeVisible();
}

const tab = (page: Page) => page.locator('#right [data-action="tab"][data-tab="agents"]');

test.describe("Agents tab (AGENTS-01)", () => {
  test("with nothing running the tab has no number and says so", async ({ page }) => {
    await openDemo(page);
    await expect(tab(page)).toBeVisible();
    await expect(tab(page).locator(".badge")).toHaveCount(0);
    await tab(page).click();
    await expect(page.locator(".agents-empty")).toContainText("Nothing is running");
  });

  test("the number shows on the tab from any other tab, and the cards say what each agent does", async ({ page }) => {
    await openDemo(page, "demo&agents");
    await expect(tab(page).locator(".badge")).toHaveText("2");
    await tab(page).click();
    const cards = page.locator(".agent-card");
    await expect(cards).toHaveCount(2);
    const chat = cards.filter({ hasText: "Debug tooling and tests" });
    await expect(chat.locator(".agent-kind")).toContainText("Chat");
    await expect(chat.locator(".agent-state")).toHaveText("Working");
    await expect(chat.locator(".agent-step")).toContainText("cargo test");
    await expect(chat.locator(".agent-queued")).toContainText("One more message waits");
    await expect(chat.locator(".elapsed")).toHaveText(/^\d+:\d\d$/);
    const task = cards.filter({ hasText: "Add the Agents tab" });
    await expect(task.locator(".agent-kind")).toContainText("Task");
    await expect(task.locator(".agent-state")).toHaveText("Waiting for you");
  });

  test("Stop on a card ends that agent and the number goes down", async ({ page }) => {
    await openDemo(page, "demo&agents");
    await tab(page).click();
    const chat = page.locator(".agent-card", { hasText: "Debug tooling and tests" });
    await chat.getByRole("button", { name: /Stop$/ }).click();
    await expect(page.locator(".agent-card")).toHaveCount(1);
    await expect(tab(page).locator(".badge")).toHaveText("1");
    await expect(page.locator(".agent-card", { hasText: "Add the Agents tab" })).toBeVisible();
  });

  test("Stop all ends every agent and the tab is empty again", async ({ page }) => {
    await openDemo(page, "demo&agents");
    await tab(page).click();
    await page.getByRole("button", { name: "Stop all" }).click();
    await expect(page.locator(".agents-empty")).toBeVisible();
    await expect(tab(page).locator(".badge")).toHaveCount(0);
  });

  test("a card's title opens its chat", async ({ page }) => {
    await openDemo(page, "demo&agents");
    await tab(page).click();
    await page.locator(".agent-card .linklike", { hasText: "Debug tooling and tests" }).click();
    await expect(page.locator(".conv-title h1")).toHaveText("Debug tooling and tests");
  });

  test("the header keeps its height with six tabs and the list scrolls", async ({ page }) => {
    await openDemo(page, "demo&agents");
    await page.setViewportSize({ width: 1500, height: 300 });
    await tab(page).click();
    const m = await page.evaluate(() => {
      const h = document.querySelector("#right .pane-head") as HTMLElement;
      const body = h.nextElementSibling as HTMLElement;
      return { headH: h.clientHeight, headNeeds: h.scrollHeight, overflowY: getComputedStyle(body).overflowY, bodyTop: body.getBoundingClientRect().top, headBottom: h.getBoundingClientRect().bottom };
    });
    expect(m.headNeeds).toBeLessThanOrEqual(m.headH);
    expect(m.overflowY).toBe("auto");
    expect(m.bodyTop).toBeGreaterThanOrEqual(m.headBottom - 1);
  });
});

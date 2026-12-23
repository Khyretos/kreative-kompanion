// A model that refuses (no credit, a bad key): the answer says so and leads to the place to choose another one.
import { expect, test } from "@playwright/test";

for (const [name, size] of Object.entries({ desktop: { width: 1440, height: 900 }, phone: { width: 390, height: 844 } })) {
  test(`the link in the answer opens Settings at the roles, on a ${name}`, async ({ page }) => {
    await page.setViewportSize(size);
    await page.goto("/?demo");
    await page.click("button.found-server");
    await page.fill("#prompt", "no credit demo");
    await page.press("#prompt", "Enter");
    const link = page.locator("#messages").getByRole("link", { name: "Choose another model" });
    await expect(link).toBeVisible();
    await expect(page.locator("#messages")).toContainText("Claude can't answer: its credit ran out.");
    // Twice: the address is cleaned up, so the same link works again.
    for (let i = 0; i < 2; i++) {
      await link.click();
      await expect(page.locator("#settings").getByRole("heading", { name: "Roles", exact: true })).toBeInViewport();
      await expect(page.locator("#role-orchestrator")).toBeVisible();
      // Nothing in Settings is wider than the screen, so the jump does not move the page sideways.
      expect(await page.locator("#settings").evaluate((s) => s.scrollWidth - s.clientWidth)).toBeLessThanOrEqual(0);
      if (i === 0) await page.goBack();
    }
  });
}

import type { Page } from "@playwright/test";

// LOOK-01: the pages open the way a person opens them: from the sidebar, or on a phone from the bottom bar
// under the work list (the pages that are not in the bar stay in the list itself).
export async function openPage(page: Page, name: "devices" | "studio" | "assets" | "capabilities" | "settings"): Promise<void> {
  if ((page.viewportSize()?.width ?? 1280) > 760) {
    await page.locator(`#left [data-action="${name}"]`).click();
    return;
  }
  await page.locator('#conv-head [data-action="pane"][data-pane="left"]').click();
  await page.locator(`:is(#bottom-bar, #left) [data-action="${name}"]:visible`).click();
}

export async function openDevices(page: Page, tab: "machines" | "access"): Promise<void> {
  await openPage(page, "devices");
  await page.locator(`#devices [data-action="tab"][data-tab="${tab}"]`).click();
}

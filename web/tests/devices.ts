import type { Page } from "@playwright/test";

/** LOOK-01: opens the Devices page the way a person does: from the sidebar, or from the bottom bar on a phone. */
export async function openDevices(page: Page, tab: "machines" | "access"): Promise<void> {
  if ((page.viewportSize()?.width ?? 1280) <= 760) {
    await page.locator('#conv-head [data-pane="left"]').click();
    await page.locator('#bottom-bar [data-action="devices"]').click();
  } else {
    await page.locator('#left [data-action="devices"]').click();
  }
  await page.locator(`#devices [data-action="tab"][data-tab="${tab}"]`).click();
}

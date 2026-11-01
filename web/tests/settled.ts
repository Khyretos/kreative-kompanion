import type { Page } from "@playwright/test";

/** Waits until the page stops moving (a side panel slid away, a card opened). Endless animations,
 *  like a running task's pulsing dot, never end: they are left out, else the wait lasted until the
 *  demo's running task finished, about 15 s of a 20 s test. */
export async function settled(page: Page): Promise<void> {
  await page.waitForFunction(() => document.getAnimations().every((a) => a.effect?.getComputedTiming().iterations === Infinity));
}

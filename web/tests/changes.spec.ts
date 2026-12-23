import { expect, test, type Page } from "@playwright/test";

// REVIEW-01: the changes screen of a task, in the demo.
const TASK = "Write unit tests for ModuleLoader";
async function open(page: Page, query = "") {
  await page.goto(`/?demo${query}`);
  await page.click("button.found-server");
  await expect(page.locator(".msg, .empty-slot *").first()).toBeVisible();
  if ((page.viewportSize()?.width ?? 1280) <= 760) await page.locator('#conv-head [data-action="pane"][data-pane="left"]').click();
  await page.locator("#left .work-row", { hasText: TASK }).first().click();
  await page.locator('[data-action="open-changes"]:visible').first().click();
  await expect(page.locator("#changes h1")).toHaveText("Changes");
}
const line = (page: Page, side: string, n: number, file = "tests/CMakeLists.txt") => page.locator(`#changes .chg-file[data-file="${file}"] .chg-line[data-side="${side}"][data-line="${n}"]`);

test("a comment on a line goes to the worker, and the task comes back for a look", async ({ page }) => {
  await open(page);
  await expect(page.locator("#changes .chg-sum")).toContainText("2 files");
  await expect(page.locator("#changes .chg-sum")).toContainText("kompanion/write-unit-tests");
  await line(page, "new", 18).getByRole("button", { name: "Comment on line 18" }).click();
  await expect(page.locator("#chg-text")).toBeFocused();
  await page.keyboard.type("Is kke_modules needed here?");
  await page.getByRole("button", { name: "Add comment" }).click();
  await expect(page.locator("#changes .chg-note")).toContainText("Not sent yet");
  await expect(line(page, "new", 18).locator(".chg-no")).toBeFocused();
  await expect(page.locator('#changes .chg-item .count')).toHaveText("1");
  await page.getByRole("button", { name: "Send 1 comment" }).click();
  await expect(page.locator("#changes .chg-note")).toContainText("The worker has it");
  await expect(page.locator("#changes")).toContainText("The task is still working");
  await expect(page.locator('#changes [data-action="chg-remove"]')).toHaveCount(0);
  await expect(page.locator("#changes .chg-note")).toContainText("Handled");
  await page.getByRole("button", { name: "Looks good" }).click();
  await expect(page.locator('#changes [data-action="chg-good"]')).toHaveCount(0);
});

test("the keyboard walks over the lines, and Escape closes the box without losing the place", async ({ page }) => {
  await open(page);
  await line(page, "new", 12).locator(".chg-no").focus();
  await page.keyboard.press("ArrowDown");
  await expect(line(page, "new", 13).locator(".chg-no")).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.locator("#chg-text")).toBeFocused();
  await page.keyboard.press("Escape");
  await expect(page.locator("#chg-text")).toHaveCount(0);
  await expect(line(page, "new", 13).locator(".chg-no")).toBeFocused();
});

test("a file closes and opens, and the list jumps to it", async ({ page }) => {
  await open(page);
  const file = page.locator('#changes .chg-file[data-file="tests/ModuleLoaderTests.cpp"]');
  await file.locator("summary").click();
  await expect(file.locator(".chg-line")).toHaveCount(0);
  await page.locator('#changes .chg-item[data-file="tests/ModuleLoaderTests.cpp"]').click();
  await expect(file.locator(".chg-line").first()).toBeInViewport();
});

test("removing a copy with open work asks first, and names what goes away", async ({ page }) => {
  await open(page);
  page.once("dialog", (d) => { expect(d.message()).toContain("2 files in this copy have work that is not committed"); void d.dismiss(); });
  await page.getByRole("button", { name: "Remove the copy" }).click();
  await expect(page.getByRole("button", { name: "Remove the copy" })).toBeVisible();
  page.once("dialog", (d) => void d.accept());
  await page.getByRole("button", { name: "Remove the copy" }).click();
  await expect(page.locator('#changes [data-action="chg-remove"]')).toHaveCount(0);
});

test("without rights it asks once, and back leads to the task", async ({ page }) => {
  await open(page, "&changes=allow");
  await expect(page.locator("#changes")).toContainText("Kompanion has no rights on");
  await page.getByRole("button", { name: "Allow it once" }).click();
  await expect(page.locator("#changes .chg-file")).toHaveCount(2);
  await page.getByRole("button", { name: "Back to the task" }).click();
  await expect(page.locator(".task-detail:visible")).toContainText(TASK);
});

test("a phone shows it without sideways scrolling", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await open(page);
  expect(await page.locator("#changes").evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(0);
  await expect(page.locator("#changes .chg-sum")).toBeVisible();
  await open(page, "&review=notes"); // a remark on a file with a long path
  await expect(page.locator("#changes .chg-review")).toContainText("without_any_content");
  expect(await page.locator("#changes").evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(0);
  expect(await page.locator("#changes .chg-review").evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(0);
});

test("going back to a saved point changes the files, and the way forward again is saved", async ({ page }) => {
  await open(page);
  await page.locator("#changes .chg-points summary").click();
  await expect(page.locator("#changes .chg-points li")).toHaveCount(3);
  page.once("dialog", (d) => { expect(d.message()).toContain("What is there now is saved as a point too"); void d.accept(); });
  await page.getByRole("button", { name: "Go back to Step 1" }).click();
  await expect(page.locator("#changes .chg-sum")).toContainText("1 file");
  page.once("dialog", (d) => void d.accept());
  await page.getByRole("button", { name: "Go back to Step 2" }).click();
  await expect(page.locator("#changes .chg-sum")).toContainText("2 files");
  await expect(page.locator("#changes .chg-points li").first()).toContainText("Before going back to: Step 2");
});

test("the work goes out as a pull request, and its page stays one click away", async ({ page }) => {
  await open(page);
  await page.getByRole("button", { name: "Pull request" }).click();
  await expect(page.locator("#chg-title")).toBeFocused();
  await expect(page.locator("#chg-title")).toHaveValue(TASK);
  await expect(page.locator(".chg-shipform")).toContainText("git.example.com/kees/kk-engine");
  await page.locator("#chg-body").fill("Eleven tests.");
  await page.getByRole("button", { name: "Commit and make pull request" }).click();
  await expect(page.getByRole("link", { name: "Open the pull request" })).toHaveAttribute("href", "https://git.example.com/kees/kk-engine/pulls/7");
  await expect(page.locator(".chg-shipform")).toHaveCount(0);
  await expect(page.locator('#changes [data-action="chg-good"]')).toHaveCount(0);
});

test("without a login for the site the branch is sent and the rest is one link", async ({ page }) => {
  await open(page, "&pr=byhand");
  await page.getByRole("button", { name: "Pull request" }).click();
  await page.keyboard.press("Enter");
  await expect(page.locator("#changes")).toContainText("the pull request is not made: git has no login");
  await expect(page.getByRole("link", { name: "Make it on the site" })).toBeVisible();
});

test("a reviewer's note stands on its line, and one press sends it on as a comment", async ({ page }) => {
  await open(page, "&review=notes");
  await expect(page.locator("#changes .chg-review")).toContainText("No test covers a module file that is empty.");
  await expect(page.locator("#changes .chg-file .by-reviewer")).toHaveCount(2);
  await expect(page.locator("#changes .chg-file .by-reviewer").first()).toContainText("links a new library");
  await page.getByRole("button", { name: "Make it my comment" }).first().click();
  await expect(page.locator("#changes .chg-note.s-open")).toContainText("links a new library");
  await expect(page.getByRole("button", { name: "Make it my comment" })).toHaveCount(1);
  await page.getByRole("button", { name: "Send 1 comment" }).click();
  await expect(page.locator("#changes .chg-note.s-sent")).toContainText("The worker has it");
});

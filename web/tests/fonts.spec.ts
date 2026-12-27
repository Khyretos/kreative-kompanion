import { test, expect, type Page } from "@playwright/test";

// FONTS: Fira Code for code (with ligatures you can switch off) and the Nerd Fonts symbols for file/folder/git glyphs.
async function demo(page: Page): Promise<void> {
  await page.setViewportSize({ width: 1500, height: 900 });
  await page.goto("/?demo");
  await page.click("button.found-server");
}

async function cards(page: Page): Promise<void> {
  await demo(page);
  await page.selectOption("#pc-machine", { label: "workstation" });
  await page.fill("#prompt", "show me command cards");
  await page.press("#prompt", "Enter");
  await expect(page.locator("#messages details.step-card")).toHaveCount(4);
  await expect(page.locator("#msg-list .caret")).toHaveCount(0, { timeout: 15_000 });
}

test.describe("Fonts: Fira Code and Nerd Fonts", () => {
  test("code is set in Fira Code and the glyphs come from the symbols font, with the text left plain", async ({ page }) => {
    await cards(page);
    const glyphEl = page.locator("#messages .step-line .nf-ico").first();
    await expect(glyphEl).toHaveCount(1);
    const info = await page.evaluate(async () => {
      const line = document.querySelector("#messages .step-line") as HTMLElement;
      const g = document.querySelector("#messages .step-line .nf-ico") as HTMLElement;
      const glyph = g.dataset.nf ?? "";
      await document.fonts.load('1em "Fira Code"');
      await document.fonts.load('1em "Symbols Nerd Font"', glyph);
      return {
        family: getComputedStyle(line).fontFamily,
        before: getComputedStyle(g, "::before").fontFamily,
        glyphLen: [...glyph].length,
        glyphCode: glyph.codePointAt(0) ?? 0,
        text: g.textContent ?? "",
        loaded: [...document.fonts].filter((f) => f.status === "loaded").map((f) => f.family.replace(/"/g, "")),
      };
    });
    expect(info.family.startsWith('"Fira Code"')).toBe(true);
    expect(info.before).toContain("Symbols Nerd Font");
    expect(info.glyphLen).toBe(1);
    expect(info.glyphCode).toBeGreaterThanOrEqual(0xe000);
    // The glyph is drawn by CSS: copying a path from a card never carries a private-use character.
    expect([...info.text].some((c) => (c.codePointAt(0) ?? 0) >= 0xe000 && (c.codePointAt(0) ?? 0) <= 0xf8ff)).toBe(false);
    expect(info.loaded).toContain("Fira Code");
    expect(info.loaded).toContain("Symbols Nerd Font");
  });

  test("a Nerd Font character in ordinary text, and in code, is drawn by the symbols font (no empty boxes)", async ({ page }) => {
    await demo(page);
    await page.evaluate(() => {
      for (const [id, family] of [["plain", "var(--font)"], ["mono", "var(--mono)"]]) {
        const d = document.createElement("div");
        d.id = id;
        d.style.cssText = `position:fixed;left:10px;top:${id === "plain" ? 10 : 50}px;z-index:99;font-size:20px;font-family:${family}`;
        d.textContent = "\ue5fa \uea83 \uf418";
        document.body.append(d);
      }
    });
    await page.evaluate(async () => { await document.fonts.load('1em "Symbols Nerd Font"', "\ue5fa"); });
    const cdp = await page.context().newCDPSession(page);
    await cdp.send("DOM.enable");
    await cdp.send("CSS.enable");
    const { root } = await cdp.send("DOM.getDocument");
    for (const id of ["#plain", "#mono"]) {
      const { nodeId } = await cdp.send("DOM.querySelector", { nodeId: root.nodeId, selector: id });
      const { fonts } = await cdp.send("CSS.getPlatformFontsForNode", { nodeId });
      const symbols = fonts.find((f) => f.familyName === "Symbols Nerd Font");
      expect(symbols, `${id} drew its glyphs with ${fonts.map((f) => f.familyName).join(", ")}`).toBeTruthy();
      expect(symbols!.glyphCount).toBe(3);
    }
  });

  test("the font files are served by the app itself, with a font content type", async ({ page, request }) => {
    await cards(page);
    const href = await page.evaluate(async () => {
      await document.fonts.load('1em "Fira Code"');
      return [...document.styleSheets].flatMap((s) => { try { return [...s.cssRules]; } catch { return []; } })
        .map((r) => r.cssText).join("\n").match(/url\("?([^")]*fira-code-400[^")]*)"?\)/)?.[1] ?? "";
    });
    expect(href).toContain("fira-code-400");
    const res = await request.get(new URL(href, page.url()).toString());
    expect(res.status()).toBe(200);
    expect(res.headers()["content-type"] ?? "").toMatch(/font|woff|octet/);
  });

  test("different kinds of file get different glyphs on attachment chips", async ({ page }) => {
    await demo(page);
    await page.click("#left .new-chat");
    await page.setInputFiles("#attach-input", [
      { name: "notes.md", mimeType: "text/markdown", buffer: Buffer.from("# hi") },
      { name: "main.rs", mimeType: "text/plain", buffer: Buffer.from("fn main() {}") },
      { name: "pack.zip", mimeType: "application/zip", buffer: Buffer.from("PK") },
    ]);
    const icons = page.locator("#attach-row .attach-chip .attach-ico");
    await expect(icons).toHaveCount(3);
    const glyphs = await icons.evaluateAll((els) => els.map((e) => (e as HTMLElement).dataset.nf));
    expect(new Set(glyphs).size).toBe(3);
  });

  test("Settings has a switch for joined code symbols: it is on, turns off, says Saved and is remembered", async ({ page }) => {
    await demo(page);
    await page.locator('[data-action="settings"]').first().click();
    const box = page.locator("#code-ligatures");
    await expect(box).toBeChecked();
    // The sentence wraps inside the page: at phone width it must not push the page sideways.
    await page.setViewportSize({ width: 390, height: 900 });
    const fits = await page.evaluate(() => {
      const b = document.getElementById("code-ligatures")!.closest("label")!.getBoundingClientRect();
      return b.left >= 0 && b.right <= window.innerWidth + 1 && document.documentElement.scrollWidth <= window.innerWidth + 1;
    });
    expect(fits).toBe(true);
    await page.setViewportSize({ width: 1500, height: 900 });
    const lig = () => page.evaluate(() => {
      const c = document.createElement("code");
      document.body.append(c);
      const v = getComputedStyle(c).fontVariantLigatures;
      c.remove();
      return v;
    });
    expect(await lig()).toBe("normal");
    await box.uncheck();
    await expect(page.locator("#toasts .toast", { hasText: "Saved" })).toBeVisible();
    await expect(page.locator("html")).toHaveAttribute("data-ligatures", "off");
    expect(await lig()).toBe("none");
    await page.reload();
    await page.click("button.found-server");
    await expect(page.locator("html")).toHaveAttribute("data-ligatures", "off");
    await page.locator('[data-action="settings"]').first().click();
    await expect(page.locator("#code-ligatures")).not.toBeChecked();
    await page.locator("#code-ligatures").check();
    await expect(page.locator("html")).not.toHaveAttribute("data-ligatures", "off");
  });
});

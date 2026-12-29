import { test } from "@playwright/test";
import { writeFileSync } from "node:fs";

const texts: Record<string, string> = {
  plain: "hello world this is a plain sentence",
  arrows: "a -> b => c != d <= e >= f == g fi ffi fl ff www ...",
  md: "**bold text** and `code here` and *italic* and ~~gone~~ [link](http://x.y) ok",
  heading: "# A heading with some words\n- list item **bold**\n> quote here",
  wrap: "word ".repeat(60),
  emoji: "emoji 😀 and accents éèê ñ ü and mixed with CJK 日本語 text",
  spaces: "trailing spaces here   ",
};

test("mirror text sits exactly where the textarea text sits", async ({ page }) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await page.goto("/?demo");
  await page.click("button.found-server");
  await page.waitForSelector(".lm-mirror", { state: "attached" });
  const info = await page.evaluate(() => {
    const ta = document.getElementById("prompt")!;
    const cs = getComputedStyle(ta), m = getComputedStyle(document.querySelector(".lm-mirror")!);
    return { ta: [cs.fontFamily, cs.fontSize, cs.lineHeight, cs.letterSpacing, cs.fontKerning, cs.fontVariantLigatures, cs.textRendering, cs.tabSize, cs.wordSpacing],
             m: [m.fontFamily, m.fontSize, m.lineHeight, m.letterSpacing, m.fontKerning, m.fontVariantLigatures, m.textRendering, m.tabSize, m.wordSpacing] };
  });
  console.log(JSON.stringify(info));
  for (const [name, text] of Object.entries(texts)) {
    await page.fill("#prompt", text);
    await page.locator("#prompt").blur();
    const box = page.locator(".prompt-box");
    const a = await box.screenshot({ animations: "disabled" });
    await page.addStyleTag({ content: ".lm-mirror{visibility:hidden!important}.prompt-box.lm-wrap textarea{color:#fff!important}" });
    const b = await box.screenshot({ animations: "disabled" });
    await page.evaluate(() => { document.querySelectorAll("style").forEach((s) => { if (s.textContent?.includes("visibility:hidden!important")) s.remove(); }); });
    const inkOf = (buf: Buffer) => page.evaluate(async (b64) => {
      const img = new Image(); img.src = "data:image/png;base64," + b64; await img.decode();
      const c = document.createElement("canvas"); c.width = img.width; c.height = img.height;
      const g = c.getContext("2d")!; g.drawImage(img, 0, 0); const d = g.getImageData(0, 0, c.width, c.height).data;
      let min = 1e9, max = -1, count = 0, rows = new Set<number>();
      for (let y = 6; y < c.height - 6; y++) for (let x = 8; x < c.width - 8; x++) { const i = (y * c.width + x) * 4; if (d[i] + d[i+1] + d[i+2] > 450) { count++; rows.add(y); if (x < min) min = x; if (x > max) max = x; } }
      return { min, max, count, rows: rows.size };
    }, buf.toString("base64"));
    console.log(name, "mirror", JSON.stringify(await inkOf(a)), "textarea", JSON.stringify(await inkOf(b)));
    writeFileSync(`/tmp/kui/shots/${name}-mirror.png`, a); writeFileSync(`/tmp/kui/shots/${name}-textarea.png`, b);
  }
});

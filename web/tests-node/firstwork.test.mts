import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// SOLO-01: steps 2 and 3 of the first start as HTML (views/firstwork.ts).
const out = await build({ entryPoints: [new URL("../src/views/firstwork.ts", import.meta.url).pathname], bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent" });
const { firstWork } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);
const flat = (s: object) => firstWork({ step: "folder", command: "curl x | sh", machines: [], machineId: "", folder: "", busy: false, error: "", ...s }).value.replace(/\s+/g, " ").replace(/> </g, "><");
const pc = [{ id: "m1", name: "desk <1>" }, { id: "m2", name: "lap" }];

test("without a connected computer: the line to run, a copy button and a waiting note", () => {
  const h = flat({});
  assert.match(h, /<p class="first-step">Step 2 of 3<\/p><h1>May it work on a computer\?<\/h1>/);
  assert.match(h, /<input id="first-line" readonly value="curl x \| sh" aria-label="Install command">/);
  assert.match(h, /<button class="btn" type="button" id="first-copy">Copy<\/button>/);
  assert.match(h, /<p class="hint" role="status">Waiting for the computer…<\/p>/);
  assert.ok(!h.includes('name="folder"') && !h.includes("btn primary"));
  assert.match(h, /id="first-skip"[^>]*>Skip for now<\/button>/);
});

test("before the line is there it says so, and shows no empty box", () => {
  const h = flat({ command: "" });
  assert.match(h, /<p class="hint" role="status">Making the install line…<\/p>/);
  assert.ok(!h.includes("first-line") && !h.includes("Waiting for the computer"));
});

test("one computer: only the folder is asked", () => {
  const h = flat({ machines: pc.slice(0, 1), machineId: "m1", folder: '/home/a"b' });
  assert.match(h, /<strong>desk &lt;1&gt;<\/strong> is connected\./);
  assert.match(h, /<label for="first-folder">Folder<\/label><input id="first-folder" name="folder" value="\/home\/a&quot;b" placeholder="\/home\/you\/projects\/app" required autocomplete="off" spellcheck="false">/);
  assert.match(h, /<button class="btn primary" type="submit" id="first-allow" ?>Allow this folder<\/button>/);
  assert.ok(!h.includes("first-line") && !h.includes("<select"));
});

test("more computers: a list, with the picked one selected", () => {
  const h = flat({ machines: pc, machineId: "m2" });
  assert.match(h, /<label for="first-machine">Computer<\/label><select id="first-machine" name="machine">/);
  assert.match(h, /<option value="m1" ?>desk &lt;1&gt;<\/option><option value="m2" selected>lap<\/option>/);
  assert.ok(!h.includes("is connected."));
});

test("step 3 asks for the first task", () => {
  const h = flat({ step: "task", machines: pc, machineId: "m1", folder: "/home/a/game" });
  assert.match(h, /<p class="first-step">Step 3 of 3<\/p><h1>What should it do first\?<\/h1>/);
  assert.match(h, /It works in <code>\/home\/a\/game<\/code>, in its own copy when the folder uses git\./);
  assert.match(h, /<label for="first-task">First task<\/label><textarea id="first-task" name="task" rows="4" required placeholder="Write a README that says what this project does and how to start it\."><\/textarea>/);
  assert.match(h, /<button class="btn primary" type="submit" id="first-go" ?>Start<\/button>/);
  assert.ok(!h.includes("first-folder"));
});

test("busy turns the buttons off, and an error is read out", () => {
  const one = { machines: pc.slice(0, 1), machineId: "m1", busy: true, error: "Folder <x> not found." };
  for (const step of ["folder", "task"]) {
    const h = flat({ ...one, step });
    assert.equal(h.match(/<button[^>]* disabled>/g)?.length, 2, step);
    assert.match(h, /<p class="error" role="alert">Folder &lt;x&gt; not found\.<\/p>/);
  }
  assert.ok(!flat({}).includes('role="alert"'));
});

test("the whole is one form in the same card as step 1", () => {
  assert.match(flat({}), /^ ?<main class="connect"><form class="connect-card first-start" id="first-work">.*<\/form><\/main> ?$/);
});

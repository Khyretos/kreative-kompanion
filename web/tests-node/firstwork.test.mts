import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// SOLO-01: steps 2 and 3 of the first start as HTML (views/firstwork.ts).
const out = await build({ entryPoints: [new URL("../src/views/firstwork.ts", import.meta.url).pathname], bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent" });
const { firstWork } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);
const flat = (s: object) => firstWork({ step: "folder", command: "curl x | sh", machines: [], machineId: "", folder: "", busy: false, error: "", os: "linux", noWindows: false, browse: null, ...s }).value.replace(/\s+/g, " ").replace(/> </g, "><");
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

test("Linux or Windows: the picked one is checked, and each says where its line goes", () => {
  const linux = flat({}), win = flat({ os: "windows", command: "& (x)" });
  assert.match(linux, /<fieldset class="first-group first-os"><legend>What runs on that computer\?<\/legend>/);
  assert.match(linux, /<label class="first-model"><input type="radio" name="os" value="linux" checked><span>Linux<\/span><\/label><label class="first-model"><input type="radio" name="os" value="windows" ?><span>Windows<\/span><\/label><\/fieldset>/);
  assert.match(win, /value="linux" ?>.*value="windows" checked>/);
  assert.match(linux, /Run this line in a terminal on that computer, as your normal user\./);
  assert.match(win, /Open PowerShell on that computer, not as administrator, and run this line\./);
  assert.match(win, /<input id="first-line" readonly value="&amp; \(x\)"/);
  for (const h of [linux, win]) assert.match(h, /<p class="hint">A Mac can&#39;t run jobs yet\.<\/p>|<p class="hint">A Mac can't run jobs yet\.<\/p>/);
});

test("a server without the program for Windows says so, and shows no line that would fail", () => {
  const h = flat({ os: "windows", noWindows: true, command: "& (x)" });
  assert.match(h, /This Kompanion server has no program for Windows PCs, so there is no line to run\. Use a Linux computer, or update the server\./);
  assert.ok(!h.includes("first-line") && !h.includes("first-copy") && !h.includes("PowerShell on that"));
  assert.match(h, /Waiting for the computer…/);
  assert.match(flat({ noWindows: true }), /id="first-line"/, "the Linux line stays");
});

test("Browse opens a list of folders under the box", () => {
  const one = { machines: pc.slice(0, 1), machineId: "m1", folder: "/home/a" };
  const browse = { path: "/home/a", parent: "/home", folders: [{ name: "ga<me", path: "/home/a/ga<me" }, { name: "web", path: "/home/a/web" }], more: false };
  const h = flat({ ...one, browse });
  assert.match(h, /id="first-browse" aria-expanded="true" ?>Browse<\/button>/);
  assert.match(h, /<div class="first-folders" role="group" aria-label="Folders in \/home\/a"><button class="first-dir up" type="button" data-dir="\/home" ?>Up to \/home<\/button>/);
  assert.match(h, /<button class="first-dir" type="button" data-dir="\/home\/a\/ga&lt;me" ?>ga&lt;me<\/button><button class="first-dir" type="button" data-dir="\/home\/a\/web" ?>web<\/button>/);
  assert.ok(!h.includes("Only the first") && !h.includes("No folders in here"));
  assert.match(flat({ ...one, browse: { ...browse, more: true } }), /<p class="hint">Only the first 2 are shown\. Type the folder to get to another one\.<\/p>/);
  const top = flat({ ...one, browse: { path: "/", parent: null, folders: [], more: false } });
  assert.ok(!top.includes('class="first-dir'));
  assert.match(top, /<p class="hint">No folders in here\.<\/p>/);
  const drives = flat({ ...one, browse: { path: "C:\\", parent: "/", folders: [], more: false } });
  assert.match(drives, /data-dir="\/" ?>All drives<\/button>/);
  assert.match(flat({ ...one, browse, busy: true }), /data-dir="\/home\/a\/web" disabled>/);
  assert.ok(!flat({ ...one }).includes("first-folders"));
});

test("before the line is there it says so, and shows no empty box", () => {
  const h = flat({ command: "" });
  assert.match(h, /<p class="hint" role="status">Making the install line…<\/p>/);
  assert.ok(!h.includes("first-line") && !h.includes("Waiting for the computer"));
});

test("one computer: only the folder is asked", () => {
  const h = flat({ machines: pc.slice(0, 1), machineId: "m1", folder: '/home/a"b' });
  assert.match(h, /<strong>desk &lt;1&gt;<\/strong> is connected\./);
  assert.match(h, /<label for="first-folder">Folder<\/label><div class="first-line"><input id="first-folder" name="folder" value="\/home\/a&quot;b" placeholder="\/home\/you\/projects\/app" required autocomplete="off" spellcheck="false"><button class="btn" type="button" id="first-browse" aria-expanded="false" ?>Browse<\/button>/);
  assert.match(h, /<button class="btn primary" type="submit" id="first-allow" ?>Allow this folder<\/button>/);
  assert.ok(!h.includes('id="first-line"') && !h.includes("<select"));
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
    assert.equal(h.match(/<button[^>]* disabled>/g)?.length, step === "folder" ? 3 : 2, step);
    assert.match(h, /<p class="error" role="alert">Folder &lt;x&gt; not found\.<\/p>/);
  }
  assert.ok(!flat({}).includes('role="alert"'));
});

test("the whole is one form in the same card as step 1", () => {
  assert.match(flat({}), /^ ?<main class="connect"><form class="connect-card first-start" id="first-work">.*<\/form><\/main> ?$/);
});

test("the line for each system, and what counts as a whole folder", async () => {
  const page = await build({ entryPoints: [new URL("../src/firstworkpage.ts", import.meta.url).pathname], bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent" });
  const { installLine, wholeFolder } = await import(`data:text/javascript;base64,${Buffer.from(page.outputFiles[0].text).toString("base64")}`);
  assert.equal(installLine("linux", "https://k.example", "AB-CD"), "curl -fsSL https://k.example/install.sh | sh -s -- AB-CD");
  assert.equal(installLine("windows", "https://k.example", "AB-CD"), "& ([scriptblock]::Create((irm https://k.example/install.ps1))) AB-CD");
  for (const [typed, path] of [[" /home/a/app/ ", "/home/a/app"], ["C:\\Users\\a\\app\\", "C:\\Users\\a\\app"], ["d:/work", "d:/work"], ["/", undefined], ["C:\\", undefined], ["C:app", undefined], ["app", undefined], ["", undefined]]) {
    assert.equal(wholeFolder(typed), path, `${typed}`);
  }
});

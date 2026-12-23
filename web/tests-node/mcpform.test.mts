import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";
import type { McpFormView } from "../src/views/mcpform.ts";
import type { McpServer } from "../src/api/types.ts";

// MCP-ADD: the form for an MCP server as HTML (views/mcpform.ts).
const out = await build({ entryPoints: [new URL("../src/views/mcpform.ts", import.meta.url).pathname], bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent" });
const { emptyDraft, draftOfServer, renderMcpForm, renderMcpConfirm } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);
const flat = (h: { value: string }) => h.value.replace(/\s+/g, " ").replace(/ >/g, ">");
const machines = [{ id: "m1", name: "desk", online: true }, { id: "m2", name: "lap<top", online: false }];
const view = (over: Partial<McpFormView> = {}): McpFormView => ({ draft: emptyDraft(machines, true), machines, http: true, secretDirs: ["/run/secrets"], busy: false, ...over });
const server: McpServer = { id: "s1", name: "Files", description: null, kind: "program", enabled: true, url: "", tokenEnv: null, tokenFile: null, machineId: "m1", machineName: "desk", command: 'npx "a b"', folder: "/home/ada", envFile: null };

test("a new server starts as a program on the first computer that is on", () => {
  const d = emptyDraft([machines[1], machines[0]], true);
  assert.deepEqual(d, { name: "", description: "", kind: "program", url: "", tokenEnv: "", tokenFile: "", machineId: "m1", command: "", folder: "", envFile: "", enabled: true });
  assert.equal(emptyDraft([], true).kind, "http");
  assert.equal(emptyDraft([], false).kind, "program", "who may not add addresses gets the note about pairing a computer");
});

test("a program asks for its computer and its command, and says that nothing runs yet", () => {
  const h = flat(renderMcpForm(view()));
  assert.match(h, /<h2 id="mcp-form-h">Add an MCP server<\/h2>/);
  assert.match(h, /<input type="radio" name="kind" value="program" checked>/);
  assert.match(h, /<option value="m1" selected>desk<\/option>/);
  assert.match(h, /<option value="m2" ?>lap&lt;top \(off\)<\/option>/);
  for (const id of ["mcp-name", "mcp-description", "mcp-machine", "mcp-command", "mcp-folder", "mcp-env-file"]) assert.match(h, new RegExp(`for="${id}"`), id);
  assert.match(h, /You see the exact command before anything runs/);
  assert.doesNotMatch(h, /id="mcp-url"/);
  assert.match(h, /<button class="btn primary" type="submit"[^>]*>Next<\/button>/);
});

test("an address asks for the address and where its key is, never for the key", () => {
  const h = flat(renderMcpForm(view({ draft: { ...emptyDraft(machines, true), kind: "http", url: "https://a.example/mcp?x=1&y=2" } })));
  assert.match(h, /value="https:\/\/a.example\/mcp\?x=1&amp;y=2"/);
  assert.match(h, /for="mcp-token-env"/);
  assert.match(h, /for="mcp-token-file"/);
  assert.match(h, /\/run\/secrets/);
  assert.doesNotMatch(h, /type="password"|id="mcp-command"/);
  assert.match(h, /<button class="btn primary" type="submit"[^>]*>Add<\/button>/);
});

test("somebody who is no admin is not offered an address", () => {
  const h = flat(renderMcpForm(view({ http: false })));
  assert.doesNotMatch(h, /value="http"/);
  assert.match(h, /An admin can add a server by its address/);
});

test("without a computer the program choice says what to do first", () => {
  const h = flat(renderMcpForm(view({ machines: [], draft: { ...emptyDraft([], true), kind: "program" } })));
  assert.match(h, /Pair a computer in Devices first/);
  assert.match(h, /<button class="btn primary" type="submit" disabled>/);
});

test("a server that exists keeps what it has, and an error is announced", () => {
  const h = flat(renderMcpForm(view({ draft: draftOfServer(server), error: "It's <off>" })));
  assert.match(h, /Change Files<\/h2>/);
  assert.match(h, /value="npx &quot;a b&quot;"/);
  assert.match(h, /value="\/home\/ada"/);
  assert.match(h, /role="alert">It(&#39;|&#x27;|&apos;)s &lt;off&gt;</);
  assert.match(h, /type="submit"[^>]*>Save<|type="submit"[^>]*>Next</);
});

test("the confirmation shows the exact command, its computer, its folder and its keys", () => {
  const h = flat(renderMcpConfirm({ command: 'npx "a <b>"', machine: "desk", folder: "/home/ada", envFile: "/home/ada/k.env" }, false));
  assert.match(h, /Let desk run this command\?<\/h2>/);
  assert.match(h, /<pre class="mcp-command"[^>]*>npx &quot;a &lt;b&gt;&quot;<\/pre>/);
  assert.match(h, /\/home\/ada\/k\.env/);
  assert.match(h, /can do everything you can do on that computer/);
  assert.match(h, /data-mcp="back"/);
  assert.match(h, /<button class="btn primary" type="button" data-mcp="allow">Allow and save<\/button>/);
  assert.match(flat(renderMcpConfirm({ command: "x", machine: "desk", folder: null, envFile: null }, true)), /data-mcp="allow" disabled>Waiting for desk…</);
  assert.doesNotMatch(flat(renderMcpConfirm({ command: "x", machine: "desk", folder: null, envFile: null }, false)), /Folder|keys/i);
});

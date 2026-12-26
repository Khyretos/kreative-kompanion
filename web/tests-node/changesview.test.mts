import test from "node:test";
import assert from "node:assert/strict";
import { build } from "esbuild";

// REVIEW-01: the changes screen as HTML (views/changes.ts).
const out = await build({ entryPoints: [new URL("../src/views/changes.ts", import.meta.url).pathname], bundle: true, format: "esm", platform: "node", write: false, logLevel: "silent" });
const { renderChanges, BIG_FILE } = await import(`data:text/javascript;base64,${Buffer.from(out.outputFiles[0].text).toString("base64")}`);
const flat = (h: { value: string }) => h.value.replace(/\s+/g, " ").replace(/> </g, "><");

const line = (kind: string, old: number | null, nu: number | null, text: string) => ({ kind, old, new: nu, text });
const file = (path: string, more: object = {}) => ({
  path, kind: "changed", binary: false, added: 1, removed: 1,
  hunks: [{ heading: "fn main() {", lines: [line("same", 4, 4, "one"), line("del", 5, null, "a < b"), line("add", null, 5, "a > b")] }], ...more,
});
const view = (more: object = {}) => ({
  taskId: "t1", title: "Fix the login", project: "engine", running: false, toReview: true, load: "ready", files: [file("src/a.ts")], cut: 0, copy: true, open: 1,
  branch: "kompanion/fix-1", folder: "/w/app", points: [], comments: [], draft: undefined, toggled: new Set<string>(), busy: false, ...more,
});
const comment = (more: object = {}) => ({ id: "k1", file: "src/a.ts", side: "new", line: 5, quote: "a > b", body: "Why <this>?", state: "open", createdAt: "2026-12-22T10:00:00Z", ...more });

test("the head: one title, the task, how much changed, the branch", () => {
  const h = flat(renderChanges(view({ files: [file("src/a.ts", { added: 12, removed: 3 }), file("b.md", { added: 1, removed: 0 })] })));
  assert.equal(h.match(/<h1/g)?.length, 1);
  assert.match(h, /<h1 class="page-title">Changes<\/h1>/);
  assert.match(h, /engine/);
  assert.match(h, /Fix the login/);
  assert.match(h, /2 files/);
  assert.match(h, /<span class="add">\+13<\/span><span class="del">-3<\/span>/);
  assert.match(h, /<code>kompanion\/fix-1<\/code>/);
  assert.match(h, /data-action="changes-close"/);
});

test("a file: its name, its lines with numbers and signs, everything escaped", () => {
  const h = flat(renderChanges(view()));
  assert.match(h, /<details class="chg-file" data-file="src\/a\.ts" open>/);
  assert.match(h, /<h2 class="chg-path item-title">src\/a\.ts<\/h2>/);
  assert.match(h, /<p class="chg-hunk">Line 4 <span>fn main\(\) \{<\/span><\/p>/);
  assert.ok(h.includes("a &lt; b") && h.includes("a &gt; b") && !h.includes("a < b"));
  assert.match(h, /<div class="chg-line del" data-side="old" data-line="5"><button [^>]*data-action="chg-comment"[^>]*aria-label="Comment on old line 5"[^>]*>5<\/button><span class="chg-sign" aria-hidden="true">-<\/span><code>a &lt; b<\/code><\/div>/);
  assert.match(h, /<div class="chg-line add" data-side="new" data-line="5"><button [^>]*aria-label="Comment on line 5"/);
  assert.match(h, /<div class="chg-line same" data-side="new" data-line="4">/);
  // One tab stop per piece; the arrow keys do the rest.
  assert.equal(h.match(/tabindex="0"/g)?.length, 1);
  assert.equal(h.match(/tabindex="-1"/g)?.length, 2);
});

test("a file list with a link to each file, only when there is more than one", () => {
  assert.ok(!flat(renderChanges(view())).includes("chg-list"));
  const h = flat(renderChanges(view({ files: [file("src/a.ts"), file("new.ts", { kind: "added" }), file("old.ts", { kind: "removed" }), file("c.ts", { kind: "renamed", oldPath: "b.ts" })], comments: [comment()] })));
  assert.match(h, /<nav class="chg-list" aria-label="Changed files">/);
  assert.equal(h.match(/data-action="chg-goto"/g)?.length, 4);
  assert.match(h, /data-action="chg-goto" data-file="new\.ts"/);
  assert.match(h, /<span class="chip">New<\/span>/);
  assert.match(h, /<span class="chip">Removed<\/span>/);
  assert.match(h, /<span class="chip">Renamed<\/span>/);
  assert.match(h, /was <code>b\.ts<\/code>/);
  assert.match(h, /<span class="count" title="1 comment">1<\/span>/);
});

test("a big file and a removed file start closed, and a click turns that around", () => {
  const many = Array.from({ length: BIG_FILE + 1 }, (_, i) => line("add", null, i + 1, "x"));
  const files = [file("big.ts", { hunks: [{ heading: "", lines: many }], added: many.length }), file("gone.ts", { kind: "removed" })];
  const h = flat(renderChanges(view({ files })));
  assert.match(h, /data-file="big\.ts">/);
  assert.match(h, /data-file="gone\.ts">/);
  assert.ok(!h.includes("chg-line"), "the lines of a closed file are not drawn");
  const o = flat(renderChanges(view({ files, toggled: new Set(["big.ts"]) })));
  assert.match(o, /data-file="big\.ts" open>/);
  assert.ok(o.includes("chg-line"));
});

test("files without lines say why", () => {
  const h = flat(renderChanges(view({ files: [file("a.png", { binary: true, hunks: [] }), file("e.txt", { hunks: [], added: 0, removed: 0 })] })));
  assert.match(h, /Not a text file, so there are no lines to show\./);
  assert.match(h, /No lines changed\./);
});

test("comments stand under their line; one that is not sent can be deleted", () => {
  const h = flat(renderChanges(view({ running: true, comments: [comment(), comment({ id: "k2", side: "old", state: "sent", body: "Keep it" }), comment({ id: "k3", state: "done", body: "ok" })] })));
  const a = h.indexOf('class="chg-line del"'), k2 = h.indexOf("Keep it"), b = h.indexOf('class="chg-line add"'), k1 = h.indexOf("Why &lt;this&gt;?");
  assert.ok(a < k2 && k2 < b && b < k1);
  assert.equal(h.match(/data-action="chg-delete"/g)?.length, 1);
  assert.match(h, /data-action="chg-delete" data-id="k1"/);
  assert.match(h, /Not sent yet/);
  assert.match(h, /The worker has it/);
  assert.match(h, /Handled/);
});

test("a comment whose line is gone still shows, at the end of the page", () => {
  const h = flat(renderChanges(view({ comments: [comment({ line: 99, body: "Lost one" }), comment({ id: "k2", file: "zzz.ts", body: "Other" })] })));
  assert.match(h, /<h2 class="section-head">Comments on lines that are gone<\/h2>/);
  assert.ok(h.includes("Lost one") && h.includes("Other") && h.includes("zzz.ts, line 5"));
});

test("the comment box opens under the chosen line", () => {
  const h = flat(renderChanges(view({ draft: { file: "src/a.ts", side: "new", line: 5, quote: "a > b" } })));
  assert.equal(h.match(/<form class="chg-form"/g)?.length, 1);
  assert.ok(h.indexOf('<form class="chg-form"') > h.indexOf('class="chg-line add"'));
  assert.match(h, /<label for="chg-text">Comment on line 5<\/label>/);
  assert.match(h, /<textarea id="chg-text" name="body" rows="3" required/);
  assert.match(h, /data-action="chg-cancel"/);
});

test("the buttons: send the comments, looks good, remove the copy", () => {
  const none = flat(renderChanges(view()));
  assert.ok(!none.includes("chg-send"));
  assert.match(none, /<button class="btn primary" type="button" data-action="chg-good"[^>]*>.*?Looks good<\/button>/);
  assert.match(none, /data-action="chg-remove"/);
  const some = flat(renderChanges(view({ comments: [comment(), comment({ id: "k2" }), comment({ id: "k3", state: "done" })] })));
  assert.match(some, /<button class="btn primary" type="button" data-action="chg-send"[^>]*>.*?Send 2 comments<\/button>/);
  assert.match(some, /<button class="btn" type="button" data-action="chg-good"/, "one main button at a time");
  assert.match(flat(renderChanges(view({ comments: [comment()] }))), /Send 1 comment</);
  const running = flat(renderChanges(view({ running: true, toReview: false })));
  assert.ok(!running.includes("chg-good") && !running.includes("chg-remove"));
  assert.match(running, /The task is still working/);
  assert.ok(!flat(renderChanges(view({ copy: false }))).includes("chg-remove"));
  assert.match(flat(renderChanges(view({ busy: true, comments: [comment()] }))), /data-action="chg-send" disabled/);
});

test("loading, no rights, an error, nothing changed, too much changed", () => {
  assert.match(flat(renderChanges(view({ load: "loading", files: [] }))), /Reading the changes from the computer/);
  const allow = flat(renderChanges(view({ load: "allow", files: [] })));
  assert.match(allow, /Kompanion runs Git in <code>\/w\/app<\/code>\. It has no right to run commands there without asking\./);
  assert.match(allow, /data-action="chg-allow"[^>]*>Allow it once<\/button>/);
  const err = flat(renderChanges(view({ load: "error", files: [], error: "The computer is off <x>" })));
  assert.match(err, /role="alert"/);
  assert.ok(err.includes("The computer is off &lt;x&gt;"));
  assert.match(err, /data-action="chg-reload"/);
  assert.match(flat(renderChanges(view({ files: [] }))), /This task changed no files\./);
  assert.match(flat(renderChanges(view({ cut: 3 }))), /3 more files are not shown, because there is too much to send\. They are in the copy\./);
  assert.match(flat(renderChanges(view({ cut: 1 }))), /1 more file is not shown/);
});

test("saved points: folded away, newest first, each with a way back; none while it works or without a copy", () => {
  const points = [{ id: "2", label: "Step 1: <b>", at: 1_766_400_000 }, { id: "1", label: "Before the run", at: 1_766_399_000 }];
  assert.ok(!flat(renderChanges(view())).includes("chg-points"));
  const h = flat(renderChanges(view({ points })));
  assert.match(h, /<details class="chg-points">/);
  assert.match(h, /<h2 class="section-head">Saved points<\/h2><span class="count">2<\/span>/);
  assert.ok(!h.includes("chg-back"), "a closed list draws no buttons");
  const o = flat(renderChanges(view({ points, toggled: new Set([""]) })));
  assert.match(o, /<details class="chg-points" open>/);
  assert.ok(o.indexOf("Step 1: &lt;b&gt;") < o.indexOf("Before the run"));
  assert.match(o, /<button class="btn small" type="button" data-action="chg-back" data-id="2" aria-label="Go back to Step 1: &lt;b&gt;"[^>]*>Go back<\/button>/);
  assert.ok(!flat(renderChanges(view({ points, running: true }))).includes("chg-points"));
  assert.ok(!flat(renderChanges(view({ points, copy: false }))).includes("chg-points"));
});

const target = { remote: "origin", base: "main", site: "https://git.example.com", repo: "ada/app" };
test("a pull request: the button, and a form that says where the work goes", () => {
  assert.ok(!flat(renderChanges(view())).includes("chg-ship"), "an older runner cannot do it");
  const h = flat(renderChanges(view({ ship: target })));
  assert.match(h, /data-action="chg-ship"[^>]*>.*?Pull request<\/button>/);
  assert.ok(!h.includes('data-form="chg-ship"'));
  const f = flat(renderChanges(view({ ship: target, shipping: true })));
  assert.match(f, /<form class="chg-shipform" data-form="chg-ship"/);
  assert.match(f, /<input id="chg-title" name="title" value="Fix the login" required maxlength="200"/);
  assert.match(f, /Only the branch <code>kompanion\/fix-1<\/code> goes to <strong>git\.example\.com\/ada\/app<\/strong>, as a pull request into <code>main<\/code>\./);
  assert.match(f, /<button class="btn primary small" type="submit" name="pr" value="1"[^>]*>Commit and make pull request<\/button>/);
  assert.match(f, /<button class="btn small" type="submit" name="pr" value=""[^>]*>Only commit<\/button>/);
  assert.equal(f.match(/btn primary/g)?.length, 1, "one main button at a time");
  for (const more of [{ running: true }, { copy: false }, { files: [] }]) assert.ok(!flat(renderChanges(view({ ship: target, ...more }))).includes("chg-ship"), JSON.stringify(more));
});

test("without a remote it only commits, without a site it only sends the branch", () => {
  const none = flat(renderChanges(view({ ship: null, shipping: true })));
  assert.match(none, /This project has no remote, so the work is only committed\./);
  assert.match(none, /<button class="btn primary small" type="submit" name="pr" value=""[^>]*>Commit<\/button>/);
  assert.ok(!none.includes('value="1"'));
  assert.match(flat(renderChanges(view({ ship: { ...target, site: null, repo: null }, shipping: true }))), /goes to <strong>origin<\/strong>\..*Commit and send the branch<\/button>/);
});

test("the pull request stays one click away, also when it has to be made by hand", () => {
  const h = flat(renderChanges(view({ ship: target, prUrl: "https://git.example.com/ada/app/pulls/7" })));
  assert.match(h, /<a href="https:\/\/git\.example\.com\/ada\/app\/pulls\/7" target="_blank" rel="noopener">Open the pull request<\/a>/);
  assert.match(h, /data-action="chg-ship"[^>]*>.*?Send again<\/button>/);
  const by = flat(renderChanges(view({ ship: target, said: { committed: true, pushed: true, made: false, link: "https://git.example.com/ada/app/compare/main...x", why: "no login <x>" } })));
  assert.match(by, /The branch is sent, but the pull request is not made: no login &lt;x&gt;\./);
  assert.match(by, /compare\/main\.\.\.x" target="_blank" rel="noopener">Make it on the site<\/a>/);
  assert.match(flat(renderChanges(view({ ship: target, said: { committed: true, pushed: false, made: false, link: null, why: "rejected" } }))), /The work is committed, but not sent: rejected\./);
  assert.ok(!flat(renderChanges(view({ prUrl: "javascript:alert(1)" }))).includes("javascript:"));
});

test("a comment of a stopped task says so and can be sent again", () => {
  const sent = [comment({ state: "sent" })];
  const working = flat(renderChanges(view({ running: true, comments: sent })));
  assert.match(working, /The worker has it/);
  assert.doesNotMatch(working, /chg-send/);
  const stopped = flat(renderChanges(view({ comments: sent })));
  assert.match(stopped, /The worker stopped before this was done/);
  assert.match(stopped, /data-action="chg-send"[^>]*>.*Send 1 comment/);
});

test("the reviewer's notes: on their line, the rest on top, and one press makes it the user's comment", () => {
  const review = { round: 3, ok: false, notes: [{ file: "src/a.ts", quote: "a > b", text: "Turn it <around>" }, { file: "gone.ts", text: "Add a test" }] };
  const h = flat(renderChanges(view({ review })));
  assert.match(h, /<h2 class="section-head">Review, round 3<\/h2><p class="muted">The worker did not get these done\. 1 note stands on its line below\.<\/p>/);
  assert.equal(h.match(/by-reviewer/g)?.length, 2);
  const top = h.indexOf("Add a test"), at = h.indexOf('class="chg-line add"'), note = h.indexOf("Turn it &lt;around&gt;");
  assert.ok(top > 0 && top < at && at < note);
  assert.equal(h.match(/data-action="chg-take"/g)?.length, 1);
  assert.match(h, /data-action="chg-take" data-note="0"/);
  assert.ok(!flat(renderChanges(view({ review, comments: [comment({ body: "Turn it <around>" })] }))).includes("chg-take"), "already a comment");
  const busy = flat(renderChanges(view({ review, running: true })));
  assert.match(busy, /The worker is on it\./);
  assert.ok(!busy.includes("chg-take"));
  assert.match(flat(renderChanges(view({ review: { ...review, ok: true } }))), /The reviewer said yes, with a remark\./);
  assert.ok(!flat(renderChanges(view({ review: null }))).includes("chg-review"));
});

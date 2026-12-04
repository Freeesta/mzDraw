// The built site asks for every file with the version of the build in its address (tools/site_version.sh, run by tools/build_site.sh).
// 1. In Chromium, on site/ served by a server that answers 404 to any file asked for without the version: the page starts (the module
//    is loaded and says its state), and every request but the page itself carries the one version that index.html names. No page error or failed request.
// 2. The version follows the content: a copy of the site made unversioned again gives the same version when nothing changed, and
//    another when one byte of one script changes; a site that is already versioned is refused.
// usage: node tests/site_version.mjs        (after tools/build_site.sh)
import { createRequire } from "node:module";
import http from "node:http";
import { readFile } from "node:fs/promises";
import { readFileSync, writeFileSync, readdirSync, statSync, mkdtempSync, cpSync, rmSync, appendFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import os from "node:os";
import path from "node:path";

const { chromium } = createRequire(import.meta.url)("playwright");
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm" };
const assert = (ok, what) => { if (!ok) throw new Error(what); };
const steps = [];
async function step(name, fn) { try { await fn(); steps.push([name, "ok"]); } catch (e) { steps.push([name, "FAIL " + String(e && e.message || e).split("\n").slice(0, 8).join(" | ")]); } }

const index = readFileSync(path.join(root, "site", "index.html"), "utf8");
const named = [...new Set([...index.matchAll(/\?v=([0-9a-f]{16})"/g)].map(m => m[1]))];

await step("index.html names one version", async () => { assert(named.length === 1, "versions in index.html: " + JSON.stringify(named)); });

await step("the page starts when only versioned addresses are served, and asks for nothing else", async () => {
  const v = named[0], refused = [];
  const server = http.createServer(async (q, s) => {
    const u = new URL(q.url || "/", "http://x"); let p = decodeURIComponent(u.pathname);
    if (p.endsWith("/")) p += "index.html";
    else if (u.searchParams.get("v") !== v) { refused.push(q.url); s.writeHead(404); s.end(); return; }
    const f = path.join(root, "site", path.normalize(p));
    try { const b = await readFile(f); s.writeHead(200, { "content-type": TYPES[path.extname(f)] || "application/octet-stream" }); s.end(b); }
    catch { s.writeHead(404); s.end(); }
  });
  await new Promise(r => server.listen(0, "127.0.0.1", () => r(null)));
  const base = `http://127.0.0.1:${server.address().port}/`, browser = await chromium.launch(), errs = [], asked = [];
  try {
    const pg = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    pg.on("pageerror", e => errs.push("pageerror " + e));
    pg.on("console", m => { if (m.type() === "error") errs.push("console.error " + m.text()); });
    pg.on("requestfailed", r => errs.push("requestfailed " + r.url()));
    pg.on("request", r => { if (r.url().startsWith(base)) asked.push(r.url().slice(base.length)); });
    await pg.goto(base);
    const until = async (expr, ms) => { for (const t0 = Date.now(); ;) { if (await pg.evaluate(expr)) return; if (Date.now() - t0 > ms) throw new Error("timeout: " + expr + " " + JSON.stringify({ errs, refused })); await new Promise(r => setTimeout(r, 25)); } };
    await until("document.documentElement.dataset.d2Ready === '1'", 60000);
    assert((await pg.evaluate("Object.keys(JSON.parse(document.documentElement.dataset.d2 || '{}')).length")) > 0, "the module painted no state");
    const files = asked.filter(u => u !== "");
    assert(files.length >= 10, "the page asked for few files: " + JSON.stringify(files));
    assert(files.some(u => u.includes(".wasm?")), "the module was not asked for: " + JSON.stringify(files));
    const bare = files.filter(u => !u.endsWith("?v=" + v));
    assert(!bare.length, "asked for without the version: " + JSON.stringify(bare));
    assert(!refused.length && !errs.length, JSON.stringify({ refused, errs }));
    // every file of the site that a page can load was asked for: none is left that could still be named without the version
    const walk = d => readdirSync(d).flatMap(n => { const f = path.join(d, n); return statSync(f).isDirectory() ? walk(f) : [path.relative(path.join(root, "site"), f)]; });
    const never = walk(path.join(root, "site")).filter(f => /\.(js|css|wasm)$/.test(f) && !files.includes(f + "?v=" + v));
    assert(!never.length, "files of the site the page never asked for: " + JSON.stringify(never));
  } finally { await browser.close(); server.close(); }
});

await step("the version follows the content, and a versioned site is refused", async () => {
  const tmp = mkdtempSync(path.join(os.tmpdir(), "site-version-")), tool = path.join(root, "tools", "site_version.sh");
  try {
    const bare = path.join(tmp, "bare"), v = named[0];
    cpSync(path.join(root, "site"), bare, { recursive: true });
    let refusedTwice = false;
    try { execFileSync(tool, [bare], { stdio: "pipe" }); } catch { refusedTwice = true; }
    assert(refusedTwice, "a site that is already versioned was versioned again");
    // the copy as it was before the version was written
    const strip = d => { for (const n of readdirSync(d)) { const f = path.join(d, n); if (statSync(f).isDirectory()) strip(f); else if (/\.(js|html)$/.test(n)) writeFileSync(f, readFileSync(f, "utf8").replaceAll("?v=" + v, "")); } };
    strip(bare);
    const same = path.join(tmp, "same"), other = path.join(tmp, "other");
    cpSync(bare, same, { recursive: true }); cpSync(bare, other, { recursive: true });
    const script = readdirSync(other).filter(n => n.endsWith(".js")).sort()[0];
    appendFileSync(path.join(other, script), "\n");
    const run = d => (/site version: ([0-9a-f]{16}) /.exec(execFileSync(tool, [d], { encoding: "utf8" })) || [])[1];
    const a = run(same), b = run(other);
    assert(a === v, `the same content gave ${a}, the build gave ${v}`);
    assert(b && b !== v, `one byte more in ${script} gave the same version`);
    assert(readFileSync(path.join(same, "index.html"), "utf8") === index, "the same content did not give the same index.html");
  } finally { rmSync(tmp, { recursive: true, force: true }); }
});

for (const s of steps) console.log(" ", s[1] === "ok" ? "ok  " : "FAIL", s[0], s[1] === "ok" ? "" : s[1]);
console.log(`site_version: ${steps.filter(s => s[1] === "ok").length}/${steps.length} steps ok`);
const declared = (readFileSync(fileURLToPath(import.meta.url), "utf8").match(/await step\(/g) || []).length;
process.exit(steps.length === declared && steps.every(s => s[1] === "ok") ? 0 : 1);

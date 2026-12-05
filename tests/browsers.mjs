// Smoke test of the page in the three browser engines (Playwright: Chromium, Firefox, WebKit). tests/e2e.mjs walks every function in
// Chromium; this file asks the other question: does the page start and draw in an engine that is not Chromium? For each engine: a cold
// load with no page error, console error or failed request; a ring, undo and redo, bonds, the live valence mistake and the eraser by
// mouse; select all and Delete by keyboard; a SMILES added and saved as molfile and SVG by the module; a second load of the same
// context (the cache of the engine); the same loop by touch; the page keeps working with the network cut after the load; the
// gestures of a finger that were once broken (two fingers and one that lands again, the menu beside the finger on a phone, a phone
// turned); and a load whose module cannot be fetched says so in words instead of staying silent.
// usage: node tests/browsers.mjs [engine ...]         serves site/ (tools/build_site.sh); engines: chromium firefox webkit (all three)
//        MZDRAW_URL=<URL> node tests/browsers.mjs     tests a published site
// An engine that is asked for and not installed is a failure, never a skip.
import { createRequire } from "node:module";
import http from "node:http";
import { readFile } from "node:fs/promises";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { NAMES } from "../web/names.js";

const playwright = createRequire(import.meta.url)("playwright");       // require, so that a global install (NODE_PATH) is found too
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const ENGINES = ["chromium", "firefox", "webkit"];
const asked = process.argv.slice(2).length ? process.argv.slice(2) : ENGINES;
for (const e of asked) if (!ENGINES.includes(e)) { console.error(`browsers: unknown engine ${e} (one of ${ENGINES.join(", ")})`); process.exit(2); }
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json" };
let server = null, base = process.env.MZDRAW_URL;
if (!base) {
  server = http.createServer(async (q, s) => {
    let p = decodeURIComponent(new URL(q.url || "/", "http://x").pathname);
    if (p.endsWith("/")) p += "index.html";
    const f = path.join(root, "site", path.normalize(p));
    try { const b = await readFile(f); s.writeHead(200, { "content-type": TYPES[path.extname(f)] || "application/octet-stream" }); s.end(b); }
    catch { s.writeHead(404); s.end(); }
  });
  await new Promise(r => server.listen(0, "127.0.0.1", () => r(null)));
  base = `http://127.0.0.1:${server.address().port}/`;
}

const steps = [], errs = [];
const assert = (ok, what) => { if (!ok) throw new Error(typeof what === "string" ? what : JSON.stringify(what)); };
const eq = (a, b) => assert(JSON.stringify(a) === JSON.stringify(b), `${JSON.stringify(a)} != ${JSON.stringify(b)}`);
let engine = "";
async function step(name, fn) {
  try { await fn(); steps.push([`${engine}: ${name}`, "ok"]); }
  catch (e) {
    const lines = String(e && e.message || e).split("\n").map(l => l.trim().replace(/\u001b\[[0-9;]*m/g, "")).filter(Boolean), at = String(e && e.stack || "").split("\n").find(l => l.includes("browsers.mjs"));
    steps.push([`${engine}: ${name}`, "FAIL " + lines.slice(0, 30).join(" | ").slice(0, 2400) + (at ? " @ " + at.trim().replace(/^at /, "").replace(/^.*\//, "") : "")]);
  }
}
const STATE = "JSON.parse(document.documentElement.dataset.d2 || '{}')";
/** waits until a JS expression of the page is true (polled with evaluate: the page's CSP forbids the string eval of waitForFunction) */
async function until(pg, expr, ms = 10000) {
  for (const t0 = Date.now(); ;) {
    if (await pg.evaluate(expr)) return;
    if (Date.now() - t0 > ms) throw new Error("timeout: " + expr);
    await new Promise(r => setTimeout(r, 25));
  }
}
const want = (pg, kv) => until(pg, `(() => { const s = ${STATE}, w = ${JSON.stringify(kv)}; return Object.keys(w).every(k => s[k] === w[k]); })()`);
/** what goes wrong on a page is a failure of the run, whatever the step: `allow` names the one request a step breaks on purpose */
function watch(pg, allow = null) {
  const ok = url => allow !== null && url.includes(allow);
  pg.on("pageerror", e => errs.push([engine, "pageerror", String(e)]));
  pg.on("console", m => { if (m.type() === "error" && !ok(m.text()) && !(allow !== null && /Failed to load resource|error loading dynamically imported module|Importing a module script failed/i.test(m.text()))) errs.push([engine, "console.error", m.text()]); });
  pg.on("response", r => { if (r.status() >= 400) errs.push([engine, "http " + r.status(), r.url()]); });
  pg.on("requestfailed", r => { if (!ok(r.url())) errs.push([engine, "requestfailed", r.url()]); });
}
const ready = pg => until(pg, "document.documentElement.dataset.d2Ready === '1'", 60000);       // the first load fetches and compiles the module
async function context(browser, opts) {
  const ctx = await browser.newContext({ ...opts });
  const pg = await ctx.newPage();
  watch(pg);
  await pg.goto(base);
  await ready(pg);
  const b = await pg.locator("#d2-canvas").boundingBox();
  return { ctx, pg, cx: b.x + b.width / 2, cy: b.y + b.height / 2 };
}
/** opens, by keyboard, the flyout that holds an element when it is not in view (as tests/e2e.mjs does) */
async function reveal(pg, sel) {
  if (await pg.isVisible(sel)) return;
  const o = await pg.evaluate(s => {
    const f = document.querySelector(s).closest(".fly"), btn = document.querySelector(`[aria-controls="d2-fly-${f.dataset.fly}"]`), pal = btn.closest(".pal");
    const key = !pal ? "" : pal.dataset.orient === "h" ? (pal.dataset.dock === "bottom" ? "ArrowUp" : "ArrowDown") : (pal.dataset.dock === "right" ? "ArrowLeft" : "ArrowRight");
    return { opener: `[data-testid="${btn.dataset.testid}"]`, key: btn.closest(".fly") ? "Enter" : key };
  }, sel);
  await reveal(pg, o.opener);
  await pg.focus(o.opener); await pg.keyboard.press(o.key);
  await until(pg, `!!document.querySelector(${JSON.stringify(sel)}).offsetParent`);
}
const clearAway = async (pg, sel) => {
  const covered = await pg.evaluate(s => { const e = document.querySelector(s), r = e.getBoundingClientRect(), t = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return !!t && !e.contains(t) && !!t.closest(".fly"); }, sel);
  if (covered) await pg.evaluate(() => document.body.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })));
};
const tool = async (pg, name) => { const sel = `[data-testid="d2-${name}"]`; await reveal(pg, sel); await clearAway(pg, sel); await pg.click(sel); if (name === "clear" && await pg.isVisible("#d2-unsaved")) await pg.click("#d2-unsaved-discard"); };
/** a ring with one click, undo and redo, an atom and five bonds on it (the valence mistake of check/1 shows by itself), the eraser */
async function loop(pg, cx, cy, tap) {
  await tool(pg, "ring:6a"); await tap(cx, cy); await want(pg, { atoms: 6, bonds: 6, warnings: 0 });
  await tool(pg, "undo"); await want(pg, { atoms: 0, bonds: 0 });
  await tool(pg, "redo"); await want(pg, { atoms: 6, bonds: 6 });
  await tool(pg, "atom:C"); await tap(cx - 220, cy - 150); await want(pg, { atoms: 7, bonds: 6 });
  await tool(pg, "bond:1");
  for (let n = 1; n < 6; n++) { await tap(cx - 220, cy - 150); await want(pg, { atoms: 7 + n, bonds: 6 + n }); }
  await until(pg, "!!document.querySelector('#d2-warnings li[data-code=valence]')");
  await tool(pg, "erase"); await tap(cx - 220, cy - 150); await want(pg, { atoms: 11, bonds: 6 });
  await until(pg, "!document.querySelector('#d2-warnings li[data-code=valence]')");
}
/** one finger event on the canvas, as the engine gives it to the page (a pointer event of type touch with its own id). Playwright's
 * `touchscreen` taps with one finger and has no hold and no second finger in Firefox and WebKit, so the event is made in the page;
 * the page reads the same fields of it (`pointerType`, `pointerId`, `clientX`, `clientY`, `buttons`, `timeStamp`) */
const finger = (pg, type, id, x, y) => pg.evaluate(([type, id, x, y]) => {
  document.getElementById("d2-canvas").dispatchEvent(new PointerEvent(type, { pointerType: "touch", pointerId: id, button: type === "pointermove" ? -1 : 0, buttons: type === "pointerup" ? 0 : 1, clientX: x, clientY: y, bubbles: true, cancelable: true }));
}, [type, id, x, y]);
/** the canvas is painted: some pixel of it is not transparent (the display list reached the 2D context of this engine) */
const painted = pg => pg.evaluate(() => { const c = /** @type {HTMLCanvasElement} */ (document.getElementById("d2-canvas")), d = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; for (let i = 3; i < d.length; i += 4) if (d[i]) return true; return false; });

for (engine of asked) {
  let browser = null;
  await step("the engine starts", async () => { browser = await playwright[engine].launch(); });
  if (!browser) continue;
  try {
    const { ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 } });
    await step("a cold load starts the module, empty, with every text of the catalog", async () => {
      eq(await pg.evaluate(STATE), { focus: 0, atoms: 0, bonds: 0, objects: 0, tool: "bond:1", style: "mzlab", warnings: 0, std: 0, selected: 0 });
      eq(await pg.evaluate(`window.${NAMES.global}.version()`), NAMES.bridge);
      eq(await pg.title(), NAMES.name);
      eq(await pg.evaluate("[...I18N.missing || []]"), []);
      assert(await pg.locator("#d2-palettes .items button, #d2-flys button[data-cmd]").count() >= 26, "the palettes");
    });
    await step("mouse: ring, undo, redo, bonds, the live valence mistake, the eraser; the canvas is painted", async () => {
      await loop(pg, cx, cy, (x, y) => pg.mouse.click(x, y));
      assert(await painted(pg), "nothing was painted on the canvas");
    });
    await step("keyboard: select all and Delete empty the drawing, the undo key brings it back", async () => {
      await pg.focus("#d2-canvas");
      await pg.keyboard.press("ControlOrMeta+a"); await want(pg, { selected: 17 });
      await pg.keyboard.press("Delete"); await want(pg, { atoms: 0, bonds: 0 });
      await pg.keyboard.press("ControlOrMeta+z"); await want(pg, { atoms: 11, bonds: 6 });
    });
    await step("a SMILES is added and the module saves molfile and SVG", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 });
      await reveal(pg, "#d2-text"); await pg.fill("#d2-text", "CC(=O)O"); await pg.click("#d2-add"); await want(pg, { atoms: 4, bonds: 3 });
      const mol = await pg.evaluate(`window.${NAMES.global}.save('molfile')`), svg = await pg.evaluate(`window.${NAMES.global}.save('svg')`);
      assert(/^ {2}4 {2}3 /m.test(mol) && mol.includes("M  END"), "the molfile: " + mol.slice(0, 200));
      assert(svg.startsWith("<svg") && svg.includes("</svg>"), "the SVG: " + svg.slice(0, 200));
    });
    await step("a second load of the same context (the cache of the engine) starts as the first", async () => {
      // the drawing was added, not saved: the page asks before it is left, and the answer is to leave
      pg.once("dialog", d => d.accept());
      await pg.reload(); await ready(pg);
      eq(await pg.evaluate(`window.${NAMES.global}.version()`), NAMES.bridge);
      if (await pg.isVisible("#d2-restore")) await pg.click("#d2-restore-no");
    });
    await step("the network is cut after the load: the page goes on drawing and asks for nothing", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 });
      const asked = []; pg.on("request", r => asked.push(r.url()));
      await ctx.setOffline(true);
      await loop(pg, cx, cy, (x, y) => pg.mouse.click(x, y));
      const svg = await pg.evaluate(`window.${NAMES.global}.save('svg')`);
      assert(svg.includes("</svg>"), "the SVG offline");
      await ctx.setOffline(false);
      eq(asked.filter(u => !u.startsWith("blob:") && !u.startsWith("data:")), []);
    });
    await ctx.close();

    await step("touch on a tablet viewport: the same loop with a finger", async () => {
      const t = await context(browser, { viewport: { width: 820, height: 1180 }, hasTouch: true });
      try { await loop(t.pg, t.cx, t.cy, (x, y) => t.pg.touchscreen.tap(x, y)); } finally { await t.ctx.close(); }
    });

    await step("two fingers: one lifts, the other moves on alone, a second lands again: the view does not jump and a tap still lands on the atom", async () => {
      const t = await context(browser, { viewport: { width: 820, height: 1180 }, hasTouch: true });
      try {
        const { pg, cx, cy } = t;
        await t.pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });       // a bond from (cx, cy)
        const doc = await pg.evaluate(`window.${NAMES.global}.save('mzdraw')`);
        await finger(pg, "pointerdown", 11, cx - 200, cy + 200); await finger(pg, "pointerdown", 12, cx - 100, cy + 200);
        await finger(pg, "pointerup", 12, cx - 100, cy + 200);
        await finger(pg, "pointermove", 11, cx + 100, cy + 300);
        await finger(pg, "pointerdown", 13, cx + 200, cy + 300);
        await finger(pg, "pointermove", 11, cx + 100, cy + 302); await finger(pg, "pointermove", 13, cx + 200, cy + 302);
        await finger(pg, "pointerup", 13, cx + 200, cy + 302); await finger(pg, "pointerup", 11, cx + 100, cy + 302);
        eq(await pg.evaluate(`window.${NAMES.global}.save('mzdraw')`), doc);               // a view gesture never edits
        // the view went 2 px down and no further: the atom is still under (cx, cy), a finger with the eraser takes it
        await tool(pg, "erase"); await want(pg, { tool: "erase" });
        await finger(pg, "pointerdown", 14, cx, cy); await finger(pg, "pointerup", 14, cx, cy);
        await want(pg, { atoms: 1, bonds: 0 });
      } finally { await t.ctx.close(); }
    });
    await step("a phone held upright: the menu a finger held on an atom opens stands beside the finger, never under it, inside the window; its item adds the oxygen", async () => {
      const t = await context(browser, { viewport: { width: 412, height: 839 }, hasTouch: true });
      try {
        const { pg, cx, cy } = t;
        const menu = () => pg.evaluate(([x, y]) => {
          const host = document.getElementById("d2-menu"), r = host?.firstElementChild?.getBoundingClientRect();
          if (!host || host.hidden || !r) return null;
          return { over: x >= r.left && x <= r.right && y >= r.top && y <= r.bottom, inside: r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight };
        }, [cx, cy]);
        await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
        // held for 700 ms on the page's own clock (a long press is half a second), then lifted
        await finger(pg, "pointerdown", 21, cx, cy);
        const t0 = await pg.evaluate("performance.now()"); await until(pg, `performance.now() >= ${t0 + 700}`);
        await finger(pg, "pointerup", 21, cx, cy);
        await until(pg, "!document.getElementById('d2-menu').hidden");
        eq(await menu(), { over: false, inside: true });
        await want(pg, { atoms: 2, bonds: 1, selected: 1 });
        await pg.locator('[data-testid="d2-ctx-hot.add"]').scrollIntoViewIfNeeded(); await pg.click('[data-testid="d2-ctx-hot.add"]');
        await until(pg, "document.querySelector('[data-testid=\"d2-ctx-hot.add\"]').getAttribute('aria-expanded') === 'true'");
        eq(await menu(), { over: false, inside: true });
        await pg.locator('[data-testid="d2-ctx-hot.sprout.O2"]').scrollIntoViewIfNeeded(); await pg.click('[data-testid="d2-ctx-hot.sprout.O2"]');
        await want(pg, { atoms: 3, bonds: 2 });
        eq(await pg.evaluate(`window.${NAMES.global}.save('smiles')`), "C(C)=O");
      } finally { await t.ctx.close(); }
    });
    await step("a phone turned from its side upright and back: a ring at the right of the page stays wholly in view, at the same zoom", async () => {
      const t = await context(browser, { viewport: { width: 863, height: 360 }, hasTouch: true });
      try {
        const { pg, cy } = t;
        const seen = () => pg.evaluate(name => {
          const d = Array.from(/** @type {any} */ (window)[name].scene()), cv = /** @type {HTMLElement} */ (document.querySelector("#d2-canvas")), xs = [], ys = [];
          let len = 0;
          for (let i = 0; i < d.length;) {
            const op = d[i];
            if (op === 1) { xs.push(d[i + 1], d[i + 3]); ys.push(d[i + 2], d[i + 4]); len ||= Math.hypot(d[i + 3] - d[i + 1], d[i + 4] - d[i + 2]); i += 7; }
            else i += op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5;
          }
          return { box: [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)], w: cv.clientWidth, h: cv.clientHeight, len: Math.round(len * 100) / 100 };
        }, NAMES.global);
        const inView = v => v.box[0] >= 0 && v.box[1] >= 0 && v.box[2] <= v.w && v.box[3] <= v.h;
        const b = await pg.locator("#d2-canvas").boundingBox();
        await tool(pg, "ring:6"); await pg.touchscreen.tap(b.x + b.width - 70, cy); await want(pg, { atoms: 6, bonds: 6 });
        const doc = await pg.evaluate(`window.${NAMES.global}.save('mzdraw')`), side = await seen();
        assert(inView(side) && side.box[0] > 400, "the ring is wholly in view at the right of the page: " + JSON.stringify(side));
        await pg.setViewportSize({ width: 360, height: 863 });
        await until(pg, "document.querySelector('#d2-canvas').clientWidth <= 360");
        const up = await seen();
        assert(inView(up), "the ring is wholly in view after the turn: " + JSON.stringify(up));
        eq(up.len, side.len);
        await pg.setViewportSize({ width: 863, height: 360 });
        await until(pg, "document.querySelector('#d2-canvas').clientWidth > 360");
        assert(inView(await seen()), "the ring is wholly in view after the turn back");
        eq(await pg.evaluate(`window.${NAMES.global}.save('mzdraw')`), doc);
      } finally { await t.ctx.close(); }
    });

    await step("a module that cannot be fetched: the page says that the editor could not be loaded", async () => {
      const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } }), pg = await ctx.newPage();
      try {
        watch(pg, `${NAMES.wasm}_bg.wasm`);
        await pg.route(u => u.pathname.endsWith(`/${NAMES.wasm}_bg.wasm`), r => r.abort());       // by path: the address carries the version of the build
        await pg.goto(base);
        await until(pg, "document.documentElement.dataset.d2Ready === '0'", 60000);
        eq(await pg.innerText("#d2-status"), await pg.evaluate("I18N.t('draw2.unavailable')"));
      } finally { await ctx.close(); }
    });
  } finally { await browser.close(); }
}
if (server) server.close();
for (const s of steps) console.log(" ", s[1] === "ok" ? "ok  " : "FAIL", s[0], s[1] === "ok" ? "" : s[1]);
for (const e of errs) console.log("  page:", e.join(" "));
console.log(`browsers ${base} (${asked.join(", ")}): ${steps.filter(s => s[1] === "ok").length}/${steps.length} steps ok, ${errs.length} page errors`);
// the steps this file declares run once per engine: one that does not run is a failure
const declared = (readFileSync(fileURLToPath(import.meta.url), "utf8").match(/await step\(/g) || []).length;
process.exit(steps.length === declared * asked.length && !errs.length && steps.every(s => s[1] === "ok") ? 0 : 1);

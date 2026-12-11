// End-to-end test of the page in Chromium (Playwright): the page loads its module, a benzene template lands with one click, undo and redo
// walk back and forth, atoms and bonds are drawn with the pointer, a five-bonded carbon raises the live valence mistake of check/1,
// charge, erase, select all + Delete and the keyboard shortcuts work, SMILES and molfile are added, molfile / SVG / document are saved by
// the Rust module, wedge bonds are drawn and turned around, the selection is copied, cut, pasted (system clipboard), duplicated, rotated
// and mirrored, and the same loop works on a tablet viewport with touch. No page error, console error or failed request at any point.
// usage: node tests/e2e.mjs            serves site/ (tools/build_site.sh) on a local port
//        node tests/e2e.mjs <URL>      tests a published site (the live check of pages.yml)
//        MZDRAW_SHOTS=<dir>            also writes screenshots at deviceScaleFactor 2
import { createRequire } from "node:module";
import http from "node:http";
import { readFile } from "node:fs/promises";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";
import path from "node:path";
import { NAMES } from "../web/names.js";

const { chromium } = createRequire(import.meta.url)("playwright");       // require, so that a global install (NODE_PATH) is found too
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
// a CDX file made of the example of the CDX documentation (dimethylamine: a nitrogen and two carbons, two bonds), as printed there byte by byte
const CDX = Buffer.from("566A4344303130300403020100000000000000000000000000000000018001000000038008000000048005000000000208000040A40000809400020402000700000004800600000000020800BA03AC004F7AB100000005800200000004060400050000000506040006000000000004800400000000020800BA03AC00B08577000000058003000000040604000500000005060400040000000000000000000000", "hex");
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json" };
let server = null, base = process.argv[2];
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
const shots = process.env.MZDRAW_SHOTS;
if (shots) mkdirSync(shots, { recursive: true });

const steps = [], errs = [];
const assert = (ok, what) => { if (!ok) throw new Error(typeof what === "string" ? what : JSON.stringify(what)); };
const eq = (a, b) => assert(JSON.stringify(a) === JSON.stringify(b), `${JSON.stringify(a)} != ${JSON.stringify(b)}`);
async function step(name, fn) {
  try { await fn(); steps.push([name, "ok"]); }
  catch (e) {
    // the first line says what failed; the call log of the page (what was waited for, what covered the target) and the line of this
    // file that threw say where, which is what a failure on a machine other than this one needs
    const lines = String(e && e.message || e).split("\n").map(l => l.trim().replace(/\u001b\[[0-9;]*m/g, "")).filter(Boolean), at = String(e && e.stack || "").split("\n").find(l => l.includes("e2e.mjs"));
    steps.push([name, "FAIL " + lines.slice(0, 30).join(" | ").slice(0, 2400) + (at ? " @ " + at.trim().replace(/^at /, "").replace(/^.*\//, "") : "")]);
  }
}
/** a chiral centre drawn with the tools at (cx, cy): a wedge to an O, two plain bonds to an N and a C; returns the id of the centre and
 * `px(id)`, the pixel of an atom (the view is at its start: 40 px to the bond length, y up in the document) */
async function chiral(pg, cx, cy, tapAt) {
  const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
  await tool(pg, "clear"); await want(pg, { atoms: 0 });
  await tool(pg, "bond:up"); await tapAt(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
  const d0 = await doc(), a = d0.bonds[0].a, o = d0.bonds[0].b;
  const px = async id => { const d = await doc(), A = d.atoms.find(x => x.id === a), P = d.atoms.find(x => x.id === id); return [cx + 40 * (P.x - A.x), cy - 40 * (P.y - A.y)]; };
  await tool(pg, "bond:1"); await tapAt(cx, cy); await tapAt(cx, cy); await want(pg, { atoms: 4, bonds: 3 });
  const ids = (await doc()).atoms.map(x => x.id).filter(id => id !== a && id !== o), [n, c] = ids;
  await tool(pg, "atom:O"); await tapAt(...await px(o));
  await tool(pg, "atom:N"); await tapAt(...await px(n));
  const smiles = await pg.evaluate("window.MZDRAW.save('smiles')");
  assert(/@/.test(smiles) && smiles.includes("N") && smiles.includes("O"), "a chiral centre is drawn: " + smiles);
  return { centre: a, o, n, c, px, smiles: () => pg.evaluate("window.MZDRAW.save('smiles')") };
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
/** a finger within half a second of a pen event is a palm (editor_touch.rs): waits, on the page's own clock, until that window is over
 * since `t0`, a `performance.now()` read just after the pen's last event; never a fixed sleep */
const palmOver = (pg, t0) => until(pg, `performance.now() - ${t0} > 650`);
async function context(browser, opts, init = null, arg = undefined) {
  const ctx = await browser.newContext({ acceptDownloads: true, ...opts });
  if (init) await ctx.addInitScript(init, arg);
  const pg = await ctx.newPage();
  pg.on("pageerror", e => errs.push(["pageerror", String(e)]));
  // an error of the console, and the warning of the catalog for a text it does not hold (web/i18n.js): a page that asks for a
  // missing text shows its key to the reader
  pg.on("console", m => { if (m.type() === "error" || (m.type() === "warning" && m.text().startsWith("i18n: missing key"))) errs.push(["console." + m.type(), m.text()]); });
  pg.on("response", r => { if (r.status() >= 400) errs.push(["http " + r.status(), r.url()]); });
  pg.on("requestfailed", r => errs.push(["requestfailed", r.url()]));
  await pg.goto(base);
  // the first load fetches and compiles the wasm module: on a published site from a cold runner that is slower than 10 s now and then,
  // which is the page not being ready yet, not the page being broken; every later wait keeps its 10 s
  await until(pg, "document.documentElement.dataset.d2Ready === '1'", 60000);
  const b = await pg.locator("#d2-canvas").boundingBox();
  return { ctx, pg, cx: b.x + b.width / 2, cy: b.y + b.height / 2 };
}
const state = pg => pg.evaluate(STATE);
/** a scheme for `scheme:orient`: a methylpyridine, and its copy drawn turned by `deg` degrees 10 bond lengths to the right, free arrow between */
const orientScheme = deg => {
  const atoms = [], bonds = [], mol = (base, ox, d) => {
    const pts = [0, 1, 2, 3, 4, 5].map(i => [Math.cos(i * Math.PI / 3), Math.sin(i * Math.PI / 3)]);
    pts.push([pts[0][0] + 1, pts[0][1] + 0.0]);
    const cx = pts.reduce((a, p) => a + p[0], 0) / 7, cy = pts.reduce((a, p) => a + p[1], 0) / 7, t = d * Math.PI / 180;
    pts.forEach((p, i) => {
      const dx = p[0] - cx, dy = p[1] - cy, r4 = v => Math.round(v * 1e4) / 1e4;
      atoms.push({ id: base + i + 1, el: i === 3 ? "N" : "C", x: r4(ox + dx * Math.cos(t) - dy * Math.sin(t)), y: r4(dx * Math.sin(t) + dy * Math.cos(t)) });
    });
    for (let i = 0; i < 6; i++) bonds.push({ id: base + 50 + i, a: base + i + 1, b: base + (i + 1) % 6 + 1, o: 1 + i % 2 });
    bonds.push({ id: base + 56, a: base + 1, b: base + 7, o: 1 });
  };
  mol(0, 0, 0); mol(100, 10, deg);
  return JSON.stringify({ format: "mzdraw/1", next: 1000, atoms, bonds, objects: [{ id: 900, t: "arrow", x: 4, y: 0, x2: 6, y2: 0 }] });
};
/** the angle of the bond from atom `a` to atom `b` of a saved document, in degrees */
const bondAngle = (d, a, b) => { const p = d.atoms.find(x => x.id === a), q = d.atoms.find(x => x.id === b); return Math.atan2(q.y - p.y, q.x - p.x) * 180 / Math.PI; };

/** opens, by keyboard, the flyout that holds an element when it is not in view: the focus on the button that opens it, then the
 * arrow key across its palette (or Enter on a button that is itself in a flyout); a flyout opened this way changes no tool */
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
/** the unsaved-changes question: when it opens, "Don't save" is chosen (the steps that press New to start from an empty canvas keep what they assert) */
const dontSave = async pg => { if (await pg.isVisible("#d2-unsaved")) await pg.click("#d2-unsaved-discard"); };
/** a flyout left open that covers the button: a person clicks away from it first (a pointer press outside it closes it) */
const clearAway = async (pg, sel) => {
  const covered = await pg.evaluate(s => { const e = document.querySelector(s), r = e.getBoundingClientRect(), t = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2); return !!t && !e.contains(t) && !!t.closest(".fly"); }, sel);
  if (covered) await pg.evaluate(() => document.body.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true })));
};
const tool = async (pg, name) => { const sel = `[data-testid="d2-${name}"]`; await reveal(pg, sel); await clearAway(pg, sel); await pg.click(sel); if (name === "clear") await dontSave(pg); };
const fillIn = async (pg, sel, text) => { await reveal(pg, sel); await pg.fill(sel, text); };
const saveAs = async (pg, sel) => { await reveal(pg, sel); await pg.click(sel); };
const want = (pg, kv) => until(pg, `(() => { const s = ${STATE}, w = ${JSON.stringify(kv)}; return Object.keys(w).every(k => s[k] === w[k]); })()`);
/** The three display keys of the style (carbon labels, hydrogens, hash style), from the fields of the page: each choice changes the
 * canvas and the saved SVG, and the file the module writes; `pick(id, word)` chooses a word in the way of the step (keys, a finger, a pen).
 * The labels are what the SVG writes as text (`CH3OH`); the rungs of a hash are its lines. Returns when the style is back to the default. */
async function displayModes(pg, pick, tapAt) {
  const style = async () => JSON.parse(await pg.evaluate("window.MZDRAW.style()")).style;
  const texts = svg => [...svg.matchAll(/>([^<>]+)<\/text>/g)].map(m => m[1]).join("");
  const rungs = svg => [...svg.matchAll(/<line x1="([-\d.]+)" y1="([-\d.]+)" x2="([-\d.]+)" y2="([-\d.]+)"/g)].map(m => Math.hypot(m[3] - m[1], m[4] - m[2]));
  const ink = () => pg.evaluate("(() => { const c = document.querySelector('#d2-canvas'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i]) n++; return n; })()");
  await tool(pg, "clear"); await want(pg, { atoms: 0, style: "mzlab" });
  await pg.evaluate(() => { /** @type {HTMLTextAreaElement} */ (document.getElementById("d2-text")).value = "CCCO"; document.getElementById("d2-add")?.click(); }); await want(pg, { atoms: 4 });       // the Add button itself, where the palette of the page is folded away (a tablet)
  await pg.locator("#d2-style-more summary").click();
  const schema = JSON.parse(await pg.evaluate("window.MZDRAW.settings_schema()"));
  for (const k of ["style.carbon_labels", "style.hydrogens", "style.hash_style"]) {
    const c = schema.choices.find(x => x.key === k);
    eq(await pg.locator(`[id="d2-style-${k}"] option`).allInnerTexts(), await pg.evaluate(`${JSON.stringify(c.values)}.map(v => I18N.t(${JSON.stringify("draw2.style.choice." + k + ".")} + v))`));
    eq(await pg.inputValue(`[id="d2-style-${k}"]`), c.default);
  }
  eq(texts(await pg.evaluate("window.MZDRAW.save('svg')")), "OH");
  const bare = await ink(), file = await pg.evaluate("window.MZDRAW.style()");
  assert(!file.includes("carbon_labels") && !file.includes("hash_style") && !file.includes("hydrogens"), "the default is not written");
  await pick("style.carbon_labels", "terminal");
  await until(pg, "JSON.parse(window.MZDRAW.style()).style.carbon_labels === 'terminal'");
  eq(texts(await pg.evaluate("window.MZDRAW.save('svg')")), "CH3OH");
  assert((await ink()) !== bare, "the canvas paints the label of the chain end");
  await pick("style.carbon_labels", "all");
  await until(pg, "JSON.parse(window.MZDRAW.style()).style.carbon_labels === 'all'");
  eq(texts(await pg.evaluate("window.MZDRAW.save('svg')")), "CH3CCOH");                  // a carbon with two bonds: the bare symbol
  await pick("style.hydrogens", "all");
  await until(pg, "JSON.parse(window.MZDRAW.style()).style.hydrogens === 'all'");
  eq(texts(await pg.evaluate("window.MZDRAW.save('svg')")), "CH3CH2CH2OH");
  await shot(pg, "label-display-modes-" + pick.how);
  // the file the module writes names the three words, and the page reads it back
  const written = JSON.parse(await pg.evaluate("window.MZDRAW.style()")).style;
  eq([written.carbon_labels, written.hydrogens], ["all", "all"]);
  // the hash: a hashed wedge widens; as parallel lines its rungs are equal
  await tool(pg, "clear"); await want(pg, { atoms: 0 });
  await tool(pg, "bond:down"); await tapAt(); await want(pg, { atoms: 2, bonds: 1 });
  const widening = rungs(await pg.evaluate("window.MZDRAW.save('svg')"));
  assert(widening.length >= 3 && widening[widening.length - 1] > widening[0] + 1, `a hashed wedge widens: ${widening}`);
  await pick("style.hash_style", "lines");
  await until(pg, "JSON.parse(window.MZDRAW.style()).style.hash_style === 'lines'");
  const equal = rungs(await pg.evaluate("window.MZDRAW.save('svg')"));
  assert(equal.length >= 3 && equal.every(x => Math.abs(x - equal[0]) < 0.011), `parallel lines of one length: ${equal}`);
  await shot(pg, "label-display-modes-hash-" + pick.how);
  // an unknown word is refused with its key by the module and changes nothing
  assert(await pg.evaluate("(() => { try { window.MZDRAW.set('style.hash_style=dots'); return false; } catch (e) { return JSON.parse(String(e)).error_key === 'error.draw2.styleValue'; } })()"), "a word outside the schema is refused with its key");
  eq((await style()).hash_style, "lines");
  // back to the default: nothing of the three is written
  for (const [k, w] of [["style.carbon_labels", "none"], ["style.hydrogens", "hetero"], ["style.hash_style", "wedge"]]) await pick(k, w);
  await until(pg, "!/carbon_labels|hash_style|hydrogens/.test(window.MZDRAW.style())");
  await pg.locator("#d2-style-more summary").click();
}
/** the crossed form of a double bond of unknown geometry (`style.either_double`): a SMILES without E/Z is added (its double bond is marked
 * "either"), the word is picked with `pick` (keyboard, finger or pen), the two lines of the double bond cross in the SVG and the canvas, the
 * check says it, and going back to the plain word gives the first bytes */
async function eitherCrossed(pg, pick) {
  const svg = () => pg.evaluate("window.MZDRAW.save('svg')");
  const crossings = text => {
    const l = [...text.matchAll(/<line x1="([-\d.]+)" y1="([-\d.]+)" x2="([-\d.]+)" y2="([-\d.]+)"/g)].map(m => m.slice(1).map(Number));
    const side = (p, q, r) => (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    let n = 0;
    for (let i = 0; i < l.length; i++) for (let j = i + 1; j < l.length; j++) {
      const [a, b] = [l[i], l[j]], a1 = [a[0], a[1]], a2 = [a[2], a[3]], b1 = [b[0], b[1]], b2 = [b[2], b[3]];
      if (side(b1, b2, a1) * side(b1, b2, a2) < -1e-12 && side(a1, a2, b1) * side(a1, a2, b2) < -1e-12) n++;
    }
    return n;
  };
  const ink = () => pg.evaluate("(() => { const c = document.querySelector('#d2-canvas'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i]) n++; return n; })()");
  await tool(pg, "clear"); await want(pg, { atoms: 0 });
  await pg.evaluate(() => { /** @type {HTMLTextAreaElement} */ (document.getElementById("d2-text")).value = "CC=CC"; document.getElementById("d2-add")?.click(); }); await want(pg, { atoms: 4 });
  await pg.locator("#d2-style-more summary").click();
  const schema = JSON.parse(await pg.evaluate("window.MZDRAW.settings_schema()")), c = schema.choices.find(x => x.key === "style.either_double");
  eq(c.values, ["plain", "crossed"]);
  eq(await pg.inputValue('[id="d2-style-style.either_double"]'), "plain");
  const plain = await svg(), inkPlain = await ink();
  eq(crossings(plain), 0);
  assert(!(await pg.evaluate("window.MZDRAW.style()")).includes("either_double"), "the default is not written");
  await pick("style.either_double", "crossed");
  await until(pg, "JSON.parse(window.MZDRAW.style()).style.either_double === 'crossed'");
  eq(crossings(await svg()), 1);
  assert((await ink()) !== inkPlain, "the canvas paints the crossed lines");
  assert(JSON.parse(await pg.evaluate("window.MZDRAW.save('std')")).checks.some(k => k.key === "std.stereo.crossedDouble"), "the check says the crossed form");
  await shot(pg, "arch-std-11-either-crossed-" + pick.how);
  await pick("style.either_double", "plain");
  await until(pg, "!/either_double/.test(window.MZDRAW.style())");
  eq(await svg(), plain);
  await pg.locator("#d2-style-more summary").click();
}
/** the crossing gap (`style.crossing_gap`): two bonds are drawn across each other with one pointer (`how`: `down`, `move`, `up` in page pixels),
 * the gap is turned on with `put` (a field of the page), the rear bond is two pieces in the SVG and the canvas paints them, a gap under
 * twice the line width is refused in words, and turning it off gives the first bytes back */
async function crossingGap(pg, cx, cy, how, put, tag) {
  const lines = svg => [...svg.matchAll(/<line /g)].length;
  const ink = () => pg.evaluate("(() => { const c = document.querySelector('#d2-canvas'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i]) n++; return n; })()");
  const drag = async (a, b) => { await how.down(...a); await how.move((a[0] + b[0]) / 2, (a[1] + b[1]) / 2); await how.move(...b); await how.up(...b); };
  await tool(pg, "clear"); await want(pg, { atoms: 0 });
  await tool(pg, "bond:1");
  // the bond tool draws a bond of one length at a snapped angle, whatever the direction of the drag: the first bond rises at 30 degrees, the
  // second one is drawn above it, parallel; its first atom is then dragged under the middle of the first bond, so that the two cross
  const [x0, y0] = [cx - 90, cy - 60];
  await drag([x0, y0], [x0 + 60, y0 - 35]); await want(pg, { atoms: 2, bonds: 1 });
  await drag([x0 + 20, y0 - 120], [x0 + 80, y0 - 150]); await want(pg, { atoms: 4, bonds: 2 });
  await tool(pg, "select");
  const bb = await pg.locator("#d2-canvas").boundingBox();
  const scene = await pg.evaluate("Array.from(window.MZDRAW.scene())");
  eq(scene[0], 1);                                                          // the first primitive is the line of the first bond: [1, x1, y1, x2, y2, width, colour]
  const [sx, sy, ex, ey] = [bb.x + scene[1], bb.y + scene[2], bb.x + scene[3], bb.y + scene[4]], unit = Math.hypot(ex - sx, ey - sy);
  const doc = JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")), [a1, , a3] = doc.atoms;
  const at = (x, y) => [sx + unit * (x - a1.x), sy - unit * (y - a1.y)];
  await drag(at(a3.x, a3.y), [sx + 0.2 * unit, sy + 0.375 * unit]);
  await until(pg, `Math.abs(JSON.parse(window.MZDRAW.save('mzdraw')).atoms[2].y - ${a1.y - 0.375}) < 0.2`);
  const bare = await pg.evaluate("window.MZDRAW.save('svg')"), inkBare = await ink();
  eq(lines(bare), 2);
  eq(JSON.parse(await pg.evaluate("window.MZDRAW.style()")).style.crossing_gap, 0);          // off by default
  await pg.locator("#d2-style-more summary").click();
  eq(await pg.inputValue("#d2-style-crossing_gap"), "0");
  await put("3");
  await until(pg, "JSON.parse(window.MZDRAW.style()).style.crossing_gap === 3");
  eq(lines(await pg.evaluate("window.MZDRAW.save('svg')")), 3);          // the rear bond is cut in two, the front one is whole
  assert((await ink()) !== inkBare, "the canvas paints the cut");
  await shot(pg, "arch-std-13-crossing-gap-" + tag);
  await put("1");                                                          // under twice the line width (1.35 pt): refused in words, nothing changes
  await until(pg, "document.querySelector('#d2-style-crossing_gap').getAttribute('aria-invalid') === 'true'");
  eq(await pg.innerText("#d2-style-note"), await pg.evaluate("I18N.t('error.draw2.styleValue')"));
  eq(JSON.parse(await pg.evaluate("window.MZDRAW.style()")).style.crossing_gap, 3);
  await put("0");
  await until(pg, "JSON.parse(window.MZDRAW.style()).style.crossing_gap === 0");
  eq(await pg.evaluate("window.MZDRAW.save('svg')"), bare);
  await pg.locator("#d2-style-more summary").click();
}
/** a screenshot of one element at deviceScaleFactor 2 (the drawing checks panel, light, dark and tablet: docs/shots/) */
const shotEl = async (pg, sel, name) => { if (shots) { await frames(pg); await pg.locator(sel).screenshot({ path: path.join(shots, name + ".png") }); } };
// the palettes: where each one is drawn, as the page shows it
const RECTS = `Object.fromEntries([...document.querySelectorAll(".pal")].map(p => [p.dataset.pal, p.hidden ? null
  : (r => ({ x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height), dock: p.dataset.dock, orient: p.dataset.orient }))(p.getBoundingClientRect())]))`;
const rects = pg => pg.evaluate(RECTS);
/** shows or hides a palette from the Palettes menu by tapping (a tablet's preset keeps the side palettes hidden) */
const tapPalette = async (pg, id, show) => {
  if (!!(await rects(pg))[id] === show) return;
  await pg.tap('[data-testid="d2-palettes"]'); await pg.tap(`[data-testid="d2-menu-hidden-${id}"]`); await pg.tap('[data-testid="d2-palettes"]'); await frames(pg);
  assert(!!(await rects(pg))[id] === show, `the ${id} palette is ${show ? "shown" : "hidden"}`);
};
/** holds a finger or a pen still: waits until the PAGE's own clock (the one of the event timestamps, which the module reads the press time
 *  from) is `ms` past the moment the press was sent, so the press is long on the clock that decides it, whatever the speed of this
 *  machine or of the driver (a fixed sleep of the driver is not a duration of the page) */
const hold = async (pg, ms = 700) => { const t0 = await pg.evaluate("performance.now()"); await until(pg, `performance.now() >= ${t0 + ms}`); };
// two frames, and the soft change of theme (fade.js) over: what is read or photographed next is the theme that was set, not a blend of two
/** the theme of the page as a host sets it (the attribute on the root; the page's own choice is the Preferences' ui.theme), then the soft change is over */
const setTheme = async (pg, theme) => { await pg.evaluate(t => { document.documentElement.dataset.theme = t; }, theme); await frames(pg); };
const frames = pg => pg.evaluate(`new Promise(r => { const f = () => requestAnimationFrame(() => requestAnimationFrame(() => (document.documentElement.classList.contains("d2-fading") || document.querySelector(".d2-ghost")) ? f() : r())); f(); })`);
/** opens or closes a palette `<details>` by its summary and waits for the page to say so (the palettes lay themselves out again after
 *  a toggle: a click made before that lands on what moved). On failure the message carries the state of every such element. */
async function setOpen(pg, sel, open) {
  const now = () => pg.evaluate(`document.querySelector(${JSON.stringify(sel)}).open`);
  try {
    if ((await now()) !== open) { await frames(pg); await pg.locator(sel + " summary").click({ timeout: 5000 }); }
    await until(pg, `document.querySelector(${JSON.stringify(sel)}).open === ${open}`, 5000);
    await frames(pg);
  } catch (e) {
    const state = await pg.evaluate(() => [...document.querySelectorAll("details")].map(d => [d.id, d.open, JSON.stringify(d.querySelector("summary").getBoundingClientRect())]));
    throw new Error(`${sel} did not become ${open ? "open" : "closed"}: ${String(e && e.message || e).split("\n")[0]} | details: ${JSON.stringify(state)}`);
  }
}
const center = async (pg, sel) => { const b = await pg.locator(sel).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
/** a point of a title row that no other palette lies over (the pointer lands on the title) */
const titlePoint = async (pg, sel) => {
  const b = await pg.locator(sel).boundingBox(), id = await pg.locator(sel).getAttribute("data-testid");
  for (let d = 8; d < b.width; d += 8) {
    const x = b.x + d, y = b.y + b.height / 2;
    if (await pg.evaluate(([x, y, id]) => document.elementFromPoint(x, y)?.dataset.testid === id, [x, y, id])) return [x, y];
  }
  throw new Error("no free point on " + sel);
};
/** a point of the empty margin of a palette, the place where its handle (the frame behind the buttons) takes the pointer: the middle of its top edge,
 * 3 px in; where another palette lies over that point, the nearest point of the frame that is the handle's own */
const margin = async (pg, sel) => {
  const b = await pg.locator(sel).boundingBox();
  const cands = [[b.width / 2, 3]];
  for (let d = 6; d < b.width; d += 6) cands.push([b.width / 2 + d, 3], [b.width / 2 - d, 3]);
  for (let d = 6; d < b.height; d += 6) cands.push([3, d], [b.width - 3, d]);
  for (let d = 0; d < b.width; d += 6) cands.push([d, b.height - 3]);
  for (const [dx, dy] of cands) {
    if (dx < 0 || dx > b.width) continue;
    const own = await pg.evaluate(([x, y, id]) => document.elementFromPoint(x, y)?.dataset.testid === id, [b.x + dx, b.y + dy, await pg.locator(sel).getAttribute("data-testid")]);
    if (own) return [b.x + dx, b.y + dy];
  }
  throw new Error("no free margin on " + sel);
};
/** the shown palettes lie inside the viewport, no two docked ones overlap, and the canvas is in the area they leave free */
async function tidy(pg, w, h) {
  const all = Object.entries(await rects(pg)).filter(([, r]) => r), c = await pg.locator("#d2-canvas").boundingBox();
  eq(all.filter(([, r]) => r.x < 0 || r.y < 0 || r.x + r.w > w || r.y + r.h > h).map(([id]) => id), []);
  const cut = (a, b) => a.x < b.x + b.w - 1 && b.x < a.x + a.w - 1 && a.y < b.y + b.h - 1 && b.y < a.y + a.h - 1;
  const docked = all.filter(([, r]) => r.dock !== "float"), over = [];
  for (let i = 0; i < docked.length; i++) for (let j = i + 1; j < docked.length; j++) if (cut(docked[i][1], docked[j][1])) over.push([docked[i][0], docked[j][0]]);
  eq(over, []);
  eq(docked.filter(([, r]) => cut(r, { x: c.x, y: c.y, w: c.width, h: c.height })).map(([id]) => id), []);
}
// the keys the module binds today (Editor::key): a tooltip names no other key
const BUILT = new Set(["V", "E", "1", "2", "3", "W", "Shift+W", "Y", "C", "N", "O", "S", "P", "F", "H", "B", "I", "Shift+C", "Shift+B", "Shift+S", "+", "-", "L", "Shift+A", "T", "M", "U", "Shift+U", "K", "Shift+K",
  "Ctrl+Z", "Ctrl+Y", "Ctrl+Shift+Z", "Ctrl+X", "Ctrl+C", "Ctrl+V", "Ctrl+D", "Ctrl+A", "Ctrl+L", "\\"]);
// WCAG 2 contrast of the theme tokens: a colour with alpha is laid over its background first
const rgba = c => { if (c[0] === "#") return [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16)).concat(1); const m = c.match(/rgba?\(([\d.]+)[ ,]+([\d.]+)[ ,]+([\d.]+)(?:[ ,/]+([\d.]+))?\)/); return [+m[1], +m[2], +m[3], m[4] === undefined ? 1 : +m[4]]; };
const over = (f, b) => f.slice(0, 3).map((v, i) => v * f[3] + b[i] * (1 - f[3]));
const linear = c => c.map(v => { v /= 255; return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; });
const lum = c => { const [r, g, b] = linear(c); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const contrast = (fg, bg) => { const b = rgba(bg), f = over(rgba(fg), b), [x, y] = [lum(f), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
const lab = c => { const [r, g, b] = linear(rgba(c).slice(0, 3)), f = v => (v > 0.008856 ? Math.cbrt(v) : 7.787 * v + 16 / 116);
  const [x, y, z] = [(r * 0.4124 + g * 0.3576 + b * 0.1805) / 0.95047, r * 0.2126 + g * 0.7152 + b * 0.0722, (r * 0.0193 + g * 0.1192 + b * 0.9505) / 1.08883];
  return [116 * f(y) - 16, 500 * (f(x) - f(y)), 200 * (f(y) - f(z))]; };
const TOKENS = ["surface", "surface-raised", "paper", "border", "control", "ink", "ink-muted", "accent", "accent-soft", "hover", "selection", "focus", "danger", "preview", "atom-n", "atom-o", "atom-s", "atom-x", "atom-p"];
// [foreground, background, least ratio]: text 4.5:1, icons, borders of controls and the focus ring 3:1 (WCAG 2.2 AA, 1.4.3 and 1.4.11)
const PAIRS = [["ink", "surface", 4.5], ["ink", "surface-raised", 4.5], ["ink", "paper", 4.5], ["ink", "hover", 4.5], ["ink", "accent-soft", 4.5], ["ink", "selection", 4.5],
  ["ink-muted", "surface", 4.5], ["ink-muted", "surface-raised", 4.5], ["ink-muted", "paper", 4.5], ["ink-muted", "hover", 4.5], ["ink-muted", "accent-soft", 4.5], ["ink-muted", "selection", 4.5],
  ["danger", "surface", 4.5], ["danger", "surface-raised", 4.5], ["danger", "paper", 4.5], ["danger", "hover", 4.5], ["danger", "selection", 4.5],
  ["control", "surface", 3], ["control", "surface-raised", 3], ["control", "hover", 3],
  ["focus", "surface", 3], ["focus", "surface-raised", 3], ["focus", "paper", 3], ["focus", "accent-soft", 3], ["focus", "hover", 3], ["focus", "selection", 3],
  ["accent", "accent-soft", 3], ["accent", "surface", 3], ["accent", "selection", 3], ["preview", "paper", 3],
  // an atom colour is read on the paper, on the chrome, and on the halo of a selection (the label is drawn over it)
  ...["atom-n", "atom-o", "atom-s", "atom-x", "atom-p"].flatMap(a => [[a, "paper", 4.5], [a, "surface", 4.5], [a, "surface-raised", 4.5], [a, "selection", 4.5], [a, "hover", 4.5]])];
/** the canvas, as a user sees it: whether an opaque pixel of the colour `want` ([r, g, b]) lies within `rad` CSS pixels of each point
 * [x, y] of the canvas (read back from the 2D context), for the points of the display list that the colour index `col` paints */
const inkAt = (pg, col, ops, want) => pg.evaluate(([col, ops, want]) => {
  const d = Array.from(window.MZDRAW.scene()), cv = document.querySelector("#d2-canvas"), g = cv.getContext("2d"), dpr = devicePixelRatio || 1;
  const found = (x, y, rad) => {
    const r = Math.max(1, Math.round(rad * dpr)), x0 = Math.max(0, Math.round(x * dpr) - r), y0 = Math.max(0, Math.round(y * dpr) - r);
    const w = Math.min(2 * r + 1, cv.width - x0), h = Math.min(2 * r + 1, cv.height - y0);
    if (w < 1 || h < 1) return false;
    const im = g.getImageData(x0, y0, w, h).data;
    for (let i = 0; i < im.length; i += 4) if (im[i + 3] > 250 && Math.abs(im[i] - want[0]) <= 1 && Math.abs(im[i + 1] - want[1]) <= 1 && Math.abs(im[i + 2] - want[2]) <= 1) return true;
    return false;
  };
  let n = 0, hit = 0;
  for (let i = 0; i < d.length;) {
    const op = d[i];
    if (op === 1) { if (d[i + 6] === col && ops.includes(1)) { n++; if (found((d[i + 1] + d[i + 3]) / 2, (d[i + 2] + d[i + 4]) / 2, 2)) hit++; } i += 7; }
    else if (op === 2) { if (d[i + 4] === col && ops.includes(2)) { n++; if (found(d[i + 1], d[i + 2], d[i + 3] / 2)) hit++; } i += 7; }
    else if (op === 3) i += 6;
    else if (op === 6) i += 8;
    else { if (d[i + 4] === col && ops.includes(op)) { n++; if (found(d[i + 1], d[i + 2], d[i + 3] * 0.8)) hit++; } i += 5; }
  }
  return [n, hit];
}, [col, ops, want]);
/** the colour of the page at a point, from a screenshot (the paper under the canvas is CSS, not canvas ink) */
const pixelAt = async (pg, x, y) => {
  await frames(pg);
  const png = await pg.screenshot({ clip: { x, y, width: 2, height: 2 } });
  return pg.evaluate(async b64 => {
    const bytes = Uint8Array.from(atob(b64), c => c.charCodeAt(0)), bm = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const c = document.createElement("canvas"); c.width = bm.width; c.height = bm.height; const g = c.getContext("2d"); g.drawImage(bm, 0, 0);
    return Array.from(g.getImageData(0, 0, 1, 1).data).slice(0, 3);
  }, png.toString("base64"));
};
const shot = async (pg, name) => { if (shots) { await frames(pg); await pg.screenshot({ path: path.join(shots, name + ".png") }); } };

/** the lone-pair and curved-arrow round of one pointer (`how`: `down`, `move`, `up` in page pixels; the kind is the pointer's): an N is drawn,
 * a lone pair put on it by the lone-pair tool, a pair curve drawn from the pair to the carbon, the carbon moved (the curve follows with no
 * operation: the object is the same bytes, the SVG is not), the curve bent by its middle handle and, with a mouse, by the keys; one undo step each */
async function curveRound(pg, cx, cy, how, tag) {
  const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
  const svg = () => pg.evaluate("window.MZDRAW.save('svg')");
  const tap = async (x, y) => { await how.down(x, y); await how.up(x, y); };
  const drag = async (a, b) => { await how.down(...a); await how.move((a[0] + b[0]) / 2, (a[1] + b[1]) / 2); await how.move(...b); await how.up(...b); };
  await tool(pg, "clear"); await want(pg, { atoms: 0 });
  await tool(pg, "bond:1"); await tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
  const d0 = await doc(), [a1, a2] = d0.atoms, px = id => { const P = d0.atoms.find(x => x.id === id); return [cx + 40 * (P.x - a1.x), cy - 40 * (P.y - a1.y)]; };
  await tool(pg, "atom:N"); await tap(...px(a2.id)); await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).atoms[1].el === "N"`);
  // the lone-pair tool: a tap adds a pair, a second one a second pair, four and the next tap takes them away
  await tool(pg, "lonepair"); await want(pg, { tool: "lonepair" });
  for (const n of [1, 2, 3, 4, 0, 1]) { await tap(...px(a2.id)); await until(pg, `(JSON.parse(window.MZDRAW.save('mzdraw')).atoms[1].lp || 0) === ${n}`); }
  // the display list as the page paints it (canvas pixels): [op, ...values] per primitive
  const bb = await pg.locator("#d2-canvas").boundingBox();
  const LEN = { 1: 7, 2: 7, 3: 6, 4: 5, 5: 5, 6: 8, 7: 13 };
  const list = async () => { const d = await pg.evaluate("Array.from(window.MZDRAW.scene())"), out = []; for (let i = 0; i < d.length; i += LEN[d[i]]) out.push(d.slice(i, i + LEN[d[i]])); return out; };
  const page = ([x, y]) => [x + bb.x, y + bb.y];
  // the pair is drawn as two dots: the middle of the two small discs next to the nitrogen is where the curve starts
  const dots = (await list()).filter(p => p[0] === 4 && p[3] < 4).map(p => page([p[1], p[2]])).filter(p => Math.hypot(p[0] - px(a2.id)[0], p[1] - px(a2.id)[1]) < 20);
  eq(dots.length, 2);
  const from = [(dots[0][0] + dots[1][0]) / 2, (dots[0][1] + dots[1][1]) / 2];
  await tool(pg, "curve:full"); await want(pg, { tool: "curve:full" });
  await drag(from, px(a1.id));
  await want(pg, { objects: 1 });
  let o = (await doc()).objects[0];
  eq([o.t, o.from, o.to, o.fl, o.head], ["curve", a2.id, a1.id, true, undefined]);
  assert(Math.abs(o.bend) > 0.1, "bowed to the free side: " + o.bend);
  await shot(pg, "curved-arrow-" + tag);
  // the carbon moves with the select tool: the curve object is the same bytes and its picture is not
  const before = JSON.stringify((await doc()).objects), pic = await svg();
  await tool(pg, "select");
  await drag(px(a1.id), [px(a1.id)[0] - 10, px(a1.id)[1] + 70]);
  await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).atoms[0].y < ${a1.y}`);
  eq(JSON.stringify((await doc()).objects), before);
  assert((await svg()) !== pic, "the curve follows the atom in the picture");
  await shot(pg, "curved-arrow-moved-" + tag);
  // the curve is picked on its line, the handle in its middle bends it: one undo step
  const o1 = (await doc()).objects[0];
  const n0 = o1.bend;
  // the segments of the curve in the list: the long run of lines of the ink colour with a small width
  const seg = (await list()).filter(p => p[0] === 1 && p[6] === 0 && Math.hypot(p[3] - p[1], p[4] - p[2]) < 20);
  assert(seg.length >= 20, "the curve is a line of segments: " + seg.length);
  const mid = seg[Math.floor(seg.length / 2)];
  await tap(...page([(mid[1] + mid[3]) / 2, (mid[2] + mid[4]) / 2]));
  await want(pg, { selected: 1 });
  const grip = (await list()).filter(p => p[0] === 4 && p[4] === 1).map(p => page([p[1], p[2]]))[0];
  assert(grip, "the selected curve shows its handle");
  await drag(grip, [grip[0], grip[1] + (n0 > 0 ? 60 : -60)]);
  await until(pg, `Math.abs((JSON.parse(window.MZDRAW.save('mzdraw')).objects[0].bend || 0) - ${n0}) > 0.2`);
  const n1 = (await doc()).objects[0].bend;
  await shot(pg, "curved-arrow-bent-" + tag);
  await tool(pg, "undo"); await until(pg, `Math.abs((JSON.parse(window.MZDRAW.save('mzdraw')).objects[0].bend || 0) - ${n0}) < 1e-9`);
  return { doc, n0, n1, svg };
}

/** a SMILES file of the OpenSMILES file rules (CR/LF, a blank line, an indented line, a tab before a name, a broken line between good ones)
 * is put in the Add field and added with `press` (the keyboard or a tap): two structures open, the note names line 4, one undo step */
async function smilesFile(pg, press) {
  const before = await pg.evaluate("window.MZDRAW.save('mzdraw')");
  await tool(pg, "clear"); await want(pg, { atoms: 0 });
  await fillIn(pg, "#d2-text", "CCO\tethanol sample\r\n\r\n  CC(=O)O ignored\r\nC(C\r\nCC=O\r\n");
  await press();
  await want(pg, { atoms: 6, bonds: 4 });
  await until(pg, "document.querySelector('#d2-note').textContent.length > 0");
  const said = await pg.evaluate("I18N.t('draw2.import.smilesLine', { n: 4 })");
  assert(said.includes("4") && (await pg.innerText("#d2-note")).includes(said), "the note names line 4: " + await pg.innerText("#d2-note"));
  assert((await pg.evaluate("window.MZDRAW.save('molfile')")).startsWith("ethanol sample\n"), "the name is the title of the molfile");
  await tool(pg, "undo"); await want(pg, { atoms: 0 });
  await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), before);       // the drawing the step found
}

/** the PDF round trip: acetic acid is drawn, the PDF is downloaded the way `get` says (keyboard or touch), it is a vector PDF with the
 * text as text and the document inside, and Open a file brings back the same drawing; a PDF of another program is refused in words */
async function pdfRoundTrip(pg, get) {
  await tool(pg, "clear"); await want(pg, { atoms: 0 });
  await pg.setInputFiles("#d2-file", { name: "acetic.smi", mimeType: "text/plain", buffer: Buffer.from("CC(=O)O") }); await want(pg, { atoms: 4, bonds: 3 });   // the file field is in every layout
  const [p] = await Promise.all([pg.waitForEvent("download"), get()]);
  eq(p.suggestedFilename(), "drawing.pdf");
  const pdf = readFileSync(await p.path()), text = pdf.toString("latin1");
  eq(text.slice(0, 8), "%PDF-1.7");
  assert(text.endsWith("%%EOF\n") && text.includes("/BaseFont /Helvetica") && text.includes("(O) Tj") && text.includes("(H) Tj") && text.includes("mzdraw.json") && text.includes('"format":"mzdraw/1"'), "a vector PDF: text as text, the document inside");
  assert(!text.includes("/Image") && !text.includes("/CreationDate"), "no picture and no date");
  eq(pdf.toString("base64"), await pg.evaluate("(() => { const b = window.MZDRAW.save('pdf'); return b; })()"));
  if (shots) writeFileSync(path.join(shots, "drawing.pdf"), pdf);
  await tool(pg, "clear"); await want(pg, { atoms: 0 });
  await pg.setInputFiles("#d2-file", { name: "drawing.pdf", mimeType: "application/pdf", buffer: pdf }); await want(pg, { atoms: 4, bonds: 3 });
  eq(await pg.evaluate("window.MZDRAW.save('smiles')"), "CC(=O)O");
  eq(await pg.innerText("#d2-note"), "");
  const plain = Buffer.from("%PDF-1.4\n1 0 obj\n<< /Type /Catalog >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n");
  await pg.setInputFiles("#d2-file", { name: "other.pdf", mimeType: "application/pdf", buffer: plain });
  await until(pg, "document.querySelector('#d2-note').textContent.length > 0");
  eq(await pg.innerText("#d2-note"), await pg.evaluate("I18N.t('error.draw2.pdfPlain')"));
  eq((await state(pg)).atoms, 4);
  return pdf;
}

/** the drawing loop every pointer kind must manage: template, undo/redo, atom, sprouted bonds, the valence mistake, erase */
async function loop(pg, cx, cy, tap, name) {
  await tool(pg, "ring:6a"); await tap(cx, cy); await want(pg, { atoms: 6, bonds: 6, warnings: 0 });
  await tool(pg, "undo"); await want(pg, { atoms: 0, bonds: 0 });
  assert(await pg.isDisabled('[data-testid="d2-undo"]') && await pg.isEnabled('[data-testid="d2-redo"]'), "undo off, redo on");
  await tool(pg, "redo"); await want(pg, { atoms: 6, bonds: 6 });
  await tool(pg, "atom:C"); await tap(cx - 220, cy - 150); await want(pg, { atoms: 7, bonds: 6 });
  await tool(pg, "bond:1");
  for (let n = 1; n < 6; n++) { await tap(cx - 220, cy - 150); await want(pg, { atoms: 7 + n, bonds: 6 + n }); }
  await until(pg, "!!document.querySelector('#d2-warnings li[data-code=valence]')");       // five bonds on a carbon: the mistake shows without pressing anything
  assert((await pg.innerText("#d2-warnings li[data-code=valence]")).includes(await pg.evaluate("I18N.t('draw.check.level.warn')")), "the level in words, not only a colour");
  await shot(pg, name);
  await tool(pg, "erase"); await tap(cx - 220, cy - 150); await want(pg, { atoms: 11, bonds: 6 });      // the atom goes with its five bonds
  await until(pg, "!document.querySelector('#d2-warnings li[data-code=valence]')");
}

let penAt = 0;                                          // page time of the last pen event of the step before, for palmOver
const browser = await chromium.launch();
try {
  let { ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });

  await step("the page loads the module and starts empty on the single-bond tool", async () => {
    eq(await state(pg), { focus: 0, atoms: 0, bonds: 0, objects: 0, tool: "bond:1", style: "mzlab", warnings: 0, std: 0, selected: 0 });
    eq(await pg.evaluate("window.MZDRAW.version()"), NAMES.bridge);
    eq(await pg.title(), NAMES.name);                         // the tab carries the name from brand.toml (appname.js), never blank
    eq(await pg.innerText("h1"), NAMES.name);                 // and so does the heading, through {app} of the catalog
    eq(await pg.innerText("#d2-summary"), await pg.evaluate("I18N.t('draw.check.empty')"));
    assert(await pg.locator("#d2-palettes .items button, #d2-flys button[data-cmd]").count() >= 26, "the palettes");
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-palettes .items button, #d2-flys button[data-cmd], #d2-flys button[data-opens]')].filter(b => !b.title || b.title.length > 90 || !b.getAttribute('aria-label')).map(b => b.dataset.testid)"), []);      // every tool says in one short sentence what it does
    eq(await pg.evaluate("[...document.querySelectorAll('button')].filter(b => b.offsetParent && (b.offsetWidth < 24 || b.offsetHeight < 24)).map(b => b.id || b.dataset.cmd)"), []);
    eq(await pg.evaluate("[...I18N.missing || []]"), []);
  });

  await step("theme: the token pairs reach WCAG AA in light and in dark, the atom colours stay apart, data-theme and the system setting agree, the focus ring shows", async () => {
    // its own browser context: the drawing it makes and selects is not part of the history of the steps that follow
    const { ctx: own, pg } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
    try {
    const tokens = () => pg.evaluate(([names, prefix]) => { const c = getComputedStyle(document.documentElement); return Object.fromEntries(names.map(n => [n, c.getPropertyValue(prefix + n).trim()])); }, [TOKENS, NAMES.tokens]);
    const sets = {};
    // a small structure with every element colour in it, all selected: the canvas shows ink, the halo of the selection and the atom colours
    await pg.fill("#d2-text", "NC(=O)C(S)(P)Cl"); await pg.click("#d2-add"); await want(pg, { atoms: 7, bonds: 6 });
    const area = await pg.locator("#d2-canvas").boundingBox(), spot = [area.x + area.width - 30, area.y + area.height - 30];
    // five bonds on one carbon: the mistake the page marks in the colour of a warning
    await tool(pg, "atom:C"); await pg.mouse.click(area.x + 150, area.y + area.height - 150); await tool(pg, "bond:1");
    for (let n = 0; n < 5; n++) await pg.mouse.click(area.x + 150, area.y + area.height - 150);
    await want(pg, { atoms: 13, bonds: 11 });
    await until(pg, "!!document.querySelector('#d2-warnings li[data-code=valence]')");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await want(pg, { selected: 24 });
    for (const theme of ["light", "dark"]) {
      await pg.evaluate(t => { document.documentElement.dataset.theme = t; }, theme);
      const t = sets[theme] = await tokens();
      eq(TOKENS.filter(n => !t[n]), []);
      eq(PAIRS.map(([f, b, min]) => [theme, f, b, Math.round(contrast(t[f], t[b]) * 100) / 100, min]).filter(r => r[3] < r[4]), []);
      // the colours of the elements, and the ink of carbon, stay apart from each other (CIE76 distance of at least 20)
      const atoms = ["ink", "atom-n", "atom-o", "atom-s", "atom-x", "atom-p"], near = [];
      for (let i = 0; i < atoms.length; i++) for (let j = i + 1; j < atoms.length; j++) {
        const [a, b] = [lab(t[atoms[i]]), lab(t[atoms[j]])];
        if (Math.hypot(a[0] - b[0], a[1] - b[1], a[2] - b[2]) < 20) near.push([theme, atoms[i], atoms[j]]);
      }
      eq(near, []);
      // ink is never pure black on light nor pure white on dark; the paper of the canvas differs from the chrome
      assert(!["#000000", "#ffffff"].includes(t.ink.toLowerCase()) && t.paper !== t.surface, "calm ink, paper apart from the chrome");
      // no yellow field: every surface is near neutral (CIELAB b* under 12)
      eq(["surface", "surface-raised", "paper", "hover", "accent-soft", "selection"].filter(n => lab(t[n])[2] >= 12).map(n => [theme, n]), []);
      // the canvas is painted with the theme's colours: what the 2D context holds is read back and compared with the tokens (a theme that
      // did not repaint, or a canvas that read the wrong variable, would show the other theme's pixels)
      await frames(pg);
      const rgb = n => rgba(t[n]).slice(0, 3).map(Math.round);
      eq(await pixelAt(pg, ...spot), rgb("paper"));
      for (const [what, col, ops, token] of [["ink", 0, [1], "ink"], ["the halo of the selection", 1, [4], "selection"], ["nitrogen", 5, [2], "atom-n"], ["oxygen", 6, [2], "atom-o"], ["sulfur", 7, [2], "atom-s"],
        ["chlorine", 8, [2], "atom-x"], ["phosphorus", 9, [2], "atom-p"], ["the mistake", 3, [4, 5], "danger"]]) {
        const [n, hit] = await inkAt(pg, col, ops, rgb(token));
        assert(n > 0 && hit === n, `${theme}: ${what} is drawn in ${token} (${hit} of ${n} marks)`);
      }
      // the focus ring: drawn, in the focus colour, on every surface
      await pg.focus('[data-testid="d2-erase"]'); await pg.keyboard.press("ArrowUp");
      const ring = await pg.evaluate("(s => [s.outlineStyle, s.outlineWidth, s.outlineColor])(getComputedStyle(document.activeElement))");
      assert(ring[0] !== "none" && parseFloat(ring[1]) >= 2, "the focus ring " + ring);
      assert(["surface", "surface-raised", "paper", "selection", "hover"].every(n => contrast(ring[2], t[n]) >= 3), "the focus ring stands out " + ring[2]);
      await shot(pg, "theme-" + theme);
    }
    await pg.evaluate("delete document.documentElement.dataset.theme");
    await pg.emulateMedia({ colorScheme: "dark" }); eq(await tokens(), sets.dark);
    await pg.emulateMedia({ colorScheme: "light" }); eq(await tokens(), sets.light);
    await pg.emulateMedia({ colorScheme: "dark" }); await pg.evaluate("document.documentElement.dataset.theme = 'light'"); eq(await tokens(), sets.light);       // the host's choice wins
    await pg.evaluate("delete document.documentElement.dataset.theme"); await pg.emulateMedia({ colorScheme: "light" });
    } finally { await own.close(); }
  });

  await step("mouse: template, undo and redo, atom, bonds, live valence mistake, erase", () => loop(pg, cx, cy, (x, y) => pg.mouse.click(x, y), "desktop"));

  await step("a bond is dragged out of an atom; a charge is set with a click; an atom is selected", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0, bonds: 0 });
    await tool(pg, "atom:N"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 1 });
    await tool(pg, "bond:2");
    await pg.mouse.move(cx, cy); await pg.mouse.down(); await pg.mouse.move(cx + 40, cy + 5, { steps: 4 }); await pg.mouse.move(cx + 90, cy, { steps: 4 }); await pg.mouse.up();
    await want(pg, { atoms: 2, bonds: 1 });
    await tool(pg, "charge:+"); await pg.mouse.click(cx, cy);
    await until(pg, "window.MZDRAW.save('molfile').includes('M  CHG')");
    await tool(pg, "select"); await pg.mouse.click(cx, cy); await want(pg, { selected: 1 });
  });

  await step("keyboard: select all, Delete, undo and redo, tool shortcuts", async () => {
    await pg.focus("#d2-canvas");
    await pg.keyboard.press("Control+a"); await want(pg, { selected: 3 });
    await pg.keyboard.press("Delete"); await want(pg, { atoms: 0, bonds: 0 });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1 });
    await pg.keyboard.press("Control+y"); await want(pg, { atoms: 0 });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2 });
    await pg.keyboard.press("Control+Shift+Z"); await want(pg, { atoms: 0 });
    await pg.keyboard.press("e"); await want(pg, { tool: "erase" });
    await pg.keyboard.press("2"); await want(pg, { tool: "bond:2" });
    await pg.keyboard.press("o"); await want(pg, { tool: "atom:O" });
    await pg.keyboard.press("Escape"); await want(pg, { tool: "select" });
    eq(await pg.getAttribute('[data-testid="d2-select"]', "aria-pressed"), "true");
  });

  await step("lone pairs and curved arrows by mouse and keyboard: a pair is put on the nitrogen, a curve is drawn from it to the carbon, follows the carbon, is bent by its handle and by the keys, and the keys pick the tools", async () => {
    const how = { down: async (x, y) => { await pg.mouse.move(x, y); await pg.mouse.down(); }, move: (x, y) => pg.mouse.move(x, y, { steps: 3 }), up: () => pg.mouse.up() };
    const r = await curveRound(pg, cx, cy, how, "mouse");
    // the keys bow the selected curve by a tenth of its chord to either side, one undo step each
    await pg.focus("#d2-canvas");
    await pg.keyboard.press("."); await until(pg, `Math.abs((JSON.parse(window.MZDRAW.save('mzdraw')).objects[0].bend || 0) - ${r.n0 + 0.1}) < 1e-6`);
    await pg.keyboard.press(","); await pg.keyboard.press(",");
    await until(pg, `Math.abs((JSON.parse(window.MZDRAW.save('mzdraw')).objects[0].bend || 0) - ${r.n0 - 0.1}) < 1e-6`);
    // tools by key, lone pairs placed from the valence by Shift+U
    await pg.keyboard.press("Escape");
    await pg.keyboard.press("k"); await want(pg, { tool: "curve:full" });
    await pg.keyboard.press("Shift+K"); await want(pg, { tool: "curve:half" });
    await pg.keyboard.press("u"); await want(pg, { tool: "lonepair" });
    // Shift+U places the pairs of the valence rules (the nitrogen of an amine has one), in one undo step; U on the focused atom adds one
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:1"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    await tool(pg, "atom:N"); await pg.mouse.click(cx + 35, cy - 20);
    await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).atoms.some(a => a.el === "N")`);
    const lps = async () => (await r.doc()).atoms.map(a => a.lp || 0);
    eq(await lps(), [0, 0]);
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Shift+U");
    await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).atoms.some(a => a.lp === 1)`);
    eq(await lps(), [0, 1]);
    await pg.keyboard.press("Shift+U"); await tool(pg, "undo");
    await until(pg, `!JSON.parse(window.MZDRAW.save('mzdraw')).atoms.some(a => a.lp)`);
    await pg.keyboard.press("Home"); await pg.keyboard.press("ArrowRight"); await pg.keyboard.press("u");
    await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).atoms.filter(a => a.lp === 1).length === 1`);
    // a half curve (one electron) from the carbon into empty space is a point end, and the saved SVG draws it
    await tool(pg, "curve:half");
    await pg.mouse.move(cx, cy); await pg.mouse.down(); await pg.mouse.move(cx + 60, cy - 90, { steps: 4 }); await pg.mouse.up();
    await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).objects.some(o => o.head === "half" && o.to === undefined && o.x2 !== undefined)`);
    await tool(pg, "select");
  });

  await step("chain tool by mouse: a drag draws a zigzag that follows the pointer with the count shown, a click adds two bonds, a drag from an atom starts on it, one undo step each, the count follows the length of the drag", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0, bonds: 0 });
    await tool(pg, "chain"); await want(pg, { tool: "chain" });
    const dx = 0.866 * 40;
    await pg.mouse.move(cx - 200, cy); await pg.mouse.down(); await pg.mouse.move(cx - 100, cy, { steps: 4 }); await pg.mouse.move(cx - 200 + 5 * dx, cy, { steps: 4 });
    // while the button is down the count is drawn next to the end of the preview and the drawing has not changed
    await want(pg, { atoms: 0, bonds: 0 });
    assert((await pg.evaluate("window.MZDRAW.scene()")).length > 0, "the scene is painted");
    await shot(pg, "chain-desktop");
    await pg.mouse.up(); await want(pg, { atoms: 6, bonds: 5 });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 0, bonds: 0 });
    await pg.mouse.click(cx, cy); await want(pg, { atoms: 3, bonds: 2 });
    // a drag that starts on the last atom adds three bonds to it, no atom is added under the press
    const d = JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")), last = d.atoms[2];
    const lx = cx + 40 * (last.x - d.atoms[0].x), ly = cy - 40 * (last.y - d.atoms[0].y);
    await pg.mouse.move(lx, ly); await pg.mouse.down(); await pg.mouse.move(lx + 60, ly, { steps: 4 }); await pg.mouse.move(lx + 3 * dx, ly, { steps: 4 }); await pg.mouse.up();
    await want(pg, { atoms: 6, bonds: 5 });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 3, bonds: 2 });
    // the count is the length of the drag: 900 px hold 26 bonds
    await pg.mouse.move(cx - 300, cy + 200); await pg.mouse.down(); await pg.mouse.move(cx - 100, cy + 200, { steps: 3 }); await pg.mouse.move(cx + 600, cy + 200, { steps: 3 }); await pg.mouse.up();
    await want(pg, { atoms: 3 + 27, bonds: 2 + 26 });
  });
  await step("chain tool by keyboard: the palette button is selected with Enter and with Space, a typed count shows its preview, Enter draws it from the focused atom, Backspace and Escape take the count back, one undo step", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0, bonds: 0 });
    for (const key of ["Enter", " "]) {
      await tool(pg, "select"); await want(pg, { tool: "select" });
      await reveal(pg, '[data-testid="d2-chain"]');
      await pg.focus('[data-testid="d2-chain"]'); await pg.keyboard.press(key); await want(pg, { tool: "chain" });
    }
    await pg.focus("#d2-canvas");
    // no atom yet: Enter draws two bonds from the middle and the focus is on the end
    await pg.keyboard.press("Enter"); await want(pg, { atoms: 3, bonds: 2 });
    await pg.keyboard.type("6"); await pg.keyboard.press("Backspace"); await pg.keyboard.type("4");
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.chainCount', { what: '4' })"));
    await want(pg, { atoms: 3, bonds: 2 });
    await shot(pg, "chain-keyboard");
    await pg.keyboard.press("Enter"); await want(pg, { atoms: 7, bonds: 6 });
    await pg.keyboard.type("5"); await pg.keyboard.press("Escape"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 9, bonds: 8, tool: "chain" });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 7, bonds: 6 });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 3, bonds: 2 });
  });
  await step("a curved arrow with the keyboard alone: a source and a target by Enter, the pair of the focused atom as the source, Escape cancels, Shift+Enter names the bond walked", async () => {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")), key = k => pg.keyboard.press(k);
    await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "select");
    await pg.focus("#d2-canvas");
    await key("Enter"); await want(pg, { atoms: 1 }); await key("Enter"); await want(pg, { atoms: 2, bonds: 1 });
    await key("n"); await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).atoms[1].el === "N"`);
    const [c, n] = (await doc()).atoms.map(a => a.id);
    await want(pg, { focus: 2 });
    await key("u"); await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).atoms[1].lp === 1`);
    // the pair of the nitrogen is the source, the carbon the target
    await key("k"); await want(pg, { tool: "curve:full" });
    await key("Enter");
    eq((await doc()).objects ?? [], []);
    await key("Home"); await want(pg, { focus: 1 });
    await key("Enter"); await want(pg, { objects: 1 });
    let o = (await doc()).objects[0];
    eq([o.t, o.from, o.to, o.fl], ["curve", n, c, true]);
    // Escape drops a source; the next Enter starts again
    await key("Enter"); await key("Escape"); await key("k"); await want(pg, { tool: "curve:full" });
    await key("Enter"); await key("Escape");
    eq((await doc()).objects.length, 1);
    // one electron, from the atom (Shift+Enter) to the bond walked to reach the carbon
    await key("Shift+K"); await want(pg, { tool: "curve:half" });
    await key("Home"); await want(pg, { focus: 1 });
    await key("Shift+Enter");
    for (const k of ["ArrowRight", "ArrowLeft", "ArrowUp", "ArrowDown"]) { if ((await state(pg)).focus === 2) break; await key(k); }
    await want(pg, { focus: 2 });
    await key("Shift+Enter");
    await want(pg, { objects: 2 });
    o = (await doc()).objects[1];
    eq([o.from, o.head, o.fl], [c, "half", undefined]);
    assert(o.to !== n && o.to !== c, "the target is the bond between the two atoms: " + o.to);
    await key("Control+z"); await want(pg, { objects: 1 });
  });

  await step("SMILES and molfile are added, a broken text is refused in words, an import is one undo step", async () => {
    await tool(pg, "clear");
    await pg.fill("#d2-text", "CC(=O)O"); await pg.click("#d2-add"); await want(pg, { atoms: 4, bonds: 3, warnings: 0 });
    const mol = await pg.evaluate("window.MZDRAW.save('molfile')");
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", mol); await pg.click("#d2-add"); await want(pg, { atoms: 4, bonds: 3 });
    eq(await pg.innerText("#d2-note"), "");                 // a molfile brings its own coordinates
    await pg.fill("#d2-text", "C1CC"); await pg.click("#d2-add");
    await until(pg, "document.querySelector('#d2-note').textContent.length > 0");
    eq(await pg.innerText("#d2-note"), await pg.evaluate("I18N.t('error.draw2.smiles')"));       // the sentence alone, no "Error:" in front
    eq((await state(pg)).atoms, 4);                         // a refused text changes nothing
    await tool(pg, "undo"); await want(pg, { atoms: 0 });  // one import is one undo step
    await tool(pg, "redo"); await want(pg, { atoms: 4 });
  });

  await step("a saved document added again keeps its ids small: saved, cleared and added forty times with the mouse and the keyboard in turn, never refused, the ids as few as the first time", async () => {
    await tool(pg, "clear");
    await pg.fill("#d2-text", "CCO"); await pg.click("#d2-add"); await want(pg, { atoms: 3, bonds: 2 });
    const spread = d => { const ids = [...d.atoms, ...d.bonds].map(x => x.id); return Math.max(...ids) - Math.min(...ids); };
    eq(spread(JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"))), 4);
    for (let i = 0; i < 40; i++) {
      const doc = await pg.evaluate("window.MZDRAW.save('mzdraw')");
      await tool(pg, "clear"); await want(pg, { atoms: 0 });
      await pg.fill("#d2-text", doc);
      if (i % 2) { await pg.focus("#d2-add"); await pg.keyboard.press("Enter"); } else await pg.click("#d2-add");
      await want(pg, { atoms: 3, bonds: 2 });                // never "That identifier is already in use, or too large."
      eq(await pg.innerText("#d2-note"), "");
    }
    const last = JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    eq(spread(last), 4);                                     // the five ids are still next to one another
    assert(last.next < 1000, "the ids grow by a few per round, they do not double: next is " + last.next);
    // the document added next to itself: the copy takes the next free ids
    await pg.fill("#d2-text", JSON.stringify(last)); await pg.click("#d2-add"); await want(pg, { atoms: 6, bonds: 4 });
    const both = JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    eq(both.next, last.next + 5);
    await tool(pg, "undo"); await want(pg, { atoms: 3 });  // still one undo step
    // the drawing the next steps start from (the acetic acid of the step above)
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", "CC(=O)O"); await pg.click("#d2-add"); await want(pg, { atoms: 4, bonds: 3 });
  });

  await step("a SMILES file: lines read by the OpenSMILES file rules, the broken line named, typed into the field and added with the keyboard", async () => {
    await smilesFile(pg, async () => { await pg.focus("#d2-add"); await pg.keyboard.press("Enter"); });
  });

  // js-5a: what a save writes is the module's answer (`save_plan`, `save_plans`): the page holds no table of formats
  await step("buttons from the module: the command palettes hold what the module lists, in its order; a button is pressed or disabled exactly when the module says so, after the mouse, the keyboard, a finger and a pen; a command of Arrange carries no pressed state", async () => {
    const c = await context(browser, { viewport: { width: 1280, height: 800 }, hasTouch: true });
    try {
      const p = c.pg;
      const spec = JSON.parse(await p.evaluate("window.MZDRAW.buttons()"));
      eq(spec.format, "buttons/1");
      // the palettes of the page are the module's, in its order, and each holds its buttons in the module's order
      eq(await p.evaluate(() => [...document.querySelectorAll(".pal[data-pal]")].map(e => e.dataset.pal).filter(i => ["tools", "file", "history", "edit", "view"].includes(i)).join()), spec.palettes.map(x => x.id).join());
      for (const pal of spec.palettes.filter(x => !x.general)) {
        eq(await p.evaluate(id => { const own = [...document.querySelectorAll(`#d2-pal-${id} .items > button, #d2-fly-${id} > button`)]; return own.map(b => b.dataset.cmd || b.dataset.opens || "").filter(Boolean).join(); }, pal.id), pal.items.join(), pal.id);
      }
      eq(await p.evaluate(() => [...document.querySelectorAll("#d2-fly-arrange > button")].map(b => b.dataset.cmd).join()), spec.arrange.items.join());
      // every button agrees with the module: pressed only if it is a toggle, and then as the module says; disabled as it says
      const agree = async what => {
        const r = await p.evaluate(() => {
          const bt = JSON.parse(window.MZDRAW.buttons()), bad = [];
          for (const b of document.querySelectorAll("button[data-cmd]")) {
            const k = b.dataset.cmd, pr = b.getAttribute("aria-pressed");
            if (bt.toggles.includes(k) ? pr !== String(bt.pressed.includes(k)) : pr !== null) bad.push(`${k} pressed=${pr}`);
            if (bt.gated.includes(k) && b.disabled !== bt.disabled.includes(k)) bad.push(`${k} disabled=${b.disabled}`);
          }
          return { bad, pressed: bt.pressed.join(), disabled: bt.disabled.join(), n: document.querySelectorAll("button[data-cmd]").length };
        });
        eq(r.bad.join("; "), "", what); assert(r.n > 40, "the buttons were looked at");
        return r;
      };
      let r = await agree("at the start");
      eq(r.disabled, "undo,redo,cut,copy,duplicate,paste");
      eq(await p.getAttribute('[data-testid="d2-align:left"]', "aria-pressed"), null);
      // the mouse: a tool, then a ring on the canvas
      await tool(p, "ring:6"); r = await agree("the ring tool by the mouse"); eq(r.pressed, "ring:6");
      const box = await p.locator("#d2-canvas").boundingBox(), [cx, cy] = [box.x + box.width / 2, box.y + box.height / 2];
      await p.mouse.click(cx, cy); await want(p, { atoms: 6 });
      r = await agree("a ring drawn"); eq(r.disabled, "redo,cut,copy,duplicate,paste");
      // the keyboard: select all, copy, undo
      await p.keyboard.press("Control+a"); r = await agree("all selected"); eq(r.disabled, "redo,paste");
      await p.keyboard.press("Control+c"); await until(p, "!JSON.parse(window.MZDRAW.buttons()).disabled.includes('paste')");
      r = await agree("copied"); eq(r.disabled, "redo");
      await p.keyboard.press("Control+z"); await want(p, { atoms: 0 });
      r = await agree("undone"); eq(r.disabled, "undo,cut,copy,duplicate");
      // a finger on the eraser, a pen on "move here" (which brings the select tool): the buttons follow
      const mid = async sel => { await reveal(p, sel); const b = await p.locator(sel).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
      let [x, y] = await mid('[data-testid="d2-erase"]');
      await p.touchscreen.tap(x, y); await want(p, { tool: "erase" });
      r = await agree("the eraser by a finger"); eq(r.pressed, "erase");
      [x, y] = await mid('[data-testid="d2-move-here"]');
      const cdp = await c.ctx.newCDPSession(p);
      const pen = (type, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
      await pen("mouseMoved", 0); await pen("mousePressed", 1); await pen("mouseReleased", 0);
      await until(p, "JSON.parse(window.MZDRAW.buttons()).pressed.includes('move-here')");
      r = await agree("move here by a pen"); eq(r.pressed, "select,move-here");
    } finally { await c.ctx.close(); }
  });

  await step("view from the module: an import is fitted by the module; the buttons Zoom in and Fit, the wheel, a finger and a pen change the view by the module's factors about its centre (a click lands where the module puts the atom); the page holds no factor and no delay of its own", async () => {
    const c = await context(browser, { viewport: { width: 1280, height: 800 }, hasTouch: true });
    try {
      const p = c.pg;
      const page = JSON.parse(await p.evaluate("window.MZDRAW.page()"));
      eq(page.format, "page/1"); eq(JSON.stringify(page.zoom), JSON.stringify({ in: 1.25, out: 0.8, wheel: 1.1 })); eq(page.autosave_ms, 1000); eq(page.settings_ms, 500);
      await p.fill("#d2-text", "CC"); await p.click("#d2-add"); await want(p, { atoms: 2 });
      const box = await p.locator("#d2-canvas").boundingBox(), [cx, cy] = [box.x + box.width / 2, box.y + box.height / 2];
      // the eraser tells where an atom is: a click that hits one leaves one atom, and the undo brings it back
      const hits = async (x, y) => { await tool(p, "erase"); await p.mouse.click(x, y); const n = JSON.parse(await p.evaluate("window.MZDRAW.state()")).atoms; if (n === 1) { await p.keyboard.press("Control+z"); await want(p, { atoms: 2 }); } return n === 1; };
      // fitted by the module after the import: 40 pixels per bond about the centre, so an atom is 20 pixels from it and nothing is at 61
      assert(await hits(cx + 20, cy), "the import is fitted"); assert(!await hits(cx + 61, cy), "nothing at 61 pixels yet");
      // the mouse: Zoom in five times about the centre (1.25^5 = 3.05): the atom is 61 pixels from it
      for (let i = 0; i < 5; i++) await tool(p, "zoom-in");
      assert(await hits(cx + 20 * page.zoom.in ** 5, cy), "zoomed in by the mouse"); assert(!await hits(cx + 20, cy), "and no longer at 20 (the bond is not an atom)");
      // the keyboard: Fit by Enter on its button brings the first view back
      const FIT = '[data-testid="d2-fit"]';
      await reveal(p, FIT); await p.focus(FIT); await p.keyboard.press("Enter");
      assert(await hits(cx + 20, cy), "fitted by the keyboard"); assert(!await hits(cx + 61, cy));
      // the wheel: seven notches towards the drawing over the right atom keep it still and send the left one to 20 - 40 * 1.1^7
      await p.mouse.move(cx + 20, cy);
      for (let i = 0; i < 7; i++) await p.mouse.wheel(0, -100);
      await p.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))");
      assert(await hits(cx + 20 - 40 * page.zoom.wheel ** 7, cy), "zoomed by the wheel about the pointer");
      // seven notches back: the first view again
      await p.mouse.move(cx + 20, cy);
      for (let i = 0; i < 7; i++) await p.mouse.wheel(0, 100);
      await p.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))");
      assert(await hits(cx - 20, cy), "the wheel back");
      // a trackpad: one swipe is many small wheel events; seventy of 10 pixels are those seven notches, not seventy of them
      const raf = () => p.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))");
      await p.mouse.move(cx + 20, cy);
      for (let i = 0; i < 70; i++) await p.mouse.wheel(0, -10);
      await raf();
      assert(await hits(cx + 20 - 40 * page.zoom.wheel ** 7, cy), "a trackpad swipe zooms by its distance");
      // a sideways swipe has no vertical movement: the view moves sideways by as far as the swipe went and does not zoom
      // (slice wheel-sideways: before it the view stayed where it was), and the swipe back brings it back
      await p.mouse.move(cx + 20, cy);
      for (let i = 0; i < 5; i++) await p.mouse.wheel(-30, 0);
      await raf();
      assert(await hits(cx + 170 - 40 * page.zoom.wheel ** 7, cy), "a sideways swipe moved the left atom 150 pixels to the right");
      assert(await hits(cx + 170, cy), "and the right atom with it: the zoom is the same");
      assert(!await hits(cx + 20 - 40 * page.zoom.wheel ** 7, cy), "nothing is left where the atom was");
      await p.mouse.move(cx - 90, cy + 40);
      for (let i = 0; i < 5; i++) await p.mouse.wheel(30, 0);
      await raf();
      assert(await hits(cx + 20 - 40 * page.zoom.wheel ** 7, cy), "the sideways swipe back");
      await p.mouse.move(cx + 20, cy);
      for (let i = 0; i < 70; i++) await p.mouse.wheel(0, 10);
      await raf();
      assert(await hits(cx - 20, cy), "the swipe back");
      // a browser that counts the wheel in lines sends 3 lines a notch (deltaMode 1): the page forwards the mode, seven such events are the seven notches
      const lines = dy => p.evaluate(([x, y, dy]) => { for (let i = 0; i < 7; i++) document.getElementById("d2-canvas").dispatchEvent(new WheelEvent("wheel", { deltaY: dy, deltaMode: 1, clientX: x, clientY: y, bubbles: true, cancelable: true })); }, [cx + 20, cy, dy]);
      await lines(-3); await raf();
      assert(await hits(cx + 20 - 40 * page.zoom.wheel ** 7, cy), "seven notches counted in lines");
      await lines(3); await raf();
      assert(await hits(cx - 20, cy), "and back");
      // a finger on Zoom in, five times; a pen on Fit
      const mid = async sel => { await reveal(p, sel); const b = await p.locator(sel).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
      for (let i = 0; i < 5; i++) { const [x, y] = await mid('[data-testid="d2-zoom-in"]'); await p.touchscreen.tap(x, y); }
      assert(await hits(cx + 20 * page.zoom.in ** 5, cy), "zoomed in by a finger");
      const [x, y] = await mid(FIT), cdp = await c.ctx.newCDPSession(p);
      const pen = (type, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
      await pen("mouseMoved", 0); await pen("mousePressed", 1); await pen("mouseReleased", 0);
      assert(await hits(cx + 20, cy), "fitted by a pen"); assert(!await hits(cx + 61, cy));
      // nothing of this changed the drawing
      eq(JSON.parse(await p.evaluate("window.MZDRAW.state()")).atoms, 2);
    } finally { await c.ctx.close(); }
  });

  await step("input rules from the module: the typed entries take as many characters as the module says; an element typed with blanks around it picks its tool, blanks alone ask nothing, a refused entry is marked; a line of text is taken as typed; the rows of data are made ready by the module (names trimmed, a row with no name dropped); the colour list starts with Automatic; the key that hides the palettes works from a button; by a finger and a pen too", async () => {
    const c = await context(browser, { viewport: { width: 1280, height: 800 }, hasTouch: true });
    try {
      const p = c.pg, state = async () => JSON.parse(await p.evaluate("window.MZDRAW.state()"));
      const page = JSON.parse(await p.evaluate("window.MZDRAW.page()"));
      eq(JSON.stringify(page.limits), JSON.stringify({ "ann.identifier": 200, atom: 3, "data.name": 80, label: 200, rotate: 200, scale: 200, text: 200 }));
      for (const [id, k] of [["d2-element", "atom"], ["d2-label", "label"], ["d2-text-tool", "text"], ["d2-rotate", "rotate"], ["d2-scale", "scale"]]) eq(await p.evaluate(i => document.getElementById(i).maxLength, id), page.limits[k], id);
      // the keyboard: an element with blanks around it; blanks alone; an entry that is no element
      await reveal(p, "#d2-element"); await p.fill("#d2-element", " Cl"); await p.press("#d2-element", "Enter"); await want(p, { tool: "atom:Cl" });
      eq(await p.innerText("#d2-live"), await p.evaluate("I18N.t('draw2.say.atomTool', { what: 'Cl' })"));
      await reveal(p, "#d2-element"); await p.fill("#d2-element", "  "); await p.press("#d2-element", "Enter");
      eq(await p.getAttribute("#d2-element", "aria-invalid"), null); eq((await state()).tool, "atom:Cl");
      await p.fill("#d2-element", "Xx"); await p.press("#d2-element", "Enter");
      eq(await p.getAttribute("#d2-element", "aria-invalid"), "true"); eq((await state()).tool, "atom:Cl");
      eq(await p.innerText("#d2-live"), await p.evaluate("I18N.t('error.draw2.atom')"));
      // a line of text keeps its blanks: it is the text to place
      await reveal(p, "#d2-text-tool"); await p.fill("#d2-text-tool", " two words"); await p.press("#d2-text-tool", "Enter"); await want(p, { tool: "text: two words" });
      // the rows of data, by the mouse: a name with blanks, a value that ends in empty lines, a row with no name
      await p.fill("#d2-text", "CCO"); await p.click("#d2-add"); await want(p, { atoms: 3 });
      await setOpen(p, "#d2-data-more", true);
      const first = "#d2-data fieldset:nth-of-type(1)";
      await p.click(`${first} button:nth-of-type(1)`); await p.click(`${first} button:nth-of-type(1)`);
      eq(await p.evaluate(f => document.querySelector(`${f} .d2-datum input`).maxLength, first), page.limits["data.name"]);
      await p.fill(`${first} .d2-datum:nth-of-type(1) input`, "  id "); await p.fill(`${first} .d2-datum:nth-of-type(1) textarea`, "7\n\n");
      await p.fill(`${first} .d2-datum:nth-of-type(2) textarea`, "a value with no name");
      await p.click(`${first} button:nth-of-type(2)`);
      await until(p, "document.querySelector('#d2-data-note').textContent === I18N.t('draw2.data.done', { n: 1 })");
      eq(JSON.stringify((await state()).outline[0].data), JSON.stringify([["id", "7"]]));
      // the colour list is the module's: Automatic first, then its palette
      const choices = JSON.parse(await p.evaluate("window.MZDRAW.colour_palette()"));
      eq(choices[0].key, "auto"); eq(choices[0].hex, "");
      eq(await p.evaluate(() => [...document.querySelectorAll("#d2-colour-list button")].map(b => b.dataset.testid).join()), choices.map(x => "d2-colour-" + x.key).join());
      // a finger picks a tool from a typed entry by its change (it leaves the field), a pen applies the rows again
      await reveal(p, "#d2-element"); await p.fill("#d2-element", "Br ");
      const mid = async sel => { await reveal(p, sel); const b = await p.locator(sel).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
      const cb = await p.locator("#d2-canvas").boundingBox();
      await p.evaluate(() => document.getElementById("d2-element").dispatchEvent(new Event("change", { bubbles: true })));
      await want(p, { tool: "atom:Br" });
      await p.touchscreen.tap(cb.x + cb.width / 2 + 120, cb.y + cb.height / 2 + 120); await want(p, { atoms: 4 });
      const [x, y] = await mid(`${first} button:nth-of-type(2)`), cdp = await c.ctx.newCDPSession(p);
      await p.evaluate("document.querySelector('#d2-data-note').textContent = ''");
      const pen = (type, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
      await pen("mouseMoved", 0); await pen("mousePressed", 1); await pen("mouseReleased", 0);
      await until(p, "document.querySelector('#d2-data-note').textContent.length > 0");
      eq(JSON.stringify((await state()).outline[0].data), JSON.stringify([["id", "7"]]));
      // the key that hides every palette, from a button of a palette (not the canvas): the module's list of such keys
      eq(JSON.stringify(page.global_keys), JSON.stringify(["Backslash"]));
      const hidden = () => p.evaluate(() => JSON.parse(window.MZDRAW.palettes(innerWidth, innerHeight, "")).all_hidden);
      eq(await hidden(), false);
      // in a text entry the key is a character, and nothing is hidden
      await reveal(p, "#d2-text"); await p.fill("#d2-text", "C"); await p.focus("#d2-text"); await p.keyboard.press("End"); await p.keyboard.press("\\");
      eq(await p.inputValue("#d2-text"), "C\\"); eq(await hidden(), false);
      // the keys forwarded from a button are those of the shortcut table as the settings have it: a key map that gives the
      // command another chord and takes the backslash away moves the key (the palettes are hidden and shown by the new chord,
      // the backslash does nothing), and the default brings it back
      const UNDO = '[data-testid="d2-undo"]';
      const allHidden = v => until(p, `JSON.parse(window.MZDRAW.palettes(innerWidth, innerHeight, '')).all_hidden === ${v}`);
      await p.evaluate(() => { window.MZDRAW.set("shortcuts.map.Ctrl+Alt+H=palettes.hide"); window.MZDRAW.set("shortcuts.map.Backslash="); });
      eq(JSON.stringify(JSON.parse(await p.evaluate("window.MZDRAW.page()")).global_keys), JSON.stringify(["Ctrl+Alt+H"]));
      await reveal(p, UNDO); await p.focus(UNDO); await p.keyboard.press("\\"); eq(await hidden(), false);
      await p.keyboard.press("Control+Alt+h"); await allHidden(true);
      await p.keyboard.press("Control+Alt+h"); await allHidden(false);
      // a chord of the key map as a layout types it, from the same button: Alt and a letter where Alt changes the character typed
      // (the physical key says the letter), a digit on a layout whose digit row types symbols (AZERTY: the key of 9 types a letter).
      // The page sends the typed key and the physical key, as the canvas does, and the module decides
      const typed = (key, code, mods = {}) => p.evaluate(([sel, key, code, mods]) => document.querySelector(sel).dispatchEvent(new KeyboardEvent("keydown", { key, code, bubbles: true, cancelable: true, ...mods })), [UNDO, key, code, mods]);
      await p.evaluate(() => { window.MZDRAW.set("shortcuts.map.Ctrl+Alt+H=default"); window.MZDRAW.set("shortcuts.map.Alt+H=palettes.hide"); window.MZDRAW.set("shortcuts.map.9=palettes.hide"); });
      eq(JSON.stringify(JSON.parse(await p.evaluate("window.MZDRAW.page()")).global_keys), JSON.stringify(["9", "Alt+H"]));
      await typed("\u02d9", "KeyH", { altKey: true }); await allHidden(true);
      await typed("\u02d9", "KeyH", { altKey: true }); await allHidden(false);
      await typed("\u00e7", "Digit9"); await allHidden(true);
      await typed("9", "Digit9", { shiftKey: true }); await allHidden(false);        // AZERTY: the digit is typed with Shift
      await typed("\u00e7", "KeyC"); eq(await hidden(), false);                      // the same letter from a letter key is no chord
      await p.evaluate(() => { for (const c of ["Alt+H", "9", "Backslash"]) window.MZDRAW.set(`shortcuts.map.${c}=default`); });
      // the backslash typed with AltGr (German, French and Spanish keyboards; Windows reports AltGr as Ctrl with Alt) is the plain
      // backslash, from the button and on the canvas; Ctrl with Alt on the key of the backslash itself is a chord and hides nothing
      const altgr = { ctrlKey: true, altKey: true };
      await typed("\\", "Minus", altgr); await allHidden(true);
      await p.evaluate(mods => document.getElementById("d2-canvas").dispatchEvent(new KeyboardEvent("keydown", { key: "\\", code: "Digit8", bubbles: true, cancelable: true, ...mods })), altgr); await allHidden(false);
      await typed("\\", "Backslash", altgr); eq(await hidden(), false);
      eq(JSON.stringify(JSON.parse(await p.evaluate("window.MZDRAW.page()")).global_keys), JSON.stringify(["Backslash"]));
      // from a button of a palette the module takes it: every palette is hidden
      await reveal(p, UNDO); await p.focus(UNDO); await p.keyboard.press("\\"); await until(p, "JSON.parse(window.MZDRAW.palettes(innerWidth, innerHeight, '')).all_hidden === true");
    } finally { await c.ctx.close(); }
  });

  await step("save routes from the module: every export button saves the file the module names (text, PDF bytes, a PNG drawn by the page); one click on Save follows export.default (SVG, then PDF, PNG and the document) by the keyboard; a finger and a pen save too; a format the drawing cannot be saved in says why and writes nothing", async () => {
    const c = await context(browser, { viewport: { width: 1280, height: 800 }, hasTouch: true });
    try {
      const p = c.pg;
      await p.fill("#d2-text", "CCO"); await p.click("#d2-add"); await want(p, { atoms: 3 });
      const plans = JSON.parse(await p.evaluate("window.MZDRAW.save_plans()")), by = Object.fromEntries(plans.map(x => [x.button, x]));
      eq(plans.filter(x => x.button).length, await p.locator('[id^="d2-ex-"]:not(#d2-ex-note)').count(), "a plan for every button of the export list");
      const saved = async press => { const [d] = await Promise.all([p.waitForEvent("download"), press()]); return d.suggestedFilename(); };
      // the mouse: each button of a format this drawing can be saved in
      for (const b of ["molfile", "v3000", "sdf", "smiles", "ket", "cdxml", "cml", "svg", "png", "pdf", "doc"]) {
        eq(await saved(() => saveAs(p, `#d2-ex-${b}`)), by[b].name, b);
      }
      // a reaction file needs an arrow: the module refuses, the page says why in the note and writes no file
      let none = true; p.once("download", () => { none = false; });
      await saveAs(p, "#d2-ex-rxn"); await until(p, "document.getElementById('d2-ex-note').textContent.length > 0");
      assert(none, "no file for a refused format");
      // the keyboard: one click on Save writes the default of the settings, whatever kind of file it is
      const SAVE = '[data-testid="d2-save"]';
      for (const [set, name] of [["", "drawing.svg"], ["export.default=pdf", "drawing.pdf"], ["export.default=png", "drawing.png"], ["export.default=smiles", "drawing.smi"], [`export.default=${by.doc.format}`, by.doc.name]]) {
        if (set) await p.evaluate(x => window.MZDRAW.set(x), set);
        eq(JSON.parse(await p.evaluate("window.MZDRAW.save_plan('')")).name, name);
        await reveal(p, SAVE); await p.focus(SAVE);
        eq(await saved(() => p.keyboard.press("Enter")), name, set || "the default");
      }
      // a finger and a pen on a button of the list
      await reveal(p, "#d2-ex-smiles");
      const tb = await p.locator("#d2-ex-smiles").boundingBox();
      eq(await saved(() => p.touchscreen.tap(tb.x + tb.width / 2, tb.y + tb.height / 2)), "drawing.smi");
      await reveal(p, "#d2-ex-molfile");
      const pb = await p.locator("#d2-ex-molfile").boundingBox(), cdp = await c.ctx.newCDPSession(p), [px, py] = [pb.x + pb.width / 2, pb.y + pb.height / 2];
      const pen = (type, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x: px, y: py, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
      eq(await saved(async () => { await pen("mouseMoved", 0); await pen("mousePressed", 1); await pen("mouseReleased", 0); }), "drawing.mol");
    } finally { await c.ctx.close(); }
  });

  await step("molfile (V2000 and V3000), SMILES, SVG, PNG and the mzdraw/1 document are saved as the module writes them; the pictures open again", async () => {
    const got = {};
    for (const [button, kind, name] of [["molfile", "molfile", "drawing.mol"], ["v3000", "molfile-v3000", "drawing-v3000.mol"], ["smiles", "smiles", "drawing.smi"], ["ket", "ket", "drawing.ket"], ["cdxml", "cdxml", "drawing.cdxml"], ["cml", "cml", "drawing.cml"],
      ["svg", "svg", "drawing.svg"], ["doc", "mzdraw", "drawing.mzdraw.json"]]) {
      const [d] = await Promise.all([pg.waitForEvent("download"), saveAs(pg, `#d2-ex-${button}`)]);
      eq(d.suggestedFilename(), name);
      got[kind] = readFileSync(await d.path(), "utf8");
      eq(got[kind], await pg.evaluate(`window.MZDRAW.save('${kind}')`));
    }
    assert(got.molfile.includes("V2000") && got.molfile.trimEnd().endsWith("M  END"), "a V2000 molfile");
    assert(got["molfile-v3000"].includes("V3000") && got["molfile-v3000"].includes("M  V30 COUNTS 4 3"), "a V3000 molfile");
    eq(got.smiles, "CC(=O)O");
    assert(got.cdxml.startsWith('<?xml version="1.0"') && got.cdxml.includes("<CDXML ") && (got.cdxml.match(/<n /g) || []).length === 4 && (got.cdxml.match(/<b /g) || []).length === 3, "a CDXML file");
    assert(got.cml.includes('<cml xmlns="http://www.xml-cml.org/schema"') && (got.cml.match(/<atom /g) || []).length === 4 && (got.cml.match(/<bond /g) || []).length === 3, "a CML file");
    const ket = JSON.parse(got.ket);
    assert(ket.root.nodes[0].$ref === "mol0" && ket.mol0.type === "molecule" && ket.mol0.atoms.length === 4 && ket.mol0.bonds.length === 3, "a KET file");
    assert(got.svg.startsWith("<svg") && got.svg.includes("<line") && got.svg.replaceAll("OH", "O").includes(">O<"), "an SVG with lines and labels");
    assert(got.svg.includes('role="img"') && /<title id="t-[0-9a-f]{8}">C2H4O2<\/title>/.test(got.svg) && got.svg.includes('xml:lang="en"'), "the SVG has a text alternative: the formula as its title");
    // pictures that open again: the SVG and the PNG carry the document; a PNG is 300 dpi of the SVG, drawn by the browser
    const [p] = await Promise.all([pg.waitForEvent("download"), saveAs(pg, "#d2-ex-png")]);
    eq(p.suggestedFilename(), "drawing.png");
    const png = readFileSync(await p.path()), plan = JSON.parse(await pg.evaluate("window.MZDRAW.png_plan()"));
    eq(png.subarray(1, 4).toString("latin1"), "PNG");
    if (shots) writeFileSync(path.join(shots, "drawing.png"), png);       // the saved file itself, next to the screenshots
    await shot(pg, "pictures");
    eq([png.readUInt32BE(16), png.readUInt32BE(20)].join("x"), `${plan.width}x${plan.height}`);
    assert(png.includes("pHYs") && png.includes("iTXt") && png.includes('"format":"mzdraw/1"'), "resolution and document are in the PNG");
    const ink = await pg.evaluate(async bytes => {
      const img = await createImageBitmap(new Blob([new Uint8Array(bytes)], { type: "image/png" })), c = new OffscreenCanvas(img.width, img.height), x = c.getContext("2d");
      x.drawImage(img, 0, 0); const d = x.getImageData(0, 0, img.width, img.height).data; let dark = 0, clear = 0;
      for (let i = 0; i < d.length; i += 4) { if (d[i + 3] < 255) clear++; if (d[i] + d[i + 1] + d[i + 2] < 300) dark++; }
      return { dark, clear, n: d.length / 4 };
    }, [...png]);
    assert(ink.clear === 0 && ink.dark > 200 && ink.dark < ink.n / 4, `white paper with ink on it (${JSON.stringify(ink)})`);
    for (const [name, mimeType, buffer] of [["drawing.svg", "image/svg+xml", Buffer.from(got.svg)], ["drawing.png", "image/png", png], ["drawing.ket", "application/json", Buffer.from(got.ket)], ["drawing.cdxml", "chemical/x-cdxml", Buffer.from(got.cdxml)], ["drawing.cml", "chemical/x-cml", Buffer.from(got.cml)]]) {
      await tool(pg, "clear"); await want(pg, { atoms: 0 });
      await pg.setInputFiles("#d2-file", { name, mimeType, buffer }); await want(pg, { atoms: 4, bonds: 3 });
      eq(await pg.evaluate("window.MZDRAW.save('smiles')"), "CC(=O)O");
      eq(await pg.innerText("#d2-note"), "");
    }
    await pg.setInputFiles("#d2-file", { name: "other.svg", mimeType: "image/svg+xml", buffer: Buffer.from('<svg xmlns="http://www.w3.org/2000/svg"><circle r="4"/></svg>') });
    await until(pg, "document.querySelector('#d2-note').textContent.length > 0");
    eq(await pg.innerText("#d2-note"), await pg.evaluate("I18N.t('error.draw2.svgPlain')"));
    eq((await state(pg)).atoms, 4);
    const doc = JSON.parse(got.mzdraw);
    assert(doc.format === "mzdraw/1" && doc.atoms.length === 4 && doc.bonds.length === 3, "an mzdraw/1 document");
  });

  await step("formats: an SDF adds every record, R groups come back, what is out of scope is listed in words, the files are read back", async () => {
    const before = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    // three synthetic records: ethanol, a ring with a numbered R group, a chain with a query atom, a query bond and an S-group
    await pg.fill("#d2-text", "CCO"); await pg.click("#d2-add"); await want(pg, { atoms: 3 });
    const ethanol = await pg.evaluate("window.MZDRAW.save('molfile')");
    const ring = ethanol.replace("M  END", "M  RGP  1   3   5\nM  END").split("\n").map((l, i) => i === 6 ? l.slice(0, 31) + "R# " + l.slice(34) : l).join("\n");
    const query = ethanol.replace("M  END", "M  STY  1   1 SUP\nM  END").split("\n")
      .map((l, i) => i === 4 ? l.slice(0, 31) + "A  " + l.slice(34) : i === 8 ? l.slice(0, 6) + "  6" + l.slice(9) : l).join("\n");
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", [ethanol, ring, query].join("\n$$$$\n") + "\n$$$$\n"); await pg.click("#d2-add");
    await want(pg, { atoms: 9, bonds: 6 });
    const say = k => pg.evaluate(([key, n]) => globalThis.I18N.t(key, { n }), k);
    eq(await pg.innerText("#d2-note"), [await say(["draw2.import.records", 3]), await say(["draw2.import.queryAtoms", 1]), await say(["draw2.import.queryBonds", 1]),
      await say(["draw2.import.sgroups", 1])].join(" "));
    assert((await pg.innerText("#d2-note")).includes("3 records"), "the count is in the sentence");
    const doc = JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    eq(doc.atoms.map(a => a.lab || "").join(","), ",,,,,R5,R,,");
    await shot(pg, "formats");
    // each form written is read back to the same SMILES: by the Add field for the molfiles, as a file for the SMILES
    const smiles = await pg.evaluate("window.MZDRAW.save('smiles')");
    eq(smiles, "CCO.CC[*:5].[*]CO");
    for (const kind of ["molfile", "molfile-v3000"]) {
      const text = await pg.evaluate(`window.MZDRAW.save('${kind}')`);
      await tool(pg, "clear"); await want(pg, { atoms: 0 });
      await pg.fill("#d2-text", text); await pg.click("#d2-add"); await want(pg, { atoms: 9, bonds: 6 });
      eq(await pg.evaluate("window.MZDRAW.save('smiles')"), smiles);
      eq(await pg.innerText("#d2-note"), "");
    }
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.setInputFiles("#d2-file", { name: "three.smi", mimeType: "text/plain", buffer: Buffer.from("CCO ethanol\nCC[*:5] ring\n[*]CO query\n") });
    await want(pg, { atoms: 9, bonds: 6 });
    eq(await pg.evaluate("window.MZDRAW.save('smiles')"), smiles);
    // three lines are three records: the note says it, as it does for an SDF
    eq(await pg.innerText("#d2-note"), (await say(["draw2.import.placeholder", 1])) + " " + (await say(["draw2.import.records", 3])));
    // the data of a structure: the data fields of an SDF record are read, shown, edited, undone and written
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", `${ethanol}\n>  <name>\nethanol (synthetic)\n\n>  <note>\nline one\nline two\n\n$$$$\n${ethanol}\n$$$$\n`); await pg.click("#d2-add");
    await want(pg, { atoms: 6, bonds: 4 });
    await setOpen(pg, "#d2-data-more", true);
    const rows = () => pg.evaluate("[...document.querySelectorAll('#d2-data fieldset')].map(f => [...f.querySelectorAll('.d2-datum')].map(r => [r.children[0].value, r.children[1].value]))");
    eq(await rows(), [[["name", "ethanol (synthetic)"], ["note", "line one\nline two"]], []]);
    const first = "#d2-data fieldset:nth-of-type(1)", second = "#d2-data fieldset:nth-of-type(2)";
    await pg.fill(`${first} .d2-datum:nth-of-type(1) textarea`, "ethanol, absolute");
    await pg.click(`${first} button:nth-of-type(1)`);    // Add a field
    await pg.keyboard.type("purity"); await pg.keyboard.press("Tab"); await pg.keyboard.type("99.8 %");       // by keyboard
    await pg.click(`${first} button:nth-of-type(2)`);    // Apply
    await until(pg, "document.querySelector('#d2-data-note').textContent.length > 0");
    eq(await pg.innerText("#d2-data-note"), await pg.evaluate("I18N.t('draw2.data.done', { n: 3 })"));
    eq(await rows(), [[["name", "ethanol, absolute"], ["note", "line one\nline two"], ["purity", "99.8 %"]], []]);
    await shot(pg, "data");
    const [sd] = await Promise.all([pg.waitForEvent("download"), saveAs(pg, "#d2-ex-sdf")]);
    eq(sd.suggestedFilename(), "drawing.sdf");
    const sdfOut = readFileSync(await sd.path(), "utf8");
    eq(sdfOut, await pg.evaluate("window.MZDRAW.save('sdf')"));
    assert(sdfOut.split("$$$$\n").length === 3 && sdfOut.includes("M  END\n>  <name>\nethanol, absolute\n\n>  <note>\nline one\nline two\n\n>  <purity>\n99.8 %\n\n$$$$\n"), "an SDF of two records, the first with its three fields");
    // a name an SDF could not hold is refused in words and nothing changes; emptying a name takes the field away; undo brings it back
    await pg.fill(`${second} .d2-datum:nth-of-type(1) input`, "x").catch(() => { });
    await pg.click(`${second} button:nth-of-type(1)`); await pg.keyboard.type("a<b"); await pg.keyboard.press("Tab"); await pg.keyboard.type("v");
    await pg.click(`${second} button:nth-of-type(2)`);
    await until(pg, "document.querySelector('#d2-data-note').textContent === I18N.t('error.draw2.data')");
    eq(await pg.evaluate("window.MZDRAW.save('sdf')"), sdfOut);
    await pg.fill(`${first} .d2-datum:nth-of-type(2) input`, ""); await pg.click(`${first} button:nth-of-type(2)`);
    await until(pg, "document.querySelector('#d2-data-note').textContent === I18N.t('draw2.data.done', { n: 2 })");
    eq((await rows())[0], [["name", "ethanol, absolute"], ["purity", "99.8 %"]]);
    await tool(pg, "undo");
    await until(pg, "document.querySelectorAll('#d2-data fieldset:nth-of-type(1) .d2-datum').length === 3");
    eq(await pg.evaluate("window.MZDRAW.save('sdf')"), sdfOut);
    // the saved file opens again with its data
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.setInputFiles("#d2-file", { name: "drawing.sdf", mimeType: "chemical/x-mdl-sdfile", buffer: Buffer.from(sdfOut) }); await want(pg, { atoms: 6, bonds: 4 });
    eq((await rows())[0], [["name", "ethanol, absolute"], ["note", "line one\nline two"], ["purity", "99.8 %"]]);
    await setOpen(pg, "#d2-data-more", false);
    // the annotation of a structure: a confidence level of the scale, an identifier, evidence; drawn, saved, read back, undone
    await setOpen(pg, "#d2-ann-more", true);
    const af = "#d2-ann fieldset:nth-of-type(1)", lv = `${af} .d2-annf:nth-of-type(2) select`, sc = `${af} .d2-annf:nth-of-type(1) select`;
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-ann fieldset:nth-of-type(1) .d2-annf:nth-of-type(2) select option')].map(o => o.value)"), ["", "1", "2a", "2b", "3", "4", "5"]);
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-ann fieldset:nth-of-type(1) .d2-annf:nth-of-type(1) select option')].map(o => o.value)"), ["schymanski-2014", "charbonnet-2022"]);
    eq(await pg.innerText("#d2-ann-kinds"), await pg.evaluate("I18N.t('draw2.ann.kinds', { list: JSON.parse(window.MZDRAW.ann_schema()).kinds.join(', ') })"));
    await pg.selectOption(lv, "2b");
    await pg.fill(`${af} input`, "ethanol (synthetic)");
    await pg.focus(`${af} .d2-annf:nth-of-type(4) textarea`); await pg.keyboard.type("diagnostic-fragment: m/z 31.0178"); await pg.keyboard.press("Enter"); await pg.keyboard.type("rt-standard");   // by keyboard
    await pg.click(`${af} button`);
    await until(pg, "document.querySelector('#d2-ann-note').textContent === I18N.t('draw2.ann.done', { level: '2b' })");
    const levels = () => pg.evaluate("JSON.parse(window.MZDRAW.state()).outline.map(s => s.ann && [s.ann.level, s.ann.identifier, s.ann.evidence, s.ann.entries])");
    eq(await levels(), [["2b", "ethanol (synthetic)", "diagnostic-fragment: m/z 31.0178\nrt-standard", 1], null]);
    assert((await pg.innerText("#d2-outline li:nth-of-type(1)")).endsWith(await pg.evaluate("I18N.t('draw2.outline.level', { level: '2b' })")), "the level is said in the list of what is drawn");
    assert((await pg.evaluate("window.MZDRAW.strings()")).includes("L2b"), "the level is painted under its structure");
    await shot(pg, "annotation");
    const annSdf = await pg.evaluate("window.MZDRAW.save('sdf')");
    assert(annSdf.includes(">  <MZLAB_LEVEL>\n2b\n\n>  <MZLAB_IDENTIFIER>\nethanol (synthetic)\n\n>  <MZLAB_EVIDENCE>\ndiagnostic-fragment: m/z 31.0178\nrt-standard\n\n>  <MZLAB_ANN>\n[{"), "the annotation is in the SDF");
    assert((await pg.evaluate("window.MZDRAW.save('svg')")).includes(">L2b</text>"), "and in the picture");
    // a level that is not one word is refused in words and nothing changes; a second entry is a history; undo goes back one entry
    await pg.fill(`${af} .d2-annf:nth-of-type(4) textarea`, "a b: c"); await pg.click(`${af} button`);
    await until(pg, "document.querySelector('#d2-ann-note').textContent === I18N.t('error.draw2.ann')");
    eq(await pg.evaluate("window.MZDRAW.save('sdf')"), annSdf);
    await pg.fill(`${af} .d2-annf:nth-of-type(4) textarea`, "rt-standard: synthetic standard"); await pg.selectOption(lv, "1"); await pg.click(`${af} button`);
    await until(pg, "document.querySelector('#d2-ann-note').textContent === I18N.t('draw2.ann.done', { level: '1' })");
    eq((await levels())[0], ["1", "ethanol (synthetic)", "rt-standard: synthetic standard", 2]);
    eq(await pg.innerText(`${af} p.hint`), await pg.evaluate("I18N.t('draw2.ann.history', { n: 2 })"));
    await tool(pg, "undo");
    await until(pg, "JSON.parse(window.MZDRAW.state()).outline[0].ann.level === '2b'");
    eq(await pg.evaluate("window.MZDRAW.save('sdf')"), annSdf);
    // the SDF opens again with the annotation; a level of another scale in a file is kept and offered as it is written
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", annSdf.replace("<MZLAB_LEVEL>\n2b", "<MZLAB_LEVEL>\n3a").replace(/>  <MZLAB_ANN>\n.*\n\n/, "")); await pg.click("#d2-add"); await want(pg, { atoms: 6, bonds: 4 });
    eq((await levels())[0], ["3a", "ethanol (synthetic)", "diagnostic-fragment: m/z 31.0178\nrt-standard", 1]);
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-ann fieldset:nth-of-type(1) .d2-annf:nth-of-type(2) select option')].map(o => o.value)"), ["", "1", "2a", "2b", "3", "4", "5", "3a"]);
    eq(await pg.inputValue(lv), "3a");
    // the PFAS scale, chosen with the keyboard: the level list follows the scale, the entry says its scale
    await pg.focus(sc); await pg.keyboard.press("ArrowDown");
    eq(await pg.inputValue(sc), "charbonnet-2022");
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-ann fieldset:nth-of-type(1) .d2-annf:nth-of-type(2) select option')].map(o => o.value)"), ["", "1a", "1b", "2a", "2b", "2c", "3a", "3b", "3c", "3d", "4", "5a", "5b"]);
    await pg.focus(lv); await pg.keyboard.press("Home"); for (let k = 0; k < 5; k++) await pg.keyboard.press("ArrowDown");
    eq(await pg.inputValue(lv), "2c");
    await pg.click(`${af} button`);
    await until(pg, "document.querySelector('#d2-ann-note').textContent === I18N.t('draw2.ann.done', { level: '2c' })");
    eq(await pg.evaluate("(a => a.scale + '/' + a.known)(JSON.parse(window.MZDRAW.state()).outline[0].ann)"), "charbonnet-2022/true");
    assert((await pg.innerText("#d2-outline li:nth-of-type(1)")).endsWith(await pg.evaluate("I18N.t('draw2.outline.level', { level: '2c' })")), "the PFAS level is said in the list of what is drawn");
    assert((await pg.evaluate("window.MZDRAW.strings()")).includes("L2c"), "and painted");
    assert((await pg.evaluate("window.MZDRAW.save('sdf')")).includes('"scale":"charbonnet-2022"'), "the scale is in the SDF");
    await pg.selectOption(lv, ""); await pg.click(`${af} button`);
    await until(pg, "document.querySelector('#d2-ann-note').textContent === I18N.t('draw2.ann.gone', { level: '' })");
    eq(await levels(), [null, null]);
    await setOpen(pg, "#d2-ann-more", false);
    // labels that do not crowd: the bond of an O(-) stops after the minus sign, and starts earlier without the charge
    const bondStart = async (/** @type {string} */ first) => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 });
      await pg.fill("#d2-text", `{"format":"mzdraw/1","next":4,"atoms":[{"id":1,${first},"x":0.0,"y":0.0},{"id":2,"el":"C","x":1.0,"y":0.0}],"bonds":[{"id":3,"a":1,"b":2,"o":1}]}`); await pg.click("#d2-add"); await want(pg, { atoms: 2, bonds: 1 });
      return pg.evaluate("(() => { const d = window.MZDRAW.scene(), s = window.MZDRAW.strings(), out = { line: 0, minus: 0, size: 0 }; for (let i = 0; i < d.length;) { if (d[i] === 1) out.line = Math.min(d[i + 1], d[i + 3]); if (d[i] === 2 && s[d[i + 5]] === '\u2212') { out.minus = d[i + 1]; out.size = d[i + 3]; } i += d[i] === 1 || d[i] === 2 ? 7 : d[i] === 3 ? 6 : d[i] === 6 ? 8 : 5; } return out; })()");
    };
    const bare = await bondStart('"el":"O"'), anion = await bondStart('"el":"O","chg":-1');
    assert(anion.size > 0 && anion.line >= anion.minus + anion.size * 0.5, `the bond starts after the minus sign: ${JSON.stringify(anion)}`);
    assert(anion.line > bare.line + 1, "and later than without a charge");
    // the NH between two bonds (the bottom of a ring) has its H under the N; a Cl keeps its bond clear of both letters
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", '{"format":"mzdraw/1","next":8,"atoms":[{"id":1,"el":"N","x":0.0,"y":0.0},{"id":2,"el":"C","x":-0.866,"y":0.5},{"id":3,"el":"C","x":0.866,"y":0.5},{"id":4,"el":"Cl","x":1.732,"y":0.0}],"bonds":[{"id":5,"a":1,"b":2,"o":1},{"id":6,"a":1,"b":3,"o":1},{"id":7,"a":3,"b":4,"o":1}]}'); await pg.click("#d2-add"); await want(pg, { atoms: 4, bonds: 3 });
    const placed = await pg.evaluate("(() => { const d = window.MZDRAW.scene(), s = window.MZDRAW.strings(), out = {}; let far = 0; for (let i = 0; i < d.length;) { if (d[i] === 1) far = Math.max(far, d[i + 1], d[i + 3]); if (d[i] === 2) out[s[d[i + 5]]] = [d[i + 1], d[i + 2], d[i + 3]]; i += d[i] === 1 || d[i] === 2 ? 7 : d[i] === 3 ? 6 : d[i] === 6 ? 8 : 5; } out.far = far; return out; })()");
    assert(placed.H[1] > placed.N[1] + placed.N[2] * 0.6 && Math.abs(placed.H[0] + placed.H[2] * 0.35 - placed.N[0]) < 1, `the H stands under the N: ${JSON.stringify(placed)}`);
    assert(placed.far <= placed.Cl[0] - placed.Cl[2] * 0.45, `the bond stops before the Cl: ${JSON.stringify(placed)}`);
    await shot(pg, "crowding");
    // a reaction file: read with its roles (reactant, arrow, product), saved again; a drawing without an arrow is refused in words
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", `$RXN\n\n  synthetic\n\n  1  1\n$MOL\n${ethanol}\n$MOL\n${ethanol}\n`); await pg.click("#d2-add");
    await want(pg, { atoms: 6, bonds: 4, objects: 1 });
    eq(await pg.innerText("#d2-note"), "");
    const [r] = await Promise.all([pg.waitForEvent("download"), saveAs(pg, "#d2-ex-rxn")]);
    eq(r.suggestedFilename(), "drawing.rxn");
    const rxn = readFileSync(await r.path(), "utf8");
    eq(rxn, await pg.evaluate("window.MZDRAW.save('rxn')"));
    assert(rxn.startsWith("$RXN\n") && rxn.includes("\n  1  1\n$MOL\n") && rxn.split("$MOL\n").length === 3, "a reaction file with one reactant and one product");
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.setInputFiles("#d2-file", { name: "drawing.rxn", mimeType: "chemical/x-mdl-rxnfile", buffer: Buffer.from(rxn) }); await want(pg, { atoms: 6, bonds: 4, objects: 1 });
    await tool(pg, "clear"); await pg.fill("#d2-text", "CCO"); await pg.click("#d2-add"); await want(pg, { atoms: 3 });
    await saveAs(pg, "#d2-ex-rxn");
    await until(pg, "document.querySelector('#d2-ex-note').textContent.length > 0");
    eq(await pg.innerText("#d2-ex-note"), await pg.evaluate("I18N.t('error.draw2.rxnArrow')"));
    await saveAs(pg, "#d2-ex-smiles"); await until(pg, "document.querySelector('#d2-ex-note').textContent === ''");       // the next save clears the note
    // back to what the next steps expect
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", before); await pg.click("#d2-add"); await want(pg, { atoms: 4, bonds: 3 });
  });

  await step("zoom, fit and the wheel change the view, not the document; the canvas has ink", async () => {
    const before = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    for (const t of ["zoom-in", "zoom-in", "zoom-out", "fit"]) await tool(pg, t);
    await pg.mouse.move(cx, cy); await pg.mouse.wheel(0, -300);
    await pg.evaluate("new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))");
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), before);       // the view never changes the document
    const ink = await pg.evaluate("(() => { const c = document.querySelector('#d2-canvas'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i]) n++; return n; })()");
    assert(ink > 200, "ink " + ink);
    await shot(pg, "acetic-acid");
  });

  await step("bond display: the double-bond tool walks the side of the second line, the dashed tools and the menu set the kind, by mouse and keyboard, each one undo step", async () => {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    const bond = async () => (await doc()).bonds[0];
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:2"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1, tool: "bond:2" });
    const mid = [cx + 17, cy - 10], sides = [], svgs = [];
    for (let i = 0; i < 4; i++) {
      await pg.mouse.click(...mid);
      await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].pos !== ${JSON.stringify(i ? sides[i - 1] : undefined)}`);
      sides.push((await bond()).pos); svgs.push(await pg.evaluate("window.MZDRAW.save('svg')"));
    }
    eq(sides, ["l", "c", "r", undefined]);                                     // auto leaves the document as it was drawn
    eq(new Set(svgs.slice(0, 3)).size, 3, "three sides, three drawings");
    assert(!(await pg.evaluate("window.MZDRAW.save('mzdraw')")).includes('"pos"'), "auto writes no field");
    // the dashed tools of the bonds palette: a click on the bond sets the kind, a second click takes it away
    const lines = async () => (await pg.evaluate("window.MZDRAW.save('svg')")).split("<line").length;
    const plain = await lines();
    await tool(pg, "bond:dash"); await want(pg, { tool: "bond:dash" });
    await pg.mouse.click(...mid); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'dash'");
    assert(await lines() > plain, "a dashed line is more lines");
    await pg.mouse.click(...mid); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === undefined");
    // keyboard: the palette entry takes Enter, then the canvas takes the click
    await reveal(pg, '[data-testid="d2-bond:bdash"]'); await pg.focus('[data-testid="d2-bond:bdash"]'); await pg.keyboard.press("Enter"); await want(pg, { tool: "bond:bdash" });
    await pg.mouse.click(...mid); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'bdash'");
    await shot(pg, "bond-display");
    // the context menu of a double bond: the side and the line style
    await tool(pg, "select");
    await pg.mouse.click(...mid, { button: "right" });
    await pg.click('[data-testid="d2-ctx-bond.pos"]'); await pg.click('[data-testid="d2-ctx-bond.pos.r"]'); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].pos === 'r'");
    await pg.mouse.click(...mid, { button: "right" });
    await pg.click('[data-testid="d2-ctx-bond.k"]'); await pg.click('[data-testid="d2-ctx-bond.k.hash"]'); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'hash'");
    // the command log says it, and undo takes each away
    const log = JSON.parse(await pg.evaluate("window.MZDRAW.save('log')"));
    eq(log.slice(-2).map(o => [o.op, o.pos, o.k]), [["bond.set", "r", undefined], ["bond.set", undefined, "hash"]]);
    await tool(pg, "undo"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'bdash'");
    await tool(pg, "undo"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].pos === undefined");
    // the molfile holds none of them and the page says so
    assert(!(await pg.evaluate("window.MZDRAW.save('molfile')")).includes("dash"), "no dashes in a molfile");
  });

  await step("bond kinds: bold, dative and hydrogen bonds by the tools, the keyboard and the menu; a dative bond needs a single bond; each press is one undo step", async () => {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    const bond = async () => (await doc()).bonds[0];
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:1"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1, tool: "bond:1" });
    const mid = [cx + 17, cy - 10], first = await bond(), svgOf = () => pg.evaluate("window.MZDRAW.save('svg')");
    const plain = await svgOf();
    await tool(pg, "bond:bold"); await want(pg, { tool: "bond:bold" });
    await pg.mouse.click(...mid); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'bold'");
    const bold = await svgOf(); assert(bold !== plain, "a bold bond is drawn heavier");
    // keyboard: the palette entry takes Enter, then the canvas takes the click; the kind of a bond is the one of the tool (not a toggle)
    await reveal(pg, '[data-testid="d2-bond:dative"]'); await pg.focus('[data-testid="d2-bond:dative"]'); await pg.keyboard.press("Enter"); await want(pg, { tool: "bond:dative" });
    await pg.mouse.click(...mid); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'dative'");
    const dative = await svgOf(); assert(dative.includes("<polygon") && !plain.includes("<polygon"), "the arrow head is a filled triangle");
    // the files that have a place for it: V3000 type 9 from the donor, KET type 9, CDXML Order="dative"; a V2000 molfile writes a single bond
    assert((await pg.evaluate("window.MZDRAW.save('molfile-v3000')")).includes(" 9 1 2"), "V3000 type 9, donor first");
    assert((await pg.evaluate("window.MZDRAW.save('ket')")).includes('"type":9'), "KET type 9");
    assert((await pg.evaluate("window.MZDRAW.save('cdxml')")).includes('Order="dative"'), "CDXML dative");
    assert(!(await pg.evaluate("window.MZDRAW.save('molfile')")).includes("V3000"), "a V2000 molfile");
    // the menu: the kinds the bond can take, then the choice, then the reverse (offered for a dative bond)
    await tool(pg, "select");
    await pg.mouse.click(...mid, { button: "right" });
    await pg.click('[data-testid="d2-ctx-bond.k"]'); await pg.click('[data-testid="d2-ctx-bond.k.hbond"]'); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'hbond'");
    const dots = await svgOf(); assert(dots.split("<line").length > plain.split("<line").length + 3, "a hydrogen bond is dots");
    assert((await pg.evaluate("window.MZDRAW.save('molfile-v3000')")).includes(" 10 1 2"), "V3000 type 10");
    await pg.mouse.click(...mid, { button: "right" });
    await pg.click('[data-testid="d2-ctx-bond.k"]'); await pg.click('[data-testid="d2-ctx-bond.k.dative"]'); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'dative'");
    await pg.mouse.click(...mid, { button: "right" });
    await pg.click('[data-testid="d2-ctx-bond.reverse"]'); await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].a === ${first.b}`);
    assert((await svgOf()) !== dative, "the head moves to the other atom");
    assert((await pg.evaluate("window.MZDRAW.save('molfile-v3000')")).includes(" 9 2 1"), "V3000 type 9, the other atom first");
    // a dative bond is single: the double-bond tool makes it double and the kind goes; the dative tool on a double bond makes it single
    await tool(pg, "bond:2"); await pg.mouse.click(...mid); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].o === 2");
    eq((await bond()).k, undefined);
    await tool(pg, "bond:dative"); await pg.mouse.click(...mid); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'dative'");
    eq((await bond()).o, 1);
    // the command log says each press once, and undo takes them back one by one
    const log = JSON.parse(await pg.evaluate("window.MZDRAW.save('log')"));
    eq(log.slice(-4).map(o => [o.op, o.k, o.rev, o.o]), [["bond.set", "dative", undefined, undefined], ["bond.set", undefined, true, undefined], ["bond.set", undefined, undefined, 2], ["bond.set", "dative", undefined, 1]]);
    const steps = [[undefined, 2], ["dative", 1], ["dative", 1], ["hbond", 1], ["dative", 1], ["bold", 1], [undefined, 1]];
    for (const [k, o] of steps) { await tool(pg, "undo"); await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === ${JSON.stringify(k) ?? "undefined"}`); eq((await bond()).o ?? 1, o); }
    eq(await bond(), first);
    // the drawing of the three kinds on one canvas, as a document opened from a file
    const kinds = { format: "mzdraw/1", next: 14, atoms: [{ id: 1, el: "N", x: 0, y: 0 }, { id: 2, el: "B", x: 2, y: 0 }, { id: 3, el: "O", x: 4, y: 0 }, { id: 4, el: "C", x: 6, y: 0 }, { id: 5, el: "C", x: 8, y: 0 }],
      bonds: [{ id: 10, a: 1, b: 2, o: 1, k: "dative" }, { id: 11, a: 3, b: 2, o: 1, k: "hbond" }, { id: 12, a: 3, b: 4, o: 1, k: "bold" }, { id: 13, a: 4, b: 5, o: 1 }] };
    await pg.evaluate(t => /** @type {any} */ (window).MZDRAW.open(t), JSON.stringify(kinds)); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg);
    await want(pg, { atoms: 5, bonds: 4 });
    eq((await doc()).bonds.map(b => b.k), ["dative", "hbond", "bold", undefined]);
    await shot(pg, "bond-kinds");
  });

  await step("wedge tools, rotate and flip, copy, cut, paste and duplicate by keyboard and by buttons", async () => {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    /** per bond: the position of its narrow-end atom in the atom list, and its mark (ids go on after a cleared canvas) */
    const marks = async () => { const d = await doc(); return d.bonds.map(b => [d.atoms.findIndex(a => a.id === b.a), b.s || 0]); };
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:up"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1, tool: "bond:up" });
    eq(await marks(), [[0, 1]]);
    assert((await pg.evaluate("window.MZDRAW.save('molfile')")).includes("  1  2  1  1"), "the molfile carries the wedge");
    assert((await pg.evaluate("window.MZDRAW.save('svg')")).includes("<polygon"), "the SVG paints the wedge");
    await pg.mouse.click(cx + 17, cy - 10);                 // the middle of the bond: the same wedge again turns it around
    await until(pg, "(() => { const d = JSON.parse(window.MZDRAW.save('mzdraw')); return d.bonds[0].a === d.atoms[1].id; })()");
    assert((await pg.evaluate("window.MZDRAW.save('molfile')")).includes("  2  1  1  1"), "the narrow end is written first");
    await pg.focus("#d2-canvas");
    await pg.keyboard.press("Shift+W"); await want(pg, { tool: "bond:down" });
    await pg.mouse.click(cx, cy); await want(pg, { atoms: 3, bonds: 2 });      // a hashed bond sprouts from the atom, narrow end there
    eq(await marks(), [[1, 1], [0, 2]]);
    await pg.keyboard.press("y"); await want(pg, { tool: "bond:wavy" });
    assert(await pg.isDisabled('[data-testid="d2-copy"]') && await pg.isDisabled('[data-testid="d2-paste"]'), "nothing selected, nothing copied yet");
    // keyboard: the system clipboard carries the document and a molfile
    await pg.keyboard.press("Control+a"); await want(pg, { selected: 5 });
    await pg.keyboard.press("Control+c");
    await until(pg, "!document.querySelector('[data-testid=\"d2-paste\"]').disabled");
    await pg.keyboard.press("Control+v"); await want(pg, { atoms: 6, bonds: 4, tool: "select", selected: 5 });
    eq((await doc()).bonds.map(b => b.s || 0), [1, 2, 1, 2]);
    await pg.keyboard.press("Control+x"); await want(pg, { atoms: 3, bonds: 2, selected: 0 });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 6 });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 3 });
    // buttons: duplicate, rotate, flip; each is one undo step
    await pg.keyboard.press("Control+a");
    await tool(pg, "duplicate"); await want(pg, { atoms: 6, bonds: 4, selected: 5 });
    const before = await doc();
    await tool(pg, "rotate-l");
    const turned = await doc();
    assert(turned.atoms[3].x !== before.atoms[3].x && turned.atoms[0].x === before.atoms[0].x, "only the selected copy turns");
    await tool(pg, "flip-h"); await tool(pg, "flip-v");
    await tool(pg, "undo"); await tool(pg, "undo"); await tool(pg, "undo");
    eq(await doc(), before);
    await pg.keyboard.press("Control+d"); await want(pg, { atoms: 9, bonds: 6 });
    await tool(pg, "copy"); await tool(pg, "paste"); await want(pg, { atoms: 12, bonds: 8 });
    await shot(pg, "wedges");
    // a text from another program is pasted as a structure; a text that is none says why
    await pg.evaluate("(() => { const d = new DataTransfer(); d.setData('text/plain', 'C[C@H](N)O'); document.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); })()");
    await want(pg, { atoms: 16, bonds: 11, selected: 7 });
    assert((await doc()).bonds.slice(8).some(b => b.s), "the stereo of the SMILES arrives as a wedge");
    await pg.evaluate("(() => { const d = new DataTransfer(); d.setData('text/plain', 'not a structure ((('); document.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); })()");
    await until(pg, "document.querySelector('#d2-live').textContent === I18N.t('error.draw2.smiles')");
    eq((await state(pg)).atoms, 16);
  });

  await step("stereo guard, mouse and keyboard: a rigid nudge and a turn say nothing, a mirror and a drag of one neighbour say where the configuration changed (said and shown), and undo takes it back", async () => {
    const say = what => pg.evaluate(`I18N.t('draw2.say.stereoChanged', { what: ${JSON.stringify(String(what))} })`);
    const shown = () => pg.evaluate("document.querySelector('#d2-status .d2-notice')?.textContent.trim() || ''");
    const g = await chiral(pg, cx, cy, (x, y) => pg.mouse.click(x, y)), was = await g.smiles();
    await pg.focus("#d2-canvas"); await tool(pg, "select");
    await pg.keyboard.press("Control+a"); await pg.keyboard.press("ArrowRight");
    eq(await shown(), ""); assert(!(await pg.innerText("#d2-live")).includes("onfiguration"), "a nudge of the whole piece says nothing");
    await tool(pg, "rotate-l"); eq(await shown(), "");
    eq(await g.smiles(), was);
    const mid = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await tool(pg, "flip-h");
    eq(await shown(), await say(g.centre)); eq(await pg.innerText("#d2-live"), await say(g.centre));
    assert((await g.smiles()) !== was, "the mirror image is the other enantiomer");
    await shot(pg, "plan-21-stereo-guard");
    await pg.keyboard.press("Control+z"); eq(await shown(), "");
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), mid); eq(await g.smiles(), was);
    // the mouse: the C neighbour is dragged to the other side of the centre
    await pg.mouse.click(cx + 250, cy + 250);
    const from = await g.px(g.c), at = await g.px(g.centre);
    await pg.mouse.move(...from); await pg.mouse.down();
    for (let i = 1; i <= 8; i++) await pg.mouse.move(from[0] + (2 * (at[0] - from[0])) * i / 8, from[1] + (2 * (at[1] - from[1])) * i / 8);
    eq(await shown(), "", "nothing is said while the drag is under way");
    await pg.mouse.up();
    assert((await g.smiles()) !== was, "the drag changed the configuration");
    eq(await shown(), await say(g.centre));
    // the keys: Alt+Shift+Arrow moves the selected atom one bond length; the C neighbour goes to the mirror point through the centre
    await pg.keyboard.press("Control+z"); eq(await g.smiles(), was);
    await pg.mouse.click(cx + 250, cy + 250);
    const f2 = await g.px(g.c), a2 = await g.px(g.centre);
    await pg.mouse.click(...f2); await want(pg, { selected: 1 });
    const nx = Math.round(2 * (a2[0] - f2[0]) / 40), ny = Math.round(2 * (a2[1] - f2[1]) / 40);
    let said = false;
    for (const [key, n] of [[nx > 0 ? "Alt+Shift+ArrowRight" : "Alt+Shift+ArrowLeft", Math.abs(nx)], [ny > 0 ? "Alt+Shift+ArrowDown" : "Alt+Shift+ArrowUp", Math.abs(ny)]])
      for (let i = 0; i < n; i++) { await pg.keyboard.press(key); said = said || (await shown()) === await say(g.centre); }
    assert(said, "a key nudge of one neighbour across the centre says where the configuration changed");
    assert((await g.smiles()) !== was, "the key nudges changed the configuration");
  });

  await step("scheme orient by keyboard: the button reached with the keys turns the structure after the arrow onto the one before it, one undo step; a second press says it is already oriented", async () => {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.evaluate(`(() => { const d = new DataTransfer(); d.setData('text/plain', ${JSON.stringify(orientScheme(70))}); document.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); })()`);
    await want(pg, { atoms: 14, objects: 1 });
    const before = await doc(), ids = before.atoms.map(a => a.id).sort((a, b) => a - b);
    // the pasted atoms have new ids; the first seven are the source, the next seven the product
    assert(Math.abs(bondAngle(before, ids[7], ids[13]) - bondAngle(before, ids[0], ids[6])) > 30, "the product is drawn turned");
    const sel = '[data-testid="d2-scheme-orient"]'; await reveal(pg, sel); await pg.focus(sel); await pg.keyboard.press("Enter");
    const after = await doc();
    const turn = Math.abs((bondAngle(after, ids[7], ids[13]) - bondAngle(after, ids[0], ids[6]) + 540) % 360 - 180);
    assert(turn < 0.1, `the methyl bond of the product lies as the source's (off by ${turn} degrees)`);
    eq(await pg.innerText("#d2-live"), await pg.evaluate(`I18N.t("draw2.say.oriented", { what: "1" })`));
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+z"); eq(await doc(), before);                       // one undo step
    await pg.keyboard.press("Control+y"); await reveal(pg, sel); await pg.focus(sel); await pg.keyboard.press("Enter");
    await until(pg, "document.querySelector('#d2-live').textContent === I18N.t('draw2.say.orientDone')").catch(async e => { throw new Error(e.message + " | live: " + await pg.innerText("#d2-live") + " | " + await pg.evaluate("document.documentElement.dataset.d2")); });
    await tool(pg, "fit"); await shot(pg, "plan-14-scheme-orient");
  });

  await step("labels: an abbreviation and an R group are chosen, typed, refused in words, drawn and expanded in the molfile", async () => {
    const labs = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).atoms.map(a => a.lab || "");
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    assert(await pg.locator("#d2-labels option").count() >= 30, "the list of labels");
    await fillIn(pg, "#d2-label", "Ph"); await pg.press("#d2-label", "Enter"); await want(pg, { tool: "label:Ph" });
    assert(await pg.evaluate("document.activeElement === document.querySelector('#d2-canvas')"), "the keyboard is back on the canvas");
    await pg.mouse.click(cx, cy); await want(pg, { atoms: 1, bonds: 0 });
    await tool(pg, "bond:1"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1, warnings: 0 });
    await pg.keyboard.press("l");                             // L moves the keyboard to the label field
    assert(await pg.evaluate("document.activeElement === document.querySelector('#d2-label')"), "L focuses the label field");
    await pg.keyboard.type("R1"); await pg.keyboard.press("Enter"); await want(pg, { tool: "label:R1" });
    await pg.mouse.click(cx + 35, cy - 20); await want(pg, { atoms: 2, bonds: 1 });
    eq(await labs(), ["Ph", "R1"]);
    const mol = await pg.evaluate("window.MZDRAW.save('molfile')");
    assert(mol.includes("  7  7  0") && mol.includes(" R# ") && mol.includes("M  RGP  1   2   1"), "phenyl expanded to six atoms and six ring bonds, R1 as an R# atom");
    const svg = await pg.evaluate("window.MZDRAW.save('svg')");
    assert(svg.includes(">Ph<") && svg.includes(">R<") && svg.includes(">1<"), "the labels are drawn as text");
    await fillIn(pg, "#d2-label", "Nope"); await pg.press("#d2-label", "Enter");
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('error.draw2.label')"));
    eq((await state(pg)).tool, "label:R1");                 // a refused label changes nothing
    // the refused entry stays to be corrected, marked and selected; typing takes the mark away; a good entry is taken
    eq(await pg.getAttribute("#d2-label", "aria-invalid"), "true");
    eq(await pg.evaluate("(() => { const i = document.querySelector('#d2-label'); return i.value.slice(i.selectionStart, i.selectionEnd); })()"), "Nope");
    await shot(pg, "label-refused");
    await pg.keyboard.type("R2"); eq(await pg.getAttribute("#d2-label", "aria-invalid"), null);
    await pg.keyboard.press("Enter"); await want(pg, { tool: "label:R2" });
    await fillIn(pg, "#d2-label", "R1"); await pg.press("#d2-label", "Enter"); await want(pg, { tool: "label:R1" });
    await fillIn(pg, "#d2-label", "Nope"); await pg.press("#d2-label", "Enter");
    await tool(pg, "atom:N");                              // another tool: the field does not keep what was refused
    eq(await pg.inputValue("#d2-label"), ""); eq(await pg.getAttribute("#d2-label", "aria-invalid"), null);
    await pg.mouse.click(cx + 35, cy - 20);                // an element takes the label away
    eq(await labs(), ["Ph", ""]);
    await tool(pg, "undo"); eq(await labs(), ["Ph", "R1"]);
    await shot(pg, "labels");
  });

  await step("labels: a group on the left of its bond is written reversed (CO2H as HO2C), by keyboard and by pointer; the bond on its other side keeps it as written", async () => {
    const labs = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).atoms.map(a => a.lab || "");
    const drawn = () => pg.evaluate("Array.from(window.MZDRAW.strings())");       // the display list the canvas paints
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:1"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    await pg.keyboard.press("l");                             // the label by keyboard: L, the text, Enter
    await pg.keyboard.type("CO2H"); await pg.keyboard.press("Enter"); await want(pg, { tool: "label:CO2H" });
    await pg.mouse.click(cx, cy);     // the first atom: its bond leaves to the right
    eq(await labs(), ["CO2H", ""]);
    eq((await drawn()).filter(t => ["HO", "2", "C", "CO", "H"].includes(t)), ["HO", "2", "C"]);
    const svg = await pg.evaluate("window.MZDRAW.save('svg')");
    assert(svg.indexOf(">HO<") > 0 && svg.indexOf(">HO<") < svg.indexOf(">2<") && svg.indexOf(">2<") < svg.indexOf(">C<") && !svg.includes(">CO<"), "the SVG says HO2C, as the canvas does");
    await shot(pg, "label-reversal");
    // the same group on the atom the bond leaves to the left: as written
    await tool(pg, "undo"); eq(await labs(), ["", ""]);
    await fillIn(pg, "#d2-label", "CO2H"); await pg.press("#d2-label", "Enter"); await want(pg, { tool: "label:CO2H" });
    await pg.mouse.click(cx + 35, cy - 20);                   // the second atom: its bond leaves to the left
    eq(await labs(), ["", "CO2H"]);
    eq((await drawn()).filter(t => ["HO", "2", "C", "CO", "H"].includes(t)), ["CO", "2", "H"]);
    await shot(pg, "label-written");
  });

  await step("a reaction: arrow by click and by drag, plus, text typed and set on the arrow, selected, moved, copied, erased", async () => {
    const objs = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).objects || [];
    await tool(pg, "clear"); await want(pg, { atoms: 0, objects: 0 });
    await tool(pg, "fit");                                    // an empty canvas: 40 px per bond length again
    await tool(pg, "arrow"); await want(pg, { tool: "arrow" });
    eq(await pg.getAttribute('[data-testid="d2-arrow"]', "aria-pressed"), "true");
    await pg.mouse.click(cx, cy); await want(pg, { objects: 1 });
    await pg.mouse.move(cx, cy + 80); await pg.mouse.down(); await pg.mouse.move(cx + 60, cy + 84, { steps: 4 }); await pg.mouse.move(cx + 120, cy + 86, { steps: 4 }); await pg.mouse.up();
    await want(pg, { objects: 2 });
    let o = await objs();
    eq([o[0].t, o[0].x2 - o[0].x, o[1].y2], ["arrow", 2, o[1].y]);       // a click: two bond lengths; a nearly level drag: levelled
    assert(o[1].x2 - o[1].x > 2.2, "the dragged arrow has the length of the drag");
    await tool(pg, "plus"); await pg.mouse.click(cx - 120, cy); await want(pg, { objects: 3 });
    await pg.focus("#d2-canvas"); await pg.keyboard.press("t");
    assert(await pg.evaluate("document.activeElement === document.querySelector('#d2-text-tool')"), "T focuses the text field");
    await pg.keyboard.type("H2, Pd/C"); await pg.keyboard.press("Enter"); await want(pg, { tool: "text:H2, Pd/C" });
    await pg.mouse.click(cx + 40, cy);                         // on the arrow: its text
    await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).objects[0].text === 'H2, Pd/C'");
    await pg.mouse.click(cx, cy - 120); await want(pg, { objects: 4 });       // on an empty spot: a text of its own
    eq(await pg.innerText("#d2-status"), await pg.evaluate("I18N.t('draw2.count.objects', { atoms: 0, bonds: 0, objects: 4 })"));
    const svg = await pg.evaluate("window.MZDRAW.save('svg')");
    assert(svg.split(">H2, Pd/C<").length === 3 && svg.includes(">+<") && svg.split("<polygon").length === 3, "arrows, plus and texts are in the SVG");
    await shot(pg, "reaction");
    // select the plus, move it, copy and paste it, erase the copy
    await tool(pg, "select"); await pg.mouse.click(cx - 120, cy); await want(pg, { selected: 1 });
    await pg.mouse.move(cx - 120, cy); await pg.mouse.down(); await pg.mouse.move(cx - 100, cy, { steps: 3 }); await pg.mouse.move(cx - 80, cy, { steps: 3 }); await pg.mouse.up();
    const plus = (await objs())[2];
    assert(plus.x - o[0].x > -120 / 40 + 0.5 && plus.y === o[0].y, "the plus moved to the right with the drag");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+c"); await pg.keyboard.press("Control+v"); await want(pg, { objects: 5, selected: 1 });
    await pg.keyboard.press("Delete"); await want(pg, { objects: 4 });
    await tool(pg, "erase"); await pg.mouse.click(cx + 60, cy + 80); await want(pg, { objects: 3 });
    await fillIn(pg, "#d2-text-tool", "   "); await pg.press("#d2-text-tool", "Enter");
    eq((await state(pg)).tool, "erase");                    // an empty text picks nothing
    await tool(pg, "undo"); await want(pg, { objects: 4 });
  });

  await step("text runs: a text with subscripts and a superscript is typed by keyboard and placed by mouse, a two-line text by the same field, one undo step each, the page draws them as runs", async () => {
    const objs = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).objects || [];
    await tool(pg, "clear"); await want(pg, { atoms: 0, objects: 0 }); await tool(pg, "fit");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("t");
    await pg.keyboard.type("CH_3CO_2H, ^{13}C"); await pg.keyboard.press("Enter"); await want(pg, { tool: "text:CH_3CO_2H, ^{13}C" });
    await pg.mouse.click(cx, cy); await want(pg, { objects: 1 });
    let o = (await objs())[0];
    eq(o.runs.map(r => r.t), ["CH", "3", "CO", "2", "H, ", "13", "C"]);
    eq([o.runs.filter(r => r.sub).length, o.runs.filter(r => r.sup).length, o.text], [2, 1, "CH3CO2H, 13C"]);
    const svg = await pg.evaluate("window.MZDRAW.save('svg')");
    const fontOf = t => Number(new RegExp(`font-size="([0-9.]+)"[^>]*>${t}</text>`).exec(svg)?.[1]);
    assert(fontOf("3") < fontOf("CH") && fontOf("13") < fontOf("CH"), "scripts are drawn smaller than the text");
    await shot(pg, "text-runs");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("t");
    await pg.keyboard.type("Pd(OAc)_2\\n80 °C"); await pg.keyboard.press("Enter");
    await pg.mouse.click(cx, cy + 100); await want(pg, { objects: 2 });
    o = (await objs())[1];
    eq([o.text, o.runs.some(r => r.br)], ["Pd(OAc)2\n80 °C", true]);
    await tool(pg, "undo"); await want(pg, { objects: 1 });
    await tool(pg, "undo"); await want(pg, { objects: 0 });
  });

  await step("scheme row: a messy scheme is laid out on one line by the button, with the keyboard (select all, Enter on the button) and with the mouse; one undo step, the SVG equals the golden, a second press says it is done", async () => {
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/scheme-row.json"), "utf8")).cases[0];
    // the drawing is opened with its ids (as a saved file is), so the bytes can be the golden ones
    const openMessy = async () => { await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold.request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 8, objects: 4 }); };       // (the page repaints on the next command)
    await openMessy();
    const messy = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    // keyboard: select all, the button reached by its focus, Enter
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await want(pg, { selected: 16 });
    await reveal(pg, '[data-testid="d2-scheme-row"]'); await pg.focus('[data-testid="d2-scheme-row"]'); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), gold.out.mzdraw);
    eq(await pg.evaluate("window.MZDRAW.save('svg')"), gold.out.svg);
    await shot(pg, "plan-13-scheme-row");
    await tool(pg, "undo"); eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), messy);          // one step
    // mouse: nothing selected, everything is laid out
    await tool(pg, "select"); await pg.mouse.click(cx, cy + 300); await want(pg, { selected: 0 });
    await tool(pg, "scheme-row"); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), gold.out.mzdraw);
    eq(await pg.evaluate("window.MZDRAW.save('svg')"), gold.out.svg);
    // a second press changes nothing and says so: no new undo step
    await tool(pg, "scheme-row"); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), gold.out.mzdraw);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.schemeRowDone')"));
    await tool(pg, "undo"); eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), messy);
  });

  await step("arrange: the selection is aligned, distributed, turned by a typed angle from the Edit palette, with the keyboard and with the mouse; each is one undo step and the drawing equals the golden bytes of the command", async () => {
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/arrange.json"), "utf8")).cases;
    const g = name => gold.find(c => c.name === name);
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold[0].request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 9, objects: 1 });
    const start = await pg.evaluate("window.MZDRAW.save('mzdraw')"), save = () => pg.evaluate("window.MZDRAW.save('mzdraw')");
    // keyboard: select all, the buttons reached by their focus, Enter
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await want(pg, { selected: 17 });
    const BT = c => `[data-testid="d2-${c}"]`;
    await reveal(pg, BT("align:top")); await pg.focus(BT("align:top")); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await save(), g("whole drawing: align top").out.mzdraw);
    await shot(pg, "cd-15-arrange");
    await tool(pg, "undo"); eq(await save(), start);                               // one step
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a");
    await reveal(pg, BT("distribute:h")); await pg.focus(BT("distribute:h")); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await save(), g("whole drawing: distribute across").out.mzdraw);
    await tool(pg, "undo"); eq(await save(), start);
    // the angle is typed in its field (Enter applies)
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a");
    await reveal(pg, "#d2-rotate"); await pg.fill("#d2-rotate", "90"); await pg.press("#d2-rotate", "Enter"); await frames(pg);
    eq(await save(), g("whole drawing: turn by 90").out.mzdraw);
    await tool(pg, "undo"); eq(await save(), start);
    // a nonsense angle is refused in words and nothing changes
    await reveal(pg, "#d2-rotate"); await pg.fill("#d2-rotate", "abc"); await pg.press("#d2-rotate", "Enter"); await frames(pg);
    eq(await pg.getAttribute("#d2-rotate", "aria-invalid"), "true"); eq(await save(), start);
    await pg.keyboard.press("Escape"); await pg.focus("#d2-canvas");                  // the flyout is left
    // mouse: nothing selected, so everything is arranged
    await tool(pg, "select"); await pg.mouse.click(cx, cy + 300); await want(pg, { selected: 0 });
    await tool(pg, "align:top"); await frames(pg);
    eq(await save(), g("whole drawing: align top").out.mzdraw);
    await tool(pg, "undo"); eq(await save(), start);
  });

  await step("scale (arrange): the field Scale by scales everything, or the selection, about its centre by keyboard and after a mouse click; one undo step, the bytes of the command scale; a factor that is none is refused in words", async () => {
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/arrange.json"), "utf8")).cases;
    const g = name => gold.find(c => c.name === name);
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold[0].request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 9, objects: 1 });
    const start = await pg.evaluate("window.MZDRAW.save('mzdraw')"), save = () => pg.evaluate("window.MZDRAW.save('mzdraw')");
    // keyboard: nothing selected, the factor typed in its field, Enter
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape");
    await reveal(pg, "#d2-scale"); await pg.focus("#d2-scale"); await pg.keyboard.type("1.5"); await shot(pg, "arrange-scale"); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await save(), g("whole drawing: scale by 1.5").out.mzdraw);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.scaled', { what: '1.5' })"));
    await pg.keyboard.press("Escape"); await tool(pg, "fit"); await frames(pg); await shot(pg, "arrange-scale-after");
    await tool(pg, "undo"); eq(await save(), start);                               // one step
    // one axis only: "x:2" typed in the same field, the bytes of the command scale:x:2, one step
    await pg.keyboard.press("Escape"); await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape");
    await reveal(pg, "#d2-scale"); await pg.focus("#d2-scale"); await pg.keyboard.press("Control+A"); await pg.keyboard.type("x:2"); await shot(pg, "arrange-scale-axis"); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await save(), g("whole drawing: scale along x by 2").out.mzdraw);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.scaled', { what: 'x:2' })"));
    await tool(pg, "undo"); eq(await save(), start);
    // a factor that is none is refused in words and nothing changes
    for (const bad of ["0", "abc", "1000", "z:2", "x:"]) {
      await reveal(pg, "#d2-scale"); await pg.fill("#d2-scale", bad); await pg.press("#d2-scale", "Enter"); await frames(pg);
      eq(await pg.getAttribute("#d2-scale", "aria-invalid"), "true"); eq(await save(), start);
      eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('error.draw2.arrangeScale')"));
    }
    await pg.keyboard.press("Escape"); await pg.focus("#d2-canvas");
    // mouse: a click on the canvas away from everything, then the field: the whole drawing again, the same bytes
    await tool(pg, "select"); await pg.mouse.click(cx, cy + 300); await want(pg, { selected: 0 });
    await reveal(pg, "#d2-scale"); await pg.click("#d2-scale"); await pg.fill("#d2-scale", "1.5"); await pg.press("#d2-scale", "Enter"); await frames(pg);
    eq(await save(), g("whole drawing: scale by 1.5").out.mzdraw);
    await tool(pg, "undo"); eq(await save(), start);
  });

  await step("core:align (align to a core): the first acid is selected with a marquee, the button Turn others to selection by keyboard and by mouse turns the two other acids to it; one undo step, the bytes of the command, the live line; with nothing selected it is refused in words", async () => {
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/core-align.json"), "utf8")).cases[0];
    const save = () => pg.evaluate("window.MZDRAW.save('mzdraw')"), live = () => pg.innerText("#d2-live");
    const say = (key, what) => pg.evaluate(([k, w]) => /** @type {any} */ (window).I18N.t(k, { what: w }), [key, what]);
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold.request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 14 });
    const start = await save(), BT = '[data-testid="d2-core:align"]';
    // where the first acid is on the screen: the first primitive of the display list is the line of its first bond (two carbons)
    const box = async () => {
      const bb = await pg.locator("#d2-canvas").boundingBox(), sc = await pg.evaluate("Array.from(window.MZDRAW.scene()).slice(0, 5)"), a = JSON.parse(await save()).atoms;
      eq(sc[0], 1);
      const unit = Math.hypot(sc[3] - sc[1], sc[4] - sc[2]) / Math.hypot(a[1].x - a[0].x, a[1].y - a[0].y);
      const at = q => [bb.x + sc[1] + unit * (q.x - a[0].x), bb.y + sc[2] - unit * (q.y - a[0].y)];
      const pts = a.slice(0, 4).map(at), xs = pts.map(q => q[0]), ys = pts.map(q => q[1]), m = 0.45 * unit;
      return [[Math.min(...xs) - m, Math.min(...ys) - m], [Math.max(...xs) + m, Math.max(...ys) + m]];
    };
    // mouse: a marquee round the first acid selects its four atoms and three bonds; keyboard: the button by its focus, Enter
    const [p, q] = await box();
    await pg.mouse.move(...p); await pg.mouse.down(); await pg.mouse.move((p[0] + q[0]) / 2, (p[1] + q[1]) / 2, { steps: 4 }); await pg.mouse.move(...q, { steps: 4 }); await pg.mouse.up();
    await want(pg, { selected: 7 });
    await reveal(pg, BT); await shot(pg, "core-align-before");
    await pg.focus(BT); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await save(), gold.out.mzdraw); eq(await live(), await say("draw2.say.coreAligned", "2"));
    await pg.keyboard.press("Escape"); await shot(pg, "core-align");
    // once more: they lie that way already, no step is added (one undo gives the start back)
    await reveal(pg, BT); await pg.focus(BT); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await save(), gold.out.mzdraw); eq(await live(), await say("draw2.say.arrangedSame", ""));
    await pg.keyboard.press("Escape"); await tool(pg, "undo"); eq(await save(), start);
    // mouse: a click on the button (the selection is still the first acid)
    await want(pg, { selected: 7 });
    await tool(pg, "core:align"); await frames(pg);
    eq(await save(), gold.out.mzdraw);
    const log = JSON.parse(await pg.evaluate("window.MZDRAW.save('log')"));
    eq(log[log.length - 1].op, "atoms.xy");
    await tool(pg, "undo"); eq(await save(), start);
    // nothing selected: there is no core, said in words, nothing changes
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape"); await want(pg, { selected: 0 });
    await tool(pg, "core:align"); await frames(pg);
    eq(await save(), start); eq(await live(), await pg.evaluate("I18N.t('error.draw2.coreAtoms')"));
  });

  await step("clean up (arch-std-15): Ctrl+L, the button Clean up by keyboard and by mouse lay a drawing out of shape out again; one undo step each, the bytes of the command clean, a clean drawing says so", async () => {
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/clean-up.json"), "utf8")).cases.find(c => c.name === "page: a drawing out of shape, cleaned whole");
    const save = () => pg.evaluate("window.MZDRAW.save('mzdraw')"), live = () => pg.innerText("#d2-live");
    const say = (key, what) => pg.evaluate(([k, w]) => /** @type {any} */ (window).I18N.t(k, { what: w }), [key, what]);
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold.request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 12 });
    const start = await save(), BT = '[data-testid="d2-clean"]';
    await shot(pg, "arch-std-15-clean-up-before");
    // keyboard: Ctrl+L on the canvas, nothing selected, so every structure
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+l"); await frames(pg);
    eq(await save(), gold.out.mzdraw); eq(await live(), await say("draw2.say.cleaned", "12"));
    await shot(pg, "arch-std-15-clean-up");
    // clean already: the line says so and no step is added (one undo gives the start back)
    await pg.keyboard.press("Control+l"); await frames(pg);
    eq(await save(), gold.out.mzdraw); eq(await live(), await say("draw2.say.cleanSame", ""));
    await tool(pg, "undo"); eq(await save(), start);
    // keyboard: the button reached by its focus, Enter
    await reveal(pg, BT); await pg.focus(BT); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await save(), gold.out.mzdraw);
    await pg.keyboard.press("Escape"); await tool(pg, "undo"); eq(await save(), start);
    // mouse: a click on the button
    await tool(pg, "clean"); await frames(pg);
    eq(await save(), gold.out.mzdraw);
    // the log of the page ends with the one operation of the command: the places of the atoms that moved
    const log = JSON.parse(await pg.evaluate("window.MZDRAW.save('log')"));
    eq(log[log.length - 1].op, "atoms.xy"); eq(log[log.length - 1].atoms.length, 12);
    await tool(pg, "undo"); eq(await save(), start);
  });

  // tp-06: "Arrange pathway", the button of the objects palette and the item of the canvas menu, on the messy star of tp-05 and the others of tests/data/log/pathway-page.json
  const pgold = JSON.parse(readFileSync(path.join(root, "tests/data/log/pathway-page.json"), "utf8")).cases;       // the page's golden: bytes of the command `pathway:tree`
  const cycle = JSON.parse(readFileSync(path.join(root, "tests/data/log/pathway.json"), "utf8")).refused[0].request.import;
  const PT = '[data-testid="d2-pathway-tree"]';
  const saved = (pg, what = "mzdraw") => pg.evaluate(`window.MZDRAW.save(${JSON.stringify(what)})`);
  const openDoc = async (pg, text, atoms) => { await pg.evaluate(t => /** @type {any} */ (window).MZDRAW.open(t), text); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms }); };

  await step("pathway: the button Arrange pathway lays the messy star out by mouse and by keyboard (the button, the context menu); the SVG equals the golden, one undo step, the line says what it did", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    // an empty drawing: the button says why and nothing changes
    await tool(pg, "pathway-tree"); await frames(pg);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('error.draw2.schemeEmpty')"));
    const g = pgold[0];
    await openDoc(pg, g.request.import, 12);
    const messy = await saved(pg);
    await shot(pg, "tp-06-messy-star-before");
    // mouse
    await tool(pg, "pathway-tree"); await frames(pg);
    eq(await saved(pg), g.out.mzdraw); eq(await saved(pg, "svg"), g.out.svg);
    eq(await pg.innerText("#d2-live"), "Pathway arranged: 4 structures, 3 arrows, no gap widened.");
    // the page's log (a drawing that was opened has none before) is the end of the log of the replay of the command (its first operations make the opened drawing)
    const log = JSON.parse(await saved(pg, "log")), native = JSON.parse(g.out.log);
    assert(log.length > 0 && log.every(o => o.op === "move" || o.op === "obj.set"), "the log holds the moves and the routes of the command");
    eq(log, native.slice(native.length - log.length));
    await tool(pg, "fit"); await frames(pg);
    await shot(pg, "tp-06-messy-star-after");
    await tool(pg, "undo"); eq(await saved(pg), messy);                    // one step
    // keyboard: the focus on the button, Enter
    await reveal(pg, PT); await pg.focus(PT); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await saved(pg), g.out.mzdraw); eq(await saved(pg, "svg"), g.out.svg);
    await tool(pg, "undo"); eq(await saved(pg), messy);
    // keyboard: the context menu of the canvas (the Menu key) and its item
    await pg.evaluate("window.MZDRAW.pan(0, 500)"); await tool(pg, "select"); await frames(pg);          // the keyboard menu opens at the middle of the canvas: bring an empty spot there
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape"); await pg.keyboard.press("ContextMenu");
    await until(pg, 'document.getElementById("d2-menu").hidden === false');
    const item = '[data-testid="d2-ctx-pathway.tree"]';
    assert((await pg.evaluate("document.getElementById('d2-menu').dataset.target")) === "canvas", "the menu of the keyboard is the one of the canvas: " + await pg.evaluate("document.getElementById('d2-menu').dataset.target"));
    eq(await pg.innerText(item + " .n"), await pg.evaluate("I18N.t('draw2.ctx.pathway.tree')"));
    await pg.focus(item); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await saved(pg), g.out.mzdraw);
    await tool(pg, "undo"); eq(await saved(pg), messy);
    // mouse: the right button on an empty spot of the canvas, then the item
    const box = await pg.locator("#d2-canvas").boundingBox();
    await pg.mouse.click(box.x + 60, cy - 300, { button: "right" }); await until(pg, 'document.getElementById("d2-menu").hidden === false');
    await pg.click(item); await frames(pg);
    eq(await saved(pg), g.out.mzdraw);
    await tool(pg, "undo"); eq(await saved(pg), messy);
  });

  await step("pathway: a cycle is refused with its text and nothing moves; the other pathways of the golden are laid out (binary tree down, steeper limit, convergent DAG, unbalanced tree)", async () => {
    await openDoc(pg, cycle, 12);
    const before = await saved(pg);
    await tool(pg, "pathway-tree"); await frames(pg);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('error.draw2.schemeCycle')"));
    assert(/cycle/.test(await pg.innerText("#d2-live")), "the text names the cycle");
    eq(await saved(pg), before);
    // the settings panel: the direction down, set from the select the schema gave
    await pg.click("#d2-style-more summary");
    eq(await pg.locator('[id="d2-style-pathway.dir"] option').allInnerTexts(), await pg.evaluate("['right', 'down'].map(v => I18N.t('draw2.style.choice.pathway.dir.' + v))"));
    eq(await pg.inputValue('[id="d2-style-pathway.dir"]'), "right");
    eq(await pg.inputValue('[id="d2-style-pathway.order"]'), "id");
    await pg.selectOption('[id="d2-style-pathway.dir"]', "down");
    await until(pg, "JSON.parse(window.MZDRAW.style()).style['pathway.dir'] === 'down'");
    await openDoc(pg, pgold[1].request.import, 45);
    const bin = await saved(pg);
    await shot(pg, "tp-06-binary-tree-before");
    await tool(pg, "pathway-tree"); await frames(pg);
    eq(await saved(pg), pgold[1].out.mzdraw); eq(await saved(pg, "svg"), pgold[1].out.svg);
    await tool(pg, "fit"); await frames(pg);
    await shot(pg, "tp-06-binary-tree-down");
    await tool(pg, "undo"); eq(await saved(pg), bin);
    await pg.selectOption('[id="d2-style-pathway.dir"]', "right");
    await until(pg, "!('pathway.dir' in JSON.parse(window.MZDRAW.style()).style)");                // the default is not written
    // a steeper limit: one gap is widened and the line says so
    await pg.fill('[id="d2-style-pathway.max_angle"]', "20"); await pg.keyboard.press("Enter");
    await until(pg, "JSON.parse(window.MZDRAW.style()).style['pathway.max_angle'] === 20");
    await openDoc(pg, pgold[3].request.import, 12);
    await tool(pg, "pathway-tree"); await frames(pg);
    eq(await saved(pg), pgold[3].out.mzdraw); eq(await saved(pg, "svg"), pgold[3].out.svg);
    eq(await pg.innerText("#d2-live"), "Pathway arranged: 4 structures, 3 arrows, 1 gap widened.");
    await pg.fill('[id="d2-style-pathway.max_angle"]', "40"); await pg.keyboard.press("Enter");
    await until(pg, "JSON.parse(window.MZDRAW.style()).style['pathway.max_angle'] === 40");
    // the DAG and the unbalanced tree (the kill test: before and after)
    for (const [i, name, atoms] of [[4, "dag", 15], [2, "unbalanced", 27]]) {
      await openDoc(pg, pgold[i].request.import, atoms);
      await shot(pg, `tp-06-${name}-before`);
      await tool(pg, "pathway-tree"); await frames(pg);
      eq(await saved(pg), pgold[i].out.mzdraw);
      await tool(pg, "fit"); await frames(pg);
      await shot(pg, `tp-06-${name}-after`);
    }
    await tool(pg, "clear");
    await pg.click("#d2-style-more summary");                                  // folded again, as it was found
  });

  await step("pathway: the button Label arrows writes the formula differences by mouse, keyboard and the canvas menu; the SVG equals the golden; the person's text is kept and painted as typed; the minus is painted as U+2212 and stored as ASCII; one undo step (tp-07)", async () => {
    const lg = JSON.parse(readFileSync(path.join(root, "tests/data/log/pathway-label.json"), "utf8"));
    const g = lg.cases[0], PL = '[data-testid="d2-pathway-label"]';
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "pathway-label"); await frames(pg);                          // nothing anchored
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.labelNone', {})"));
    await openDoc(pg, g.request.import, 13);
    const before = await saved(pg);
    await shot(pg, "tp-07-labels-before");
    await tool(pg, "pathway-label"); await frames(pg);                          // mouse
    eq(await saved(pg), g.out.mzdraw); eq(await saved(pg, "svg"), g.out.svg);
    // the data keeps the ASCII minus (the document and its log), the painted text has the true one (U+2212), and the person's texts are painted as typed
    const svg = await saved(pg, "svg");
    assert(svg.includes(">\u2212O<") && !svg.includes(">-O<") && svg.includes(">+CH2<") && svg.includes(">hydroxylation (CYP)<"), "the labels are painted, the minus is the true one");
    assert(JSON.parse(await saved(pg)).objects.some(o => o.text === "-O"), "the data holds the ASCII minus");
    eq(await pg.innerText("#d2-live"), "Arrows labelled: 4 arrows, 2 kept with your text, none skipped.");
    const log = JSON.parse(await saved(pg, "log")), native = JSON.parse(g.out.log);
    assert(log.length > 0 && log.every(o => o.op === "obj.set"), "the log holds obj.set operations only");
    eq(log, native.slice(native.length - log.length));
    await tool(pg, "fit"); await frames(pg);
    await shot(pg, "tp-07-labels-delta");
    await tool(pg, "undo"); eq(await saved(pg), before);                        // one step
    await reveal(pg, PL); await pg.focus(PL); await pg.keyboard.press("Enter"); await frames(pg);       // keyboard
    eq(await saved(pg), g.out.mzdraw);
    await tool(pg, "undo"); eq(await saved(pg), before);
    await pg.evaluate("window.MZDRAW.pan(0, 500)"); await tool(pg, "select"); await frames(pg);          // an empty spot at the middle of the canvas
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape"); await pg.keyboard.press("ContextMenu");   // the canvas menu
    await until(pg, 'document.getElementById("d2-menu").hidden === false');
    const item = '[data-testid="d2-ctx-pathway.label"]';
    eq(await pg.innerText(item + " .n"), await pg.evaluate("I18N.t('draw2.ctx.pathway.label')"));
    await pg.focus(item); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await saved(pg), g.out.mzdraw);
    await tool(pg, "undo"); eq(await saved(pg), before);
    // `pathway.label` offers no select: its other words always fail until the mass callback exists (the refusals are in the golden results)
    await pg.click("#d2-style-more summary");
    eq(await pg.locator('[id="d2-style-pathway.label"]').count(), 0);
    await tool(pg, "clear");
    await pg.click("#d2-style-more summary");
  });

  await step("style: a preset or your own values change the screen and the saved SVG, in points, and not the document; the settings file is saved and opened", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0, objects: 0, style: "mzlab" });
    await pg.fill("#d2-text", "C[C@H](N)C(=O)O"); await pg.click("#d2-add"); await want(pg, { atoms: 6 });
    eq(await pg.locator("#d2-style option").allInnerTexts(), await pg.evaluate("window.MZDRAW.styles().map(n => I18N.t('draw2.style.' + n))"));
    const doc = await pg.evaluate("window.MZDRAW.save('mzdraw')"), plain = await pg.evaluate("window.MZDRAW.save('svg')");
    const ink = () => pg.evaluate("(() => { const c = document.querySelector('#d2-canvas'), d = c.getContext('2d').getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < d.length; i += 4) if (d[i]) n++; return n; })()");
    // the width of the first line of the display list, in pixels, and the size of its first text
    const lineWidth = () => pg.evaluate("(() => { const d = window.MZDRAW.scene(); for (let i = 0; i < d.length;) { if (d[i] === 1) return d[i + 5]; i += d[i] === 1 || d[i] === 2 ? 7 : d[i] === 3 ? 6 : d[i] === 6 ? 8 : 5; } return 0; })()");
    const fontSize = () => pg.evaluate("(() => { const d = window.MZDRAW.scene(); for (let i = 0; i < d.length;) { if (d[i] === 2) return d[i + 3]; i += d[i] === 1 || d[i] === 2 ? 7 : d[i] === 3 ? 6 : d[i] === 6 ? 8 : 5; } return 0; })()");
    const before = { ink: await ink(), line: await lineWidth(), font: await fontSize() };
    assert(plain.includes('stroke-width="1.35"') && /width="[0-9.]+pt"/.test(plain), "the default file: lines of 1.35 pt, a size in points");
    await pg.selectOption("#d2-style", "acs-1996"); await want(pg, { style: "acs-1996", atoms: 6 });
    eq(await pg.innerText("#d2-style-note"), await pg.evaluate("I18N.t('draw2.style.acs-1996.note')"));
    const acs = await pg.evaluate("window.MZDRAW.save('svg')");
    assert(acs.includes('stroke-width="0.6"') && acs.includes('font-size="10"') && !acs.includes("#2040c0"), "ACS 1996: 0.6 pt lines, 10 pt labels, black only");
    // on the screen at the same zoom: ACS lines are thinner and its labels larger relative to the bond, and the canvas is repainted
    const now = { ink: await ink(), line: await lineWidth(), font: await fontSize() };
    assert(now.line < before.line && now.line >= 1, `thinner lines on the screen too: ${now.line} < ${before.line}`);
    assert(now.font > before.font, `larger labels relative to the bond: ${now.font} > ${before.font}`);
    assert(now.ink !== before.ink && now.ink > 200, "the canvas is repainted in the style");
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), doc);       // the style is not in the document
    assert(await pg.isDisabled('[data-testid="d2-redo"]') && JSON.parse(await pg.evaluate("window.MZDRAW.style()")).style.preset === "acs-1996", "a style is no undo step; it reads back as a settings file");
    await shot(pg, "style-acs");
    const [d] = await Promise.all([pg.waitForEvent("download"), saveAs(pg, "#d2-ex-svg")]);
    eq(readFileSync(await d.path(), "utf8"), acs);          // the saved file is in the chosen style
    await pg.focus("#d2-style"); await pg.keyboard.press("ArrowDown"); await want(pg, { style: "slides" });       // by keyboard
    await pg.selectOption("#d2-style", "mzlab"); await want(pg, { style: "mzlab" });
    eq(await pg.evaluate("window.MZDRAW.save('svg')"), plain);
    assert(await pg.evaluate("(() => { try { window.MZDRAW.set_style('nope'); return false; } catch (e) { return JSON.parse(String(e)).error_key === 'error.draw2.style'; } })()"), "a style that is none is refused with its key");
    eq((await state(pg)).style, "mzlab");
    // your own values: the fields come from the module's schema; the module judges each value
    await pg.click("#d2-style-more summary");
    const fields = await pg.evaluate("[...document.querySelectorAll('#d2-style-fields input, #d2-style-fields select')].map(i => i.id.replace('d2-style-', ''))");
    const schema = JSON.parse(await pg.evaluate("window.MZDRAW.settings_schema()"));
    eq(fields, schema.fields.map(f => f.key).concat(schema.choices.map(c => c.key), ["display.lens"], ["colour"]));          // the numbers, then the words of the pathway, then the diff lens, then the colours
    eq(await pg.inputValue("#d2-style-line_width"), "1.35");
    await pg.fill("#d2-style-line_width", "3"); await pg.press("#d2-style-line_width", "Enter");
    await until(pg, "JSON.parse(window.MZDRAW.style()).style.line_width === 3");
    assert((await pg.evaluate("window.MZDRAW.save('svg')")).includes('stroke-width="3"'), "the saved SVG has the new line width");
    eq(await pg.innerText("#d2-style-note"), await pg.evaluate("I18N.t('draw2.style.custom.note')"));
    await pg.fill("#d2-style-line_width", "999"); await pg.press("#d2-style-line_width", "Enter");
    await until(pg, "document.querySelector('#d2-style-line_width').getAttribute('aria-invalid') === 'true'");
    eq(await pg.innerText("#d2-style-note"), await pg.evaluate("I18N.t('error.draw2.styleValue')"));
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.style()")).style.line_width, 3);       // a refused value changes nothing
    await pg.selectOption("#d2-style-colour", "mono");
    await until(pg, "JSON.parse(window.MZDRAW.style()).style.colour === 'mono'");
    eq(await pg.inputValue("#d2-style-line_width"), "3");  // the fields show what the module holds: the refused entry is gone
    eq(await pg.getAttribute("#d2-style-line_width", "aria-invalid"), null);
    await shot(pg, "style-fields");
    // the settings file: saved as the module writes it, opened again after a change, a damaged one refused in words
    const [sf] = await Promise.all([pg.waitForEvent("download"), pg.click("#d2-style-save")]);
    eq(sf.suggestedFilename(), "mzdraw-settings.json");
    const settings = readFileSync(await sf.path(), "utf8");
    eq(settings, await pg.evaluate("window.MZDRAW.style()"));
    await pg.selectOption("#d2-style", "slides"); await want(pg, { style: "slides" });
    eq(await pg.inputValue("#d2-style-font_size"), "16");
    await pg.setInputFiles("#d2-style-file", { name: "mine.json", mimeType: "application/json", buffer: Buffer.from(settings) });
    await until(pg, "JSON.parse(window.MZDRAW.style()).style.line_width === 3");
    eq(await pg.evaluate("window.MZDRAW.style()"), settings);
    eq([await pg.inputValue("#d2-style"), await pg.inputValue("#d2-style-colour"), await pg.inputValue("#d2-style-font_size")], ["mzlab", "mono", "12"]);
    await pg.setInputFiles("#d2-style-file", { name: "bad.json", mimeType: "application/json", buffer: Buffer.from('{"format":"mzdraw-settings/1","style":{"font_size":1}}') });
    await until(pg, "document.querySelector('#d2-style-note').textContent === I18N.t('error.draw2.style')");
    eq(await pg.evaluate("window.MZDRAW.style()"), settings);
    // back to the default look for the steps that follow
    await pg.selectOption("#d2-style", "slides"); await pg.selectOption("#d2-style", "mzlab"); await want(pg, { style: "mzlab" });
    eq(await pg.evaluate("window.MZDRAW.save('svg')"), plain);
    await pg.click("#d2-style-more summary");
  });

  await step("display modes by keyboard: carbon labels, hydrogens and the hash style are set from the fields with the arrow keys; the canvas, the SVG and the file follow", async () => {
    const pick = async (id, word) => {
      const sel = `[id="d2-style-${id}"]`, words = await pg.$$eval(`${sel} option`, o => o.map(x => x.value));
      await pg.focus(sel);
      for (let at = words.indexOf(await pg.inputValue(sel)), to = words.indexOf(word); at !== to; at += Math.sign(to - at)) await pg.keyboard.press(to > at ? "ArrowDown" : "ArrowUp");
    };
    pick.how = "keyboard";
    await displayModes(pg, pick, () => pg.mouse.click(cx, cy));
    await eitherCrossed(pg, pick);
  });

  await step("keyboard alone: a molecule is drawn, walked and edited without the pointer; the outline and the focus are said in words", async () => {
    const live = () => pg.innerText("#d2-live"), key = k => pg.keyboard.press(k);
    await tool(pg, "clear"); await want(pg, { atoms: 0, focus: 0 });
    eq(await pg.innerText("#d2-outline"), await pg.evaluate("I18N.t('draw2.outline.empty')"));
    eq(await pg.getAttribute("#d2-canvas", "aria-describedby"), "d2-outline d2-focus");
    await pg.mouse.move(5, 5);                                // the pointer is away: nothing below is under it
    await pg.focus("#d2-canvas");
    await key("Enter"); await want(pg, { atoms: 1, bonds: 0, focus: 1 });
    eq(await live(), await pg.evaluate("I18N.t('draw2.focus.atom', { name: 'C', index: 1, of: 1, bonds: 0, hydrogens: 4 })"));
    await key("Enter"); await key("Enter"); await want(pg, { atoms: 3, bonds: 2, focus: 3 });
    await key("o"); await key("2");                           // the end atom becomes O, the bond walked becomes double
    // back to the middle carbon with the arrow that points from the oxygen to it (document axes: y up)
    const [, mid, end] = JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).atoms;
    const dx = mid.x - end.x, dy = mid.y - end.y;
    await key(Math.abs(dx) >= Math.abs(dy) ? (dx > 0 ? "ArrowRight" : "ArrowLeft") : (dy > 0 ? "ArrowUp" : "ArrowDown"));
    await want(pg, { focus: 2 });
    eq(await live(), await pg.evaluate("I18N.t('draw2.focus.atom', { name: 'C', index: 2, of: 3, bonds: 2, hydrogens: 1 })"));
    await key("Shift+Enter"); await key("1"); await key("n"); await want(pg, { atoms: 4, bonds: 3, focus: 4, warnings: 0 });
    eq(await pg.innerText("#d2-outline"), await pg.evaluate("I18N.t('draw2.outline.piece', { n: 1, formula: 'C2H5NO', atoms: 4, bonds: 3 })"));
    eq(await pg.innerText("#d2-focus"), await pg.evaluate("I18N.t('draw2.focus.atom', { name: 'N', index: 4, of: 4, bonds: 1, hydrogens: 2 })"));
    await key("+");
    eq(await live(), await pg.evaluate("I18N.t('draw2.focus.atom.plus', { name: 'N', index: 4, of: 4, bonds: 1, hydrogens: 3, n: 1 })"));
    await shot(pg, "keyboard");
    await key("-");
    // Space selects the focused atom, so copy and paste work by keyboard; the copy is a second structure in the outline
    await key("Home"); await key(" "); await want(pg, { selected: 1, focus: 1 });
    await key("Control+c"); await key("Control+v"); await want(pg, { atoms: 5 });
    eq(await pg.locator("#d2-outline li").count(), 2);
    await key("Control+z"); await want(pg, { atoms: 4 });
    // Delete removes the focused atom when nothing is selected; Escape leaves the focus; Tab leaves the canvas
    await key("Escape"); await want(pg, { focus: 0, selected: 0 });
    eq(await live(), await pg.evaluate("I18N.t('draw2.focus.none')"));
    await key("End"); await key("Home"); await key("Delete"); await want(pg, { atoms: 3 });
    await pg.focus("#d2-canvas"); await key("Tab");
    assert(await pg.evaluate("document.activeElement !== document.querySelector('#d2-canvas')"), "Tab moves on: the canvas is no keyboard trap");
    await key("Shift+Tab");
    assert(await pg.evaluate("document.activeElement === document.querySelector('#d2-canvas')"), "and Shift+Tab comes back");
    // the help is on the page, closed until asked for
    assert(!(await pg.evaluate("document.querySelector('#d2-keys').open")) && await pg.locator("#d2-keys li").count() === 7, "the keyboard help");
  });

  await step("PDF out by keyboard: a vector file with the text as text and the document inside, opened again with Open a file", async () => {
    await pdfRoundTrip(pg, async () => { await reveal(pg, "#d2-ex-pdf"); await pg.focus("#d2-ex-pdf"); await pg.keyboard.press("Enter"); });
    await reveal(pg, "#d2-ex-pdf"); await shot(pg, "pdf-download");       // the Save as list, with PDF
  });
  await ctx.close();

  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  await step("no dragging needed (WCAG 2.5.7): a selection is moved and turned by keys, and brought to a click by Move here with the mouse and with a finger", async () => {
    const atoms = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).atoms;
    const centre = async () => { const a = await atoms(), xs = a.map(p => p.x), ys = a.map(p => p.y); return [(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2]; };
    const live = () => pg.innerText("#d2-live"), say = (key, what) => pg.evaluate(`I18N.t(${JSON.stringify(key)}, { what: ${JSON.stringify(what)} })`);
    const near = (a, b, tol, what) => assert(a.every((v, i) => Math.abs(v - b[i]) < tol), `${what}: ${JSON.stringify(a)} vs ${JSON.stringify(b)}`);
    await tool(pg, "clear"); await tool(pg, "ring:6a"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 6, bonds: 6 });
    await tool(pg, "select"); await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await want(pg, { selected: 18 - 6 });
    const c0 = await centre(), key = k => pg.keyboard.press(k);
    // Alt+Arrow: 0.1 bond length per press, three presses in a row are one undo step
    for (let n = 0; n < 3; n++) await key("Alt+ArrowRight");
    near(await centre(), [c0[0] + 0.3, c0[1]], 2e-4, "three small steps right");
    eq(await live(), await say("draw2.announce.moved", "right 0.3"));
    await key("Alt+Shift+ArrowUp"); near(await centre(), [c0[0] + 0.3, c0[1] + 1], 2e-4, "one bond length up, joined to the steps before");
    await key("Control+z"); near(await centre(), c0, 1e-9, "presses in a row, whatever their size, are one undo step");
    // Alt+[ and Alt+]: 15 degrees about the centre, 24 presses come back; the announcement says the amount
    const d0 = JSON.stringify(await atoms());
    await key("Alt+["); eq(await live(), await say("draw2.announce.rotated", "15 counter-clockwise"));
    await key("Alt+]"); await key("Alt+]"); eq(await live(), await say("draw2.announce.rotated", "15 clockwise"));
    await key("Alt+["); near((await atoms()).flatMap(p => [p.x, p.y]), JSON.parse(d0).flatMap(p => [p.x, p.y]), 5e-4, "left, right, right, left is the start");
    for (let n = 0; n < 24; n++) await key("Alt+[");
    near((await atoms()).flatMap(p => [p.x, p.y]), JSON.parse(d0).flatMap(p => [p.x, p.y]), 3e-3, "24 turns of 15 degrees are a full turn");
    // without a selection the keys do nothing and the browser does not go back
    await key("Escape"); await key("Alt+ArrowLeft"); eq((await state(pg)).selected, 0);
    // Move here: a real toggle button (and the key M); a click on an empty spot brings the selection there, one undo step
    const toggle = '[data-testid="d2-move-here"]';
    assert((await pg.evaluate(`document.querySelector('${toggle}').tagName`)) === "BUTTON", "a real button");
    eq(await pg.getAttribute(toggle, "aria-pressed"), "false");
    await pg.keyboard.press("Control+a"); await want(pg, { selected: 12 });
    await pg.click(toggle); eq(await pg.getAttribute(toggle, "aria-pressed"), "true");
    const before = JSON.stringify(await atoms()), c1 = await centre();
    await pg.mouse.click(cx + 200, cy + 100); await want(pg, { selected: 12 });
    const c2 = await centre(), k = (c2[0] - c1[0]) / 200;                       // document units per pixel
    assert(k > 0 && Math.abs((c1[1] - c2[1]) / 100 - k) < 1e-3 * k + 1e-4, "right and down on the screen is right and down in the document");
    const ring = (await atoms()).length; eq(ring, 6);
    await shot(pg, "move-here");
    await pg.keyboard.press("Control+z"); eq(JSON.stringify(await atoms()), before);
    await pg.keyboard.press("Control+Shift+z");
    // a finger does the same
    await pg.touchscreen.tap(cx - 300, cy - 150); await want(pg, { selected: 12 });
    const c3 = await centre();
    near([(c3[0] - c2[0]) / -500, (c3[1] - c2[1]) / 250], [k, k], 1e-3 * k + 1e-4, "a finger brings the selection to the tap");
    eq(await live(), await say("draw2.say.moved", "6"));
    // M turns the mode off: a click on an empty spot clears the selection again
    await key("m"); eq(await pg.getAttribute(toggle, "aria-pressed"), "false");
    await pg.mouse.click(cx + 300, cy + 200); await want(pg, { selected: 0 });
  });
  await step("the turn keys as a Mac types them: Option+[ and Option+] type curly quotes; the page sends the typed key and the physical key, and the selection turns by 15 degrees each way as with the US keys", async () => {
    const atoms = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).atoms.flatMap(p => [p.x, p.y]);
    const live = () => pg.innerText("#d2-live"), say = what => pg.evaluate(`I18N.t("draw2.announce.rotated", { what: ${JSON.stringify(what)} })`);
    const near = (a, b, tol, what) => assert(a.length === b.length && a.every((v, i) => Math.abs(v - b[i]) < tol), `${what}: ${JSON.stringify(a)} vs ${JSON.stringify(b)}`);
    // a key press as macOS reports it: the typed character, the physical code, Option held; true when the page did not cancel it
    const press = (key, code, mods = {}) => pg.evaluate(([key, code, mods]) => document.getElementById("d2-canvas").dispatchEvent(new KeyboardEvent("keydown", { key, code, altKey: true, bubbles: true, cancelable: true, ...mods })), [key, code, mods]);
    await tool(pg, "clear"); await tool(pg, "ring:6a"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 6, bonds: 6 });
    await tool(pg, "select"); await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await want(pg, { selected: 12 });
    const start = await atoms();
    // the US keys, by the keyboard itself: where one turn each way ends
    await pg.keyboard.press("Alt+["); const left = await atoms(); await pg.keyboard.press("Alt+]"); await pg.keyboard.press("Alt+]"); const right = await atoms();
    await pg.keyboard.press("Alt+["); near(await atoms(), start, 5e-4, "back at the start");
    // Option+[ types a left curly quote, Option+] a right one: the same turns, said the same way, and the key is taken (not left to the browser)
    eq(await press("\u201c", "BracketLeft"), false); near(await atoms(), left, 5e-4, "Option+[ turns counter-clockwise");
    eq(await live(), await say("15 counter-clockwise"));
    eq(await press("\u2018", "BracketRight"), false); eq(await press("\u2018", "BracketRight"), false); near(await atoms(), right, 5e-4, "Option+] turns clockwise");
    eq(await live(), await say("15 clockwise"));
    eq(await press("\u201d", "BracketLeft", { shiftKey: true }), false); near(await atoms(), start, 5e-4, "with Shift (a closing quote) the key is still the turn key");
    // the same characters without Option are not the turn keys: nothing moves
    eq(await press("\u201c", "BracketLeft", { altKey: false }), true); near(await atoms(), start, 1e-9, "no Option, no turn");
    await pg.keyboard.press("Escape");
  });
  await step("display modes by touch: a finger opens the fields and chooses the words; the canvas, the SVG and the file follow", async () => {
    const pick = async (id, word) => { await pg.locator(`[id="d2-style-${id}"]`).selectOption(word); };
    pick.how = "touch";
    await pg.locator("#d2-style-more summary").tap(); await pg.locator("#d2-style-more summary").tap();       // a tap on the summary: open, shut
    await displayModes(pg, pick, () => pg.touchscreen.tap(cx, cy));
    await eitherCrossed(pg, pick);
  });
  await step("display modes by pen: the hashed bond is drawn with the pen and shown as parallel lines of one length", async () => {
    const cdp = await pg.context().newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const pick = async (id, word) => { await pg.locator(`[id="d2-style-${id}"]`).selectOption(word); };
    pick.how = "pen";
    await displayModes(pg, pick, async () => { await pen("mouseMoved", cx, cy); await pen("mousePressed", cx, cy); await pen("mouseReleased", cx, cy); });
    await eitherCrossed(pg, pick);
  });
  await step("crossing gap by mouse and keyboard: two bonds drawn across each other, the gap typed into its field with the keys, the rear bond is cut in the canvas and the SVG, a gap under twice the line width is refused", async () => {
    const how = { down: async (x, y) => { await pg.mouse.move(x, y); await pg.mouse.down(); }, move: (x, y) => pg.mouse.move(x, y, { steps: 3 }), up: () => pg.mouse.up() };
    const put = async v => { await pg.locator("#d2-style-crossing_gap").focus(); await pg.keyboard.press("Control+a"); await pg.keyboard.type(v); await pg.keyboard.press("Enter"); };
    await crossingGap(pg, cx, cy, how, put, "mouse");
  });
  await step("crossing gap by touch: a finger draws the two bonds and sets the gap field", async () => {
    const cdp = await pg.context().newCDPSession(pg);
    const touch = (type, x, y) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ id: 1, x, y }] });
    let last = [0, 0];
    const how = { down: (x, y) => { last = [x, y]; return touch("touchStart", x, y); }, move: (x, y) => { last = [x, y]; return touch("touchMove", x, y); }, up: () => touch("touchEnd", ...last) };
    const put = async v => { await pg.locator("#d2-style-crossing_gap").fill(v); await pg.locator("#d2-style-crossing_gap").press("Enter"); };
    await hold(pg, 800);
    await crossingGap(pg, cx, cy, how, put, "touch");
  });
  await step("crossing gap by pen: the pen draws the two bonds and sets the gap field", async () => {
    const cdp = await pg.context().newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    let at = [0, 0];
    const how = { down: async (x, y) => { at = [x, y]; await pen("mouseMoved", x, y); await pen("mousePressed", x, y); }, move: async (x, y) => { at = [x, y]; await pen("mouseMoved", x, y); }, up: () => pen("mouseReleased", ...at) };
    const put = async v => { await pg.locator("#d2-style-crossing_gap").fill(v); await pg.locator("#d2-style-crossing_gap").press("Enter"); };
    await crossingGap(pg, cx, cy, how, put, "pen");
  });
  await step("the unsaved-changes guard: New asks \"Save first?\" when the drawing holds unsaved work, by mouse, keyboard, finger and pen; an empty or saved drawing does not ask", async () => {
    const NEW = '[data-testid="d2-clear"]', dlg = () => pg.isVisible("#d2-unsaved"), focused = () => pg.evaluate("document.activeElement.id");
    // the guard's state is the module's own (`state().dirty`, `state().unsaved`); the mirror of the page is left as it is
    const want = (pg, kv) => until(pg, `(() => { const s = JSON.parse(window.MZDRAW.state()), w = ${JSON.stringify(kv)}; return Object.keys(w).every(k => s[k] === w[k]); })()`);
    const drawn = async () => { await pg.fill("#d2-text", "CCO"); await pg.click("#d2-add"); await want(pg, { atoms: 3, dirty: true, unsaved: true }); };
    const cdp = await pg.context().newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    // the ways to press a button: mouse, keyboard (focus and Enter), a finger, the pen
    const press = {
      mouse: async sel => { await reveal(pg, sel); await pg.click(sel); },
      keyboard: async sel => { await reveal(pg, sel); await pg.focus(sel); await pg.keyboard.press("Enter"); },
      finger: async sel => { await reveal(pg, sel); const b = await pg.locator(sel).boundingBox(); await pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2); },
      pen: async sel => { await reveal(pg, sel); const b = await pg.locator(sel).boundingBox(), x = b.x + b.width / 2, y = b.y + b.height / 2; await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); },
    };
    await tool(pg, "clear"); await want(pg, { atoms: 0, dirty: false, unsaved: false });
    await press.mouse(NEW); eq(await dlg(), false);                                    // nothing is drawn: no question
    await drawn();
    // the question: an alert dialog, labelled, with the focus on Save, the drawing untouched while it waits
    await press.mouse(NEW);
    eq(await dlg(), true); eq(await pg.getAttribute("#d2-unsaved-box", "role"), "alertdialog"); eq(await pg.getAttribute("#d2-unsaved-box", "aria-modal"), "true");
    eq(await pg.innerText("#d2-unsaved-title"), await pg.evaluate("I18N.t('draw2.unsaved.title')"));
    eq(await focused(), "d2-unsaved-save"); await want(pg, { atoms: 3, dirty: true });
    for (const id of ["save", "discard", "close"]) { const b = await pg.locator(`#d2-unsaved-${id}`).boundingBox(); assert(b.height >= 44 && b.width >= 44, `${id} is a 44 px target: ${b.width} x ${b.height}`); }
    eq(await pg.getAttribute("#d2-unsaved-close", "aria-label"), "Close"); eq(await pg.isVisible("#d2-unsaved-cancel"), false);
    await shot(pg, "unsaved-guard-light");
    await pg.emulateMedia({ colorScheme: "dark" }); await shot(pg, "unsaved-guard-dark"); await pg.emulateMedia({ colorScheme: "light" });
    // the focus cannot leave the dialog: Tab and Shift+Tab go round its three controls, a click elsewhere gives it back
    const order = []; for (let i = 0; i < 4; i++) { await pg.keyboard.press("Tab"); order.push(await focused()); }
    eq(order, ["d2-unsaved-discard", "d2-unsaved-close", "d2-unsaved-save", "d2-unsaved-discard"]);
    await pg.keyboard.press("Shift+Tab"); eq(await focused(), "d2-unsaved-save"); await pg.keyboard.press("Shift+Tab"); eq(await focused(), "d2-unsaved-close");
    await pg.evaluate("document.getElementById('d2-canvas').focus()"); eq(await focused(), "d2-unsaved-close");     // the canvas is inert: the focus stays in the dialog
    // one question at a time, and the rest of the page is inert while it is open: a second New asked for now is refused (one file, not two)
    let files = 0; const count = () => files++; pg.on("download", count);
    eq(await pg.evaluate("[...document.body.children].filter(el => el.id !== 'd2-unsaved' && el.tagName !== 'SCRIPT').every(el => el.inert)"), true);
    await pg.evaluate(s => document.querySelector(s).click(), NEW); eq(await dlg(), true);
    await pg.click("#d2-unsaved-save"); await want(pg, { atoms: 0 });
    // the file is what is waited for (not a fixed time); a second one, if the guard let it through, would come after it
    for (const t0 = Date.now(); files < 1; await new Promise(r => setTimeout(r, 25))) if (Date.now() - t0 > 10000) throw new Error("timeout: the file of Save");
    await hold(pg, 500);        // the same 500 ms as before, on the page's clock: a second file would have come inside it
    eq(files, 1); pg.off("download", count); eq(await dlg(), false);
    eq(await pg.evaluate("[...document.body.children].some(el => el.inert)"), false);                // the page is live again
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 3, dirty: true });
    await press.mouse(NEW); eq(await dlg(), true);
    // the close X (click), a click outside and Escape do nothing, and the focus leaves the dialog
    await pg.click("#d2-unsaved-close"); eq(await dlg(), false); await want(pg, { atoms: 3, dirty: true });
    eq(await pg.evaluate("!!document.activeElement.closest('#d2-unsaved')"), false);
    // a click on the backdrop outside the box does the same
    await press.mouse(NEW); await pg.mouse.click(3, 3); eq(await dlg(), false); await want(pg, { atoms: 3, dirty: true });
    await press.mouse(NEW); await pg.keyboard.press("Escape"); eq(await dlg(), false); await want(pg, { atoms: 3, dirty: true });
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.unsaved.cancelled')"));
    // Don't save (mouse): the new drawing is empty and clean; Undo brings the old one back, which is then unsaved again
    await press.mouse(NEW); await pg.click("#d2-unsaved-discard"); eq(await dlg(), false); await want(pg, { atoms: 0, dirty: false, unsaved: false });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 3, dirty: true, unsaved: true });
    // Save (mouse): the file is downloaded, then the new drawing is empty and clean
    await press.mouse(NEW);
    const [d1] = await Promise.all([pg.waitForEvent("download"), pg.click("#d2-unsaved-save")]);
    eq(JSON.parse(readFileSync(await d1.path(), "utf8")).atoms.length, 3);          // Save writes the native document, whatever the default export is
    await want(pg, { atoms: 0, dirty: false }); eq(await dlg(), false);
    // a saved drawing is clean: a download is the saved point, an edit after it is not, and undo back to it is clean again
    // only the native document is a saved point: a lossy export (SVG, molfile, SMILES, PNG, PDF) leaves the drawing unsaved
    await drawn();
    for (const id of ["svg", "molfile", "smiles"]) { await saveAs(pg, `#d2-ex-${id}`); await want(pg, { atoms: 3, dirty: true, unsaved: true }); }
    for (const id of ["png", "pdf"]) { await Promise.all([pg.waitForEvent("download"), saveAs(pg, `#d2-ex-${id}`)]); await want(pg, { atoms: 3, dirty: true }); }
    await press.mouse(NEW); eq(await dlg(), true); await pg.click("#d2-unsaved-close");                // still asks after the exports
    await saveAs(pg, "#d2-ex-doc"); await want(pg, { atoms: 3, dirty: false, unsaved: false });
    await press.mouse(NEW); eq(await dlg(), false); await want(pg, { atoms: 0, dirty: false });       // saved: no question
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 3, dirty: true });                 // the saved drawing is back: it differs from the new one
    // keyboard: Enter on New, Save has the focus, Enter on it saves and goes on
    await tool(pg, "clear"); await drawn();
    await press.keyboard(NEW); eq(await dlg(), true); eq(await focused(), "d2-unsaved-save");
    const [d2] = await Promise.all([pg.waitForEvent("download"), pg.keyboard.press("Enter")]);
    assert(d2.suggestedFilename().length > 0, "a file was downloaded"); await want(pg, { atoms: 0, dirty: false });
    // keyboard: Tab to the close X and Enter, then Tab to Clear without saving and Enter
    await drawn(); await press.keyboard(NEW); await pg.keyboard.press("Tab"); await pg.keyboard.press("Tab"); eq(await focused(), "d2-unsaved-close"); await pg.keyboard.press("Enter");
    eq(await dlg(), false); await want(pg, { atoms: 3 });
    await press.keyboard(NEW); await pg.keyboard.press("Tab"); eq(await focused(), "d2-unsaved-discard"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 0, dirty: false });
    // a finger and the pen: the same three answers
    for (const how of ["finger", "pen"]) {
      await drawn();
      await press[how](NEW); eq(await dlg(), true);
      await press[how]("#d2-unsaved-close"); eq(await dlg(), false); await want(pg, { atoms: 3, dirty: true });
      await press[how](NEW); await press[how]("#d2-unsaved-discard"); eq(await dlg(), false); await want(pg, { atoms: 0, dirty: false });
      await drawn(); await press[how](NEW);
      const [d3] = await Promise.all([pg.waitForEvent("download"), press[how]("#d2-unsaved-save")]);
      assert(d3.suggestedFilename().length > 0, how + ": a file was downloaded"); await want(pg, { atoms: 0, dirty: false });
    }
  });

  await ctx.close();
  // the desktop palettes in a context with a mouse and keyboard only (a touch screen gets the 44 px handles, tested on the tablet)
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }));
  await step("palettes: docked on the four edges, floating and snapped by mouse, moved by keyboard, collapsed, hidden and reset from the Palettes menu, kept in the settings; tooltips name built keys only", async () => {
    await pg.setViewportSize({ width: 1280, height: 720 }); await frames(pg);
    await tool(pg, "ring:6a"); await pg.mouse.click(cx - 150, cy - 60); await want(pg, { atoms: 6, bonds: 6 }); await tool(pg, "select");
    await pg.mouse.move(cx, cy); await frames(pg);
    const home = await rects(pg);
    eq(Object.keys(home).length, 11);       // the general tools palette holds what were six; the tools of the five others are its groups
    eq([home.tools.dock, home.tools.orient, home.file.dock, home.file.orient, home.structure.dock], ["left", "v", "top", "h", "right"]);
    await tidy(pg, 1280, 720);
    // the tools drawn most are in view in the one tools palette, each group is one button, and no palette overlaps another or the canvas at 720 px
    const KEPT = ["select", "erase", "bond:2", "ring:6", "ring:5", "atom:C", "atom:N", "atom:O", "plus", "head-bonds", "head-rings", "head-atoms", "head-charges", "head-objects", "head-text"];
    eq(await pg.evaluate(k => k.filter(c => { const b = document.querySelector(`[data-testid="d2-${c}"]`); return !b || !b.offsetParent; }), KEPT), []);
    // by keyboard: a kept button is a stop of its palette, Enter runs it
    await pg.focus('[data-testid="d2-ring:5"]'); await pg.keyboard.press("Enter"); await want(pg, { tool: "ring:5" });
    await pg.focus('[data-testid="d2-bond:2"]'); await pg.keyboard.press("Enter"); await want(pg, { tool: "bond:2" });
    await tool(pg, "select");
    // every button of the palettes says what it does; a key in brackets is a key the module binds
    const titles = await pg.evaluate(`[...document.querySelectorAll("#d2-palettes .items button, #d2-palettes .grip, #d2-flys button[data-cmd], #d2-flys button[data-opens], #d2-show-all, .menu ~ .row button")].map(b => [b.dataset.testid || b.id, b.title, b.getAttribute("aria-label") || b.textContent])`);
    eq(titles.filter(([, title, name]) => !title || !name).map(([id]) => id), []);
    eq(titles.flatMap(([id, title]) => [...title.matchAll(/\(([^)]*)\)/g)].flatMap(m => m[1].split(/,\s*|\s+/)).filter(k => !BUILT.has(k)).map(k => [id, k])), []);
    await shot(pg, "palettes-desktop");
    // every handle says what it is and what its keys do
    const grip = await pg.evaluate(`(g => [g.getAttribute("aria-label"), g.getAttribute("aria-description")])(document.querySelector('[data-testid="d2-grip-edit"]'))`);
    eq(grip, [await pg.evaluate("I18N.t('draw2.pal.grip.name', { name: I18N.t('draw2.pal.edit') })"), await pg.evaluate("I18N.t('draw2.pal.grip.keys')")]);
    assert(/Enter/.test(grip[1]) && /Escape/.test(grip[1]), "the handle names its keys");
    // a click on a handle with a little jitter is a click: nothing moves, nothing is stored
    const stored = await pg.evaluate("Number(document.documentElement.dataset.d2Style || 0)");
    { const [gx, gy] = await margin(pg, '[data-testid="d2-grip-edit"]'); await pg.mouse.move(gx, gy); await pg.mouse.down(); await pg.mouse.move(gx + 1, gy + 1); await pg.mouse.up(); await frames(pg); }
    eq(await rects(pg), home);
    eq(await pg.evaluate("Number(document.documentElement.dataset.d2Style || 0)"), stored);
    /** drags a palette by its handle with the mouse to a page point; `hint`: the edge it says it will dock on before it is let go */
    const drag = async (id, x, y, hint) => {
      const [gx, gy] = await margin(pg, `[data-testid="d2-grip-${id}"]`);
      await pg.mouse.move(gx, gy); await pg.mouse.down(); await pg.mouse.move(x, y, { steps: 8 });
      if (hint !== undefined) eq(await pg.evaluate("(h => h.hidden ? '' : h.dataset.edge)(document.querySelector('#d2-dock-hint'))"), hint);
      await pg.mouse.up(); await frames(pg);
      return [gx, gy];
    };
    // floating: the palette follows the pointer
    // a spot for its top edge that is farther than the snap distance from every line a palette would snap to
    const [, gy0] = await margin(pg, '[data-testid="d2-grip-edit"]');
    const lines = Object.entries(home).filter(([id, q]) => q && id !== "edit").flatMap(([, q]) => [q.y + q.h, q.y - home.edit.h, q.y, q.y + q.h - home.edit.h]).concat([0, 720 - home.edit.h]);
    let top = 100, room = -1;
    for (let t = 100; t < 600; t++) { const d = Math.min(...lines.map(l => Math.abs(t - l))); if (d > room) { room = d; top = t; } }
    assert(room > 16, "a free spot to drop the palette on");
    const [ex, ey] = await drag("edit", 300, top + (gy0 - home.edit.y), "");
    let r = await rects(pg);
    eq(r.edit.dock, "float");
    assert(Math.abs(r.edit.x - (300 - (ex - home.edit.x))) <= 1 && Math.abs(r.edit.y - top) <= 1, "the palette follows the pointer");
    // docked on the bottom as a row, on the right as a column
    await drag("view", 640, 719, "bottom");
    await drag("history", 1279, 300, "right");
    r = await rects(pg);
    eq([r.view.dock, r.view.orient, r.view.y + r.view.h, r.history.dock, r.history.orient], ["bottom", "h", 720, "right", "v"]);
    // a full right column wraps: the palette stands at the right edge, or flush against the column beside it
    assert(r.history.x + r.history.w === 1280 || Object.values(r).some(q => q && q.dock === "right" && q.x === r.history.x + r.history.w), "docked in the right column");
    // two floating palettes: one dropped 6 px from the other snaps flush to it, on the same line
    // a spot for the top of "view" such that no line a palette snaps to (the edges of the others, the page) lies within the snap distance of it
    // or of the top of "history" dropped 4 px lower: the snap of the two to each other is then the only one at work
    const others = Object.entries(await rects(pg)).filter(([id, q]) => q && id !== "view" && id !== "history").map(([, q]) => q);
    const apart = (ph, v) => Math.min(...others.flatMap(q => [q.y + q.h, q.y - ph, q.y, q.y + q.h - ph]).concat([0, 720 - ph]).map(l => Math.abs(v - l)));
    let rt = -1;
    for (let t = 150; t < 500 && rt < 0; t++) if (apart((await rects(pg)).view.h, t) > 14 && apart((await rects(pg)).history.h, t + 4) > 14) rt = t;
    assert(rt > 0, "a free spot to drop the two palettes on");
    const [, gyr] = await margin(pg, '[data-testid="d2-grip-view"]');
    await drag("view", 500, rt + (gyr - (await rects(pg)).view.y));
    r = await rects(pg);
    const [kx, ky] = await margin(pg, '[data-testid="d2-grip-history"]');
    await drag("history", r.view.x + r.view.w + 6 + (kx - r.history.x), r.view.y + 4 + (ky - r.history.y));
    const s2 = await rects(pg);
    eq([s2.history.dock, s2.history.x, s2.history.y], ["float", s2.view.x + s2.view.w, s2.view.y]);
    await tidy(pg, 1280, 720);
    await shot(pg, "palettes-moved");
    await setTheme(pg, "dark"); await shot(pg, "palettes-moved-dark"); await setTheme(pg, "light");
    // the layout is in the settings file the module writes, and the page keeps it
    await until(pg, "Number(document.documentElement.dataset.d2Style || 0) >= 1");
    // and after a reload the palettes are where they were left
    { const left = await rects(pg); await pg.reload(); await until(pg, "document.documentElement.dataset.d2Ready === '1'"); await frames(pg); eq(await rects(pg), left); }
    const layout = JSON.parse(await pg.evaluate("window.MZDRAW.style()")).layout;
    // (docking a palette in a column numbers that column again: its neighbours are written too)
    const ids = layout.palettes.map(p => p.id);
    eq(["edit", "history", "view"].filter(id => !ids.includes(id)), []);
    eq(layout.palettes.filter(p => p.dock === "float").map(p => p.id).sort(), ["edit", "history", "view"]);
    // the keyboard: the arrows move a palette 8 px (32 with Shift), Escape puts it back, Enter floats it and docks it again
    await pg.focus('[data-testid="d2-grip-tools"]');
    await pg.keyboard.press("ArrowRight"); await pg.keyboard.press("Shift+ArrowDown"); await frames(pg);
    r = await rects(pg);
    eq([r.tools.dock, r.tools.x, r.tools.y], ["float", home.tools.x + 8, home.tools.y + 32]);
    await pg.keyboard.press("Escape"); await frames(pg);
    eq((await rects(pg)).tools, home.tools);
    await pg.keyboard.press("Enter"); await frames(pg); eq((await rects(pg)).tools.dock, "float");
    await pg.keyboard.press("Enter"); await frames(pg); eq((await rects(pg)).tools, home.tools);
    eq(await pg.evaluate("document.activeElement.dataset.testid"), "d2-grip-tools");
    // a double click on the handle expands a collapsed palette: every edit command is in view; the general tools palette has no collapsed state
    await pg.dblclick('[data-testid="d2-grip-edit"]', { position: { x: 20, y: 3 } }); await frames(pg);
    assert(await pg.isVisible('#d2-pal-edit [data-testid="d2-cut"]'), "the edit palette expanded");
    await pg.dblclick('[data-testid="d2-grip-tools"]', { position: { x: 20, y: 3 } }); await frames(pg);
    assert(await pg.isVisible('#d2-pal-tools [data-testid="d2-head-bonds"]') && !(await rects(pg)).tools.collapsed, "the tools palette stays whole");
    // the Palettes menu: hide one, collapse one again, then hide all and show them, then reset the layout
    await pg.click('[data-testid="d2-palettes"]');
    await pg.click('[data-testid="d2-menu-hidden-keys"]'); await frames(pg);
    eq((await rects(pg)).keys, null);
    await pg.click('[data-testid="d2-menu-collapsed-edit"]'); await frames(pg);
    assert(await pg.isHidden('[data-testid="d2-cut"]'), "the edit palette collapsed");
    assert(await pg.isDisabled('[data-testid="d2-menu-collapsed-tools"]') && await pg.isEnabled('[data-testid="d2-menu-collapsed-edit"]'), "the general tools palette cannot collapse");
    assert(await pg.isDisabled('[data-testid="d2-menu-orient-tools"]') && await pg.isEnabled('[data-testid="d2-menu-orient-edit"]'), "only a floating palette turns");
    const was = (await rects(pg)).edit.orient;       // a floating palette keeps the orientation of its edge: the edit row
    await pg.click('[data-testid="d2-menu-orient-edit"]'); await frames(pg); eq([was, (await rects(pg)).edit.orient], ["h", "v"]);
    // the key \ with the focus on a handle (not the canvas) hides every palette too; the Palettes button brings them back
    await pg.focus('[data-testid="d2-grip-tools"]'); await pg.keyboard.press("\\"); await frames(pg);
    eq(Object.values(await rects(pg)).filter(Boolean), []);
    await pg.click("#d2-show-all"); await frames(pg);
    assert(await pg.isHidden("#d2-show-all") && (await rects(pg)).tools, "the palettes are back");
    // the key \ on the canvas: every palette hidden, the whole page is canvas; the Palettes button brings them back
    await pg.focus("#d2-canvas"); await pg.keyboard.press("\\"); await frames(pg);
    eq(Object.values(await rects(pg)).filter(Boolean), []);
    eq(await pg.evaluate("[document.querySelector('#d2-canvas').clientWidth, document.querySelector('#d2-canvas').clientHeight]"), [1280, 720]);
    await pg.click("#d2-show-all"); await frames(pg);
    assert(await pg.isHidden("#d2-show-all") && (await rects(pg)).tools, "the palettes are back");
    await pg.click('[data-testid="d2-palettes"]'); await pg.click('[data-testid="d2-menu-reset"]'); await frames(pg);
    eq(await rects(pg), home);
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.style()")).layout, undefined);
    await pg.setViewportSize({ width: 1280, height: 800 }); await frames(pg);
  });
  await ctx.close();

  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }));
  await step("tool groups: one button per group selects the member it shows and lists every member; a member picked becomes the one shown, a kind in view on its own never does", async () => {
    // a fresh page: nothing has been chosen yet, so each button shows what its group was made to offer first
    eq((await state(pg)).tool, "bond:1");
    const listed = group => pg.evaluate(g => [...document.querySelectorAll(`#d2-fly-${g} button[data-cmd]`)].filter(b => b.offsetParent).map(b => b.dataset.cmd), group);
    const faceOf = group => pg.evaluate(g => document.querySelector(`[data-testid="d2-head-${g}"] svg`)?.dataset.icon || document.querySelector(`[data-testid="d2-head-${g}"]`).textContent, group);
    eq([await faceOf("bonds"), await faceOf("rings"), await faceOf("charges"), await faceOf("objects")], ["bond:1", "ring:6a", "charge:+", "arrow"]);
    await tool(pg, "select"); await want(pg, { tool: "select" });
    // one click: the tool is selected AND every member is listed, the single bond first, the double bond (in view on its own) listed again
    await pg.click('[data-testid="d2-head-bonds"]'); await want(pg, { tool: "bond:1" });
    eq(await listed("bonds"), ["bond:1", "bond:2", "bond:3", "bond:up", "bond:down", "bond:wavy", "bond:dash", "bond:bdash", "bond:hash", "bond:bold", "bond:dative", "bond:hbond", "chain"]);
    eq(await pg.evaluate("document.querySelectorAll('[data-testid=\"d2-bond:2\"]').length"), 1);          // one test id: the one in view
    eq(await pg.getAttribute('[data-testid="d2-head-bonds"]', "aria-expanded"), "true");
    // the button names its group and its face, says it opens a list, and marks the group of the tool in use (not a pressed state beside an expanded one)
    eq(await pg.evaluate("(b => [b.getAttribute('aria-label'), b.title.startsWith(b.getAttribute('aria-label') + ' '), b.getAttribute('aria-haspopup'), b.hasAttribute('aria-pressed'), b.getAttribute('aria-current')])(document.querySelector('[data-testid=\"d2-head-bonds\"]'))"),
      [await pg.evaluate("I18N.t('draw2.fly.bonds') + ': ' + I18N.t('draw2.tool.bond.1')"), true, "true", false, "true"]);
    // every row of a list is a target of 44 px or more, the lists of names too
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-fly-bonds button[data-cmd]')].filter(b => Math.min(b.offsetWidth, b.offsetHeight) < 44).length"), 0);
    // a press outside the list shuts it (on the canvas); a press inside does not
    await pg.mouse.click(cx, cy + 200); eq(await listed("bonds"), []); await want(pg, { tool: "bond:1" });
    await pg.click('[data-testid="d2-head-bonds"]'); eq((await listed("bonds")).length, 13);
    // a click on the button of a list that is open shuts it, and the tool stays
    await pg.click('[data-testid="d2-head-bonds"]'); eq(await listed("bonds"), []); await want(pg, { tool: "bond:1" });
    await tool(pg, "select"); await pg.click('[data-testid="d2-head-rings"]'); await want(pg, { tool: "ring:6a" });          // benzene, not the ring of three
    eq(await listed("rings"), ["ring:6a", "ring:6", "ring:5", "ring:3", "ring:4", "ring:7", "ring:8"]);
    await pg.keyboard.press("Escape"); eq(await listed("rings"), []);
    // the button follows the member picked from the list; the double bond, in view on its own, is not taken for it
    await pg.click('[data-testid="d2-bond:2"]'); await want(pg, { tool: "bond:2" });
    await tool(pg, "select"); await pg.click('[data-testid="d2-head-bonds"]'); await want(pg, { tool: "bond:1" });
    await pg.click('[data-testid="d2-bond:wavy"]'); await want(pg, { tool: "bond:wavy" });
    eq(await listed("bonds"), []);          // picking closes the list
    eq(await faceOf("bonds"), "bond:wavy");
    await tool(pg, "select"); await pg.click('[data-testid="d2-head-bonds"]'); await want(pg, { tool: "bond:wavy" });
    await pg.click('[data-testid="d2-bond:1"]'); await want(pg, { tool: "bond:1" });
    eq(await faceOf("bonds"), "bond:1");
    // the face is the module's memory: it is in the settings file, and a reload brings it back
    await tool(pg, "bond:hash"); await until(pg, "Number(document.documentElement.dataset.d2Style || 0) >= 1");
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.style()")).layout.heads, { bonds: "bond:hash" });
    await pg.reload(); await until(pg, "document.documentElement.dataset.d2Ready === '1'"); await frames(pg);
    eq(await faceOf("bonds"), "bond:hash");
    // a group with a face of its own icon (the elements, the text) selects nothing and opens its list with the typed entry
    const before = (await state(pg)).tool;
    await pg.click('[data-testid="d2-head-atoms"]'); eq((await state(pg)).tool, before);
    assert(await pg.isVisible("#d2-element"), "the element field is listed");
    await pg.keyboard.press("Escape");
    // the lists of names (charges, labels; arrows, reaction objects) have rows of 44 px too, and the new tool is named in the button
    for (const g of ["charges", "objects"]) {
      await pg.click(`[data-testid="d2-head-${g}"]`);
      eq(await pg.evaluate(id => [...document.querySelectorAll(`#d2-fly-${id} button[data-cmd]`)].filter(b => b.offsetParent && Math.min(b.offsetWidth, b.offsetHeight) < 44).length, g), 0);
      assert((await listed(g)).length >= 2, g + " lists its members");
      await pg.keyboard.press("Escape");
    }
    // the Palettes menu does not list the old tool palettes, and the settings file never names them
    eq(await pg.evaluate("[...document.querySelectorAll('.menu input[data-act=\"hidden\"]')].map(c => c.dataset.pal).filter(id => ['bonds', 'rings', 'atoms', 'charges', 'objects'].includes(id))"), []);
    await pg.click('[data-testid="d2-palettes"]'); await pg.click('[data-testid="d2-menu-reset"]'); await frames(pg);
    eq(await faceOf("bonds"), "bond:1");
  });
  await step("tool groups by keyboard: Enter on a group selects its member and lists them with the focus on it, the arrows walk the list, Enter picks, Escape closes, the focus comes back; Tab leaves", async () => {
    await tool(pg, "select");
    await pg.focus('[data-testid="d2-head-rings"]'); await pg.keyboard.press("Enter"); await want(pg, { tool: "ring:6a" });
    eq(await pg.evaluate("document.activeElement.dataset.testid"), "d2-ring:6a");          // the focus on the member in use
    await pg.keyboard.press("ArrowDown"); await pg.keyboard.press("ArrowDown"); await pg.keyboard.press("ArrowDown");
    eq(await pg.evaluate("document.activeElement.dataset.testid"), "d2-ring:3");
    await pg.keyboard.press("Enter"); await want(pg, { tool: "ring:3" });
    eq(await pg.evaluate("document.activeElement.dataset.testid"), "d2-head-rings");          // picked: the list is shut and the focus is back
    await pg.keyboard.press("Enter"); await want(pg, { tool: "ring:3" });          // the button now shows the ring of three
    await pg.keyboard.press("Escape");
    eq(await pg.evaluate("[document.activeElement.dataset.testid, document.querySelector('#d2-fly-rings').hidden]"), ["d2-head-rings", true]);
    // the arrow key across the palette lists the members without selecting anything else
    await tool(pg, "select"); await pg.focus('[data-testid="d2-head-charges"]'); await pg.keyboard.press("ArrowRight");
    assert(await pg.isVisible('[data-testid="d2-charge:-"]'), "the list is open"); eq((await state(pg)).tool, "select");
    await pg.keyboard.press("Escape");
    await tool(pg, "ring:6a");
  });
  await ctx.close();
  // by touch and by pen: the same, with 44 px targets
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  await step("tool groups by touch and by pen: a tap or a pen press on a group selects its member and lists them, a tap on a member picks it; 44 px targets", async () => {
    const box = async sel => pg.locator(sel).boundingBox();
    for (const sel of ['[data-testid="d2-head-bonds"]', '[data-testid="d2-head-rings"]', '[data-testid="d2-head-atoms"]', '[data-testid="d2-head-charges"]', '[data-testid="d2-head-objects"]', '[data-testid="d2-head-text"]', '[data-testid="d2-bond:2"]', '[data-testid="d2-atom:C"]']) {
      const b = await box(sel); assert(b.width >= 44 && b.height >= 44, sel + " is a target for a finger: " + JSON.stringify(b));
    }
    const tap = async sel => { const b = await box(sel); await pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2); };
    await tap('[data-testid="d2-head-bonds"]'); await want(pg, { tool: "bond:1" });
    assert(await pg.isVisible('[data-testid="d2-bond:dative"]'), "a tap lists every bond kind");
    const b = await box('[data-testid="d2-bond:dative"]'); assert(b.width >= 40 && b.height >= 40, "a member is a target for a finger: " + JSON.stringify(b));
    await tap('[data-testid="d2-bond:3"]'); await want(pg, { tool: "bond:3" });
    assert(await pg.isHidden('[data-testid="d2-bond:dative"]'), "the list is shut once a member is picked");
    // a tap on the canvas draws with the tool picked
    await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    // a pen: press on the button of the rings, pick the cyclopentane from the list
    const cdp = await pg.context().newCDPSession(pg);
    const pen = async sel => { const [x, y] = await center(pg, sel); for (const [type, buttons] of [["mouseMoved", 0], ["mousePressed", 1], ["mouseReleased", 0]]) await cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 }); await frames(pg); };
    await pen('[data-testid="d2-head-rings"]'); await want(pg, { tool: "ring:6a" });
    assert(await pg.isVisible('[data-testid="d2-ring:3"]'), "a pen press lists every ring");
    await pen('[data-testid="d2-ring:3"]'); await want(pg, { tool: "ring:3" });
    eq(await pg.evaluate("document.querySelector('[data-testid=\"d2-head-rings\"] svg').dataset.icon"), "ring:3");
  });
  await ctx.close();
  // the steps after these go on in a context with a mouse and keyboard only, as they did
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }));
  await step("side palette: a click on its title is not undone by a layout that runs before the toggle event arrives", async () => {
    // The disclosure changes at once when the title is clicked, but the module hears of it in the `toggle` event, which comes in a later task.
    // A layout that runs in between (a resize, here) must not put the old state back. All in one evaluate, so there is no timing to hope for.
    const r = await pg.evaluate(async () => {
      const d = /** @type {HTMLDetailsElement} */ (document.querySelector("#d2-data-more")), summary = /** @type {HTMLElement} */ (d.querySelector(":scope > summary"));
      const was = d.open;
      summary.click();
      window.dispatchEvent(new Event("resize"));                                   // a layout, before the toggle event
      const during = d.open;
      await new Promise(done => d.addEventListener("toggle", done, { once: true }));
      await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)));
      const data = JSON.parse(window.MZDRAW.palettes(innerWidth, innerHeight, "")).palettes.find((/** @type {any} */ p) => p.id === "data");
      return { was, during, after: d.open, module_collapsed: data.collapsed };
    });
    eq(r, { was: false, during: true, after: true, module_collapsed: false });
    // and the same going back: closed by a click, it stays closed through a layout before the event
    const back = await pg.evaluate(async () => {
      const d = /** @type {HTMLDetailsElement} */ (document.querySelector("#d2-data-more"));
      /** @type {HTMLElement} */ (d.querySelector(":scope > summary")).click();
      window.dispatchEvent(new Event("resize"));
      const during = d.open;
      await new Promise(done => d.addEventListener("toggle", done, { once: true }));
      await new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)));
      const data = JSON.parse(window.MZDRAW.palettes(innerWidth, innerHeight, "")).palettes.find((/** @type {any} */ p) => p.id === "data");
      return { during, after: d.open, module_collapsed: data.collapsed };
    });
    eq(back, { during: false, after: false, module_collapsed: true });
  });
  await step("autosave: the drawing is saved in the browser, offered on the next visit, restored with the same bytes, or discarded; the style is remembered", async () => {
    const ready = () => until(pg, "document.documentElement.dataset.d2Ready === '1'");
    const saves = () => pg.evaluate("Number(document.documentElement.dataset.d2Saved || 0)");
    eq(await pg.evaluate("document.documentElement.dataset.d2Autosave"), "on");
    assert(await pg.isHidden("#d2-restore"), "nothing saved yet, nothing offered");
    await pg.fill("#d2-text", "C[C@H](N)C(=O)O"); await pg.click("#d2-add"); await want(pg, { atoms: 6, bonds: 5 });
    await tool(pg, "arrow"); await pg.mouse.click(cx + 200, cy + 150); await want(pg, { objects: 1 });
    await until(pg, "Number(document.documentElement.dataset.d2Saved || 0) >= 1");       // one second after the last change
    const doc = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await pg.reload(); await ready();
    eq(await state(pg), { focus: 0, atoms: 0, bonds: 0, objects: 0, tool: "bond:1", style: "mzlab", warnings: 0, std: 0, selected: 0 });
    assert(await pg.isVisible("#d2-restore"), "the saved drawing is offered");
    eq(await pg.innerText("#d2-restore-text"), await pg.evaluate("I18N.t('draw2.restore.found.objects', { atoms: 6, bonds: 5, objects: 1 })"));
    // while the offer waits nothing is written: a stray drawing does not replace the saved one
    await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    await hold(pg, 1500);       // an absence has no event to wait for: the page's own clock goes 1.5 s past the change, the autosave of the page waits 1 s
    eq(await saves(), 0);
    await shot(pg, "restore");
    // the saved drawing replaces the stray one, which was not saved: the question comes first, and "Don't save" lets the restore go on
    await pg.click("#d2-restore-yes"); eq(await pg.isVisible("#d2-unsaved"), true); await want(pg, { atoms: 2, bonds: 1 }); await dontSave(pg);
    await want(pg, { atoms: 6, bonds: 5, objects: 1 });
    assert(await pg.isHidden("#d2-restore"), "the offer is gone");
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), doc);       // the same bytes, ids included
    assert(await pg.isDisabled('[data-testid="d2-undo"]'), "an opened drawing has no history");
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.restore.done')"));
    // work goes on and is saved again; on the next visit Discard deletes it for good
    await tool(pg, "atom:O"); await pg.mouse.click(cx - 250, cy - 150); await want(pg, { atoms: 7 });
    await until(pg, "Number(document.documentElement.dataset.d2Saved || 0) >= 1");
    await pg.reload(); await ready();
    eq(await pg.innerText("#d2-restore-text"), await pg.evaluate("I18N.t('draw2.restore.found.objects', { atoms: 7, bonds: 5, objects: 1 })"));
    await pg.click("#d2-restore-no");
    await until(pg, "document.querySelector('#d2-restore').hidden");       // the file is deleted first, then the offer goes
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.restore.dropped')"));
    eq((await state(pg)).atoms, 0);
    await pg.reload(); await ready();
    assert(await pg.isHidden("#d2-restore"), "a discarded drawing is not offered again");
    // an emptied canvas is saved as empty and is not offered
    await tool(pg, "ring:6a"); await pg.mouse.click(cx, cy); await until(pg, "Number(document.documentElement.dataset.d2Saved || 0) >= 1");
    await tool(pg, "clear"); await until(pg, "Number(document.documentElement.dataset.d2Saved || 0) >= 2");
    await pg.reload(); await ready();
    assert(await pg.isHidden("#d2-restore"), "an empty drawing is not offered");
    // the style is remembered too: as the settings file the module writes, read back by the module on the next visit
    const kept = () => pg.evaluate("Number(document.documentElement.dataset.d2Style || 0)");
    await pg.selectOption("#d2-style", "acs-1996"); await want(pg, { style: "acs-1996" });
    await until(pg, "Number(document.documentElement.dataset.d2Style || 0) >= 1");
    await pg.reload(); await ready();
    eq((await state(pg)).style, "acs-1996");
    eq(await pg.inputValue("#d2-style"), "acs-1996");
    eq(await pg.innerText("#d2-style-note"), await pg.evaluate("I18N.t('draw2.style.acs-1996.note')"));
    eq(await kept(), 0);                                    // reading it back is not a change
    // a kept file the module refuses (damaged, or of a newer mzDraw) is ignored: the page starts in the default style
    for (const bad of ['{"format":"mzdraw-settings/1","style":{"bondLength":', '{"format":"mzdraw-settings/9","style":{}}']) {
      await pg.evaluate(async text => { const w = await (await (await navigator.storage.getDirectory()).getFileHandle("mzdraw-settings.json", { create: true })).createWritable(); await w.write(text); await w.close(); }, bad);
      await pg.reload(); await ready();
      eq((await state(pg)).style, "mzlab");
      eq(await pg.inputValue("#d2-style"), "mzlab");
    }
    await pg.selectOption("#d2-style", "slides"); await until(pg, "Number(document.documentElement.dataset.d2Style || 0) >= 1");
    await pg.reload(); await ready();
    eq((await state(pg)).style, "slides");
    await pg.selectOption("#d2-style", "mzlab"); await until(pg, "Number(document.documentElement.dataset.d2Style || 0) >= 1");
  });
  await step("drawing checks: a wedge drawn onto a CH2 gives one line; Enter on it selects its atom and bond; the drawing is not changed", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0, std: 0 });
    await pg.click("#d2-std summary");                                   // the panel is closed until it is opened
    eq(await pg.innerText("#d2-std-note"), "");                           // nothing drawn, nothing said
    await tool(pg, "bond:1"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1, std: 0 });
    eq(await pg.innerText("#d2-std-note"), await pg.evaluate("I18N.t('draw2.std.none')"));
    await tool(pg, "bond:up"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 3, bonds: 2, std: 1 });      // a wedge starts on the first atom, which is now a CH2
    eq(await pg.locator("#d2-std-list li").count(), 1);
    eq(await pg.locator("#d2-std-list button").getAttribute("data-key"), "std.stereo.notCentre");
    eq(await pg.innerText("#d2-std-list button"), (await pg.evaluate("I18N.t('draw2.std.grade.warn')")) + " " + (await pg.evaluate("I18N.t('draw2.std.stereo.notCentre', { n: 1 })")));
    const report = JSON.parse(await pg.evaluate("window.MZDRAW.save('std')"));
    eq(report.checks.map(c => [c.key, c.grade, c.atoms.length, c.bonds.length]), [["std.stereo.notCentre", "warn", 1, 1]]);
    await pg.locator("#d2-std-list").scrollIntoViewIfNeeded();
    await shot(pg, "checks");
    await shotEl(pg, "#d2-std-panel", "std-light");
    await setTheme(pg, "dark"); await shotEl(pg, "#d2-std-panel", "std-dark");
    await setTheme(pg, "light");
    const before = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await pg.focus("#d2-std-list button"); await pg.keyboard.press("Enter");
    await want(pg, { selected: 2 });                                      // the atom and the bond the finding is about
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), before);       // a selection is no change and no history step
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape"); await want(pg, { selected: 0 });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1, std: 0 });      // the line goes with the wedge
  });
  await step("geometry checks: two atoms drawn on one spot give a line of grade error; Enter on it and a click on it select the two atoms; the line goes with the atoms and comes back with undo", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0, std: 0 });
    const clash = { format: "mzdraw/1", next: 4, atoms: [{ id: 1, el: "C", x: 0, y: 0 }, { id: 2, el: "O", x: 0.1, y: 0 }, { id: 3, el: "C", x: 2, y: 0 }], bonds: [], objects: [] };
    await pg.evaluate(t => /** @type {any} */ (window).MZDRAW.open(t), JSON.stringify(clash)); await tool(pg, "fit"); await tool(pg, "select"); await want(pg, { atoms: 3, std: 1 });       // (the page repaints on the next command)
    if (!(await pg.evaluate("document.querySelector('#d2-std').open"))) await pg.click("#d2-std summary");
    eq(await pg.locator("#d2-std-list button").getAttribute("data-key"), "std.geom.atomClash");
    eq(await pg.innerText("#d2-std-list button"), (await pg.evaluate("I18N.t('draw2.std.grade.error')")) + " " + (await pg.evaluate("I18N.t('draw2.std.geom.atomClash', { n: 1 })")));
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.save('std')")).checks, [{ key: "std.geom.atomClash", grade: "error", atoms: [1, 2] }]);
    await pg.locator("#d2-std-list").scrollIntoViewIfNeeded();
    await shotEl(pg, "#d2-std-panel", "std-geom-clash");
    await pg.focus("#d2-std-list button"); await pg.keyboard.press("Enter"); await want(pg, { selected: 2 });      // the two atoms of the clash
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape"); await want(pg, { selected: 0 });
    await pg.click("#d2-std-list button"); await want(pg, { selected: 2 });
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape"); await want(pg, { selected: 0 });
    await pg.keyboard.press("Control+a"); await want(pg, { selected: 3 });
    await pg.keyboard.press("Delete"); await want(pg, { atoms: 0, std: 0 });                                    // the line goes with the atoms
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 3, std: 1 });                                 // and comes back with them
  });
  await step("binary CDX: a file opened by the keyboard (focus on Open, Enter) is read, a cut one is refused in words", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    const open = async name => { const [fc] = await Promise.all([pg.waitForEvent("filechooser"), (async () => { await pg.focus("#d2-open"); await pg.keyboard.press("Enter"); })()]); return fc; };
    await (await open()).setFiles({ name: "dimethylamine.cdx", mimeType: "chemical/x-cdx", buffer: CDX }); await want(pg, { atoms: 3, bonds: 2 });
    await tool(pg, "undo"); await want(pg, { atoms: 0 });
    await (await open()).setFiles({ name: "cut.cdx", mimeType: "chemical/x-cdx", buffer: CDX.subarray(0, 90) }); await until(pg, "document.querySelector('#d2-note').textContent.length > 0");
    eq(await pg.innerText("#d2-note"), await pg.evaluate("I18N.t('error.draw2.cdx')"));
    await want(pg, { atoms: 0 });
  });

  await ctx.close();

  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true }));
  await step("tablet 768x1024 with touch: the same loop by tapping, no sideways scroll", async () => {
    assert(await pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), "the page scrolls sideways at 768 px");
    await loop(pg, cx, cy, (x, y) => pg.touchscreen.tap(x, y), "tablet");
    // the clipboard and the transforms by tapping the buttons
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:down"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    await tool(pg, "select"); await pg.touchscreen.tap(cx, cy); await want(pg, { selected: 1 });
    await tool(pg, "copy"); await tool(pg, "paste"); await want(pg, { atoms: 3, bonds: 1, selected: 1 });
    await tool(pg, "rotate-r"); await tool(pg, "cut"); await want(pg, { atoms: 2, bonds: 1 });
    // a reaction arrow and a plus by tapping
    await tool(pg, "arrow"); await pg.touchscreen.tap(cx + 100, cy + 100); await tool(pg, "plus"); await pg.touchscreen.tap(cx - 100, cy + 100); await want(pg, { objects: 2 });
  });
  await step("tablet with touch: the SMILES file is added by tapping Add, the broken line is named", async () => {
    await tapPalette(pg, "structure", true);                 // the field is in the Structure palette, which the tablet preset keeps hidden
    await smilesFile(pg, async () => { await pg.tap("#d2-add"); });
    await shot(pg, "arch-std-09-smiles-file-touch");
    await tapPalette(pg, "structure", false);               // as the next steps found it
  });
  await step("tablet with touch and a pen: bold, dative and hydrogen bonds by a tap and by a pen, each press one undo step", async () => {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "select"); await pg.touchscreen.tap(cx + 200, cy + 200);
    await tool(pg, "bond:1"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    const mid = [cx + 17, cy - 10];
    for (const [t, k] of [["bond:bold", "bold"], ["bond:dative", "dative"], ["bond:hbond", "hbond"]]) {
      await tool(pg, t); await pg.touchscreen.tap(...mid); await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === '${k}'`);
    }
    await shot(pg, "bond-kinds-touch");
    const cdp = await pg.context().newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    await tool(pg, "bond:dative");
    await pen("mouseMoved", ...mid); await pen("mousePressed", ...mid); await pen("mouseReleased", ...mid);
    await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'dative'");
    await tool(pg, "bond:bold");
    await pen("mouseMoved", ...mid); await pen("mousePressed", ...mid); await pen("mouseReleased", ...mid);
    await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'bold'");
    // a pen pressed on the first atom (where the first click drew it) with the dative tool draws a new bond that starts there: the donor is its first atom
    await tool(pg, "bond:dative");
    const atoms = (await doc()).atoms;
    await pen("mouseMoved", cx, cy); await pen("mousePressed", cx, cy); await pen("mouseReleased", cx, cy);
    await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).bonds.length === 2`);
    eq([(await doc()).bonds[1].a, (await doc()).bonds[1].k], [atoms[0].id, "dative"]);
    // the taps and the pen presses: 3 kinds by tap, dative and bold by pen, one bond by pen: six undo steps leave the one plain bond
    for (let i = 0; i < 6; i++) await tool(pg, "undo");
    eq((await doc()).bonds.length, 1);
    eq((await doc()).bonds[0].k, undefined);
    // a tap within the palm window after a pen event (500 ms of the page clock) is not a touch: the next step starts after it
    await hold(pg, 650);
  });

  await step("tablet with touch and a pen: the side of a double bond and the dashed tools by a tap and by a pen, each press one undo step", async () => {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:2"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    const mid = [cx + 17, cy - 10];
    await pg.touchscreen.tap(...mid); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].pos === 'l'");
    await tool(pg, "bond:dash"); await pg.touchscreen.tap(...mid); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'dash'");
    await shot(pg, "bond-display-touch");
    // a pen
    const cdp = await pg.context().newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    await tool(pg, "bond:2");
    await pen("mouseMoved", ...mid); await pen("mousePressed", ...mid); await pen("mouseReleased", ...mid);
    await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].pos === 'c'");
    await tool(pg, "bond:hash");
    await pen("mouseMoved", ...mid); await pen("mousePressed", ...mid); await pen("mouseReleased", ...mid);
    await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].k === 'hash'");
    for (let i = 0; i < 4; i++) await tool(pg, "undo");
    eq((await doc()).bonds[0].pos, undefined);
    eq((await doc()).bonds[0].k, undefined);
  });

  await step("tablet with touch and a pen: after a pen stroke the first finger tap once the palm window is over draws (a tap inside it is a palm by design), finger and pen alternate, the keyboard undo is unaffected", async () => {
    // the shared page, straight after the pen step above: a finger within half a second of a pen event is a palm (editor_touch.rs), so a
    // test that taps right after a pen stroke loses that tap whole. The wait is on the page's own clock, never a fixed sleep.
    const cdp = await pg.context().newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); return pg.evaluate("performance.now()"); };
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "chain");
    for (let round = 0; round < 3; round++) {
      const t0 = await penTap(cx - 100, cy - 100); await want(pg, { atoms: 3, bonds: 2 });
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "chain");
      await palmOver(pg, t0);
      await pg.touchscreen.tap(cx + 100, cy - 100); await want(pg, { atoms: 3, bonds: 2 });         // the first tap after the window draws
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 0, bonds: 0 });                  // the keyboard route is unaffected
    }
  });

  await step("tablet with touch and a pen: lone pairs and a curved arrow are drawn from a lone pair to a carbon by a finger and by a pen, the curve follows the carbon and is bent by its handle", async () => {
    const cdp = await pg.context().newCDPSession(pg);
    const touch = (type, x, y) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ id: 1, x, y }] });
    const finger = { down: (x, y) => touch("touchStart", x, y), move: (x, y) => touch("touchMove", x, y), up: () => touch("touchEnd", 0, 0) };
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    let at = [0, 0];
    const stylus = { down: async (x, y) => { at = [x, y]; await pen("mouseMoved", x, y); await pen("mousePressed", x, y); }, move: async (x, y) => { at = [x, y]; await pen("mouseMoved", x, y); }, up: () => pen("mouseReleased", ...at) };
    // a finger within half a second of a pen is a palm and is ignored: let the page's clock pass the pen of the step before
    await hold(pg, 800);
    for (const [how, tag] of [[finger, "touch"], [stylus, "pen"]]) {
      let last = [0, 0];
      const wrap = { down: (x, y) => { last = [x, y]; return how.down(x, y); }, move: (x, y) => { last = [x, y]; return how.move(x, y); }, up: () => how.up(...last) };
      const r = await curveRound(pg, cx, cy, wrap, tag).catch(e => { throw new Error(tag + ": " + String(e && e.message || e)); });
      assert(Math.abs(r.n1 - r.n0) > 0.2, tag + ": the handle bent the curve " + r.n0 + " -> " + r.n1);
    }
    await hold(pg, 800);
  });
  await step("tablet with touch and a pen: the chain tool adds two bonds by a tap and draws a zigzag by a finger drag and by a pen drag, the count is shown while it is held, each gesture is one undo step", async () => {
    // (a page of its own: a tap that follows synthetic touch or pen events is dropped by the browser, so the tap comes first)
    const t = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    const { pg, cx, cy } = t;
    try {
      const cdp = await t.ctx.newCDPSession(pg);
      const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([id, x, y]) => ({ id, x, y })) });
      const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
      const dx = 0.866 * 40;
      await tool(pg, "chain"); await want(pg, { tool: "chain" });
      await pg.touchscreen.tap(cx + 100, cy - 100); await want(pg, { atoms: 3, bonds: 2 });
      // a finger drag: the count is shown while it is held
      await touch("touchStart", [[1, cx - 200, cy]]); await touch("touchMove", [[1, cx - 150, cy]]); await touch("touchMove", [[1, cx - 200 + 4 * dx, cy]]);
      await want(pg, { atoms: 3, bonds: 2 });
      await shot(pg, "chain-tablet");
      await touch("touchEnd", []); await want(pg, { atoms: 8, bonds: 6 });
      // a pen drag
      for (const [type, x] of [["mouseMoved", cx - 200], ["mousePressed", cx - 200], ["mouseMoved", cx - 150], ["mouseMoved", cx - 200 + 3 * dx], ["mouseReleased", cx - 200 + 3 * dx]]) await pen(type, x, cy + 150);
      await want(pg, { atoms: 12, bonds: 9 });
      for (const [a, b] of [[8, 6], [3, 2], [0, 0]]) { await pg.keyboard.press("Control+z"); await want(pg, { atoms: a, bonds: b }); }
    } finally { await t.ctx.close(); }
  });
  await step("tablet with touch: two fingers, one lifts, the other moves on alone and a second finger lands again: the view does not jump, a tap still lands on the atom", async () => {
    // (a page of its own, the tap first, as above)
    const t = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    const { pg, cx, cy } = t;
    try {
      const cdp = await t.ctx.newCDPSession(pg);
      const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([id, x, y]) => ({ id, x, y })) });
      await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });          // a bond from (cx, cy)
      const doc = await pg.evaluate("window.MZDRAW.save('mzdraw')");
      // two fingers below the drawing; the second lifts (touchEnd names the finger that ends), the first wanders 300 px away
      await touch("touchStart", [[1, cx - 200, cy + 200]]);
      await touch("touchStart", [[1, cx - 200, cy + 200], [2, cx - 100, cy + 200]]);
      await touch("touchEnd", [[2, cx - 100, cy + 200]]);
      await touch("touchMove", [[1, cx + 100, cy + 300]]);
      // a second finger lands again beside it and both move 2 px down: the view goes 2 px down, and no further
      await touch("touchStart", [[1, cx + 100, cy + 300], [3, cx + 200, cy + 300]]);
      await touch("touchMove", [[1, cx + 100, cy + 302], [3, cx + 200, cy + 302]]);
      await touch("touchEnd", []);
      eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), doc);                         // a view gesture never edits
      // the atom is still under (cx, cy): a finger with the eraser takes it
      await tool(pg, "erase"); await want(pg, { tool: "erase" });
      await touch("touchStart", [[1, cx, cy]]); await touch("touchEnd", []);
      await want(pg, { atoms: 1, bonds: 0 });
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1 });
    } finally { await t.ctx.close(); }
  });
  await step("tablet with touch and a pen: a finger held on an atom that wanders 7 px (a pen: 5 px) is a hold, not a drag: the menu opens and nothing is drawn; a finger that goes further draws a bond", async () => {
    // (a page of its own, the tap first, as above)
    const t = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    const { pg, cx, cy } = t;
    try {
      const cdp = await t.ctx.newCDPSession(pg);
      const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([id, x, y]) => ({ id, x, y })) });
      const pen = (type, x, y, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" && !buttons ? "none" : "left", buttons, clickCount: 1 });
      const open = () => until(pg, "!document.getElementById('d2-menu').hidden"), closed = () => until(pg, "document.getElementById('d2-menu').hidden");
      await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });           // a bond from (cx, cy), the bond tool stays
      const doc = await pg.evaluate("window.MZDRAW.save('mzdraw')");
      // the finger lands on the atom, slides 7 px and back a little while it is held, and lifts: the menu of the atom, nothing drawn
      await touch("touchStart", [[1, cx, cy]]); await touch("touchMove", [[1, cx + 7, cy]]); await touch("touchMove", [[1, cx + 3, cy - 6]]);
      await hold(pg, 700); await touch("touchEnd", []);
      await open();
      eq(await pg.evaluate("document.getElementById('d2-menu').dataset.target"), "atom");
      eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), doc);
      await pg.keyboard.press("Escape"); await closed();
      // the pen: 5 px of slip while it is held
      const t0 = await pg.evaluate("performance.now()"); await palmOver(pg, t0);
      await pen("mouseMoved", cx, cy, 0); await pen("mousePressed", cx, cy, 1); await pen("mouseMoved", cx + 5, cy, 1);
      await hold(pg, 700); await pen("mouseReleased", cx + 5, cy, 0);
      await open();
      eq(await pg.evaluate("document.getElementById('d2-menu').dataset.target"), "atom");
      eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), doc);
      await pg.keyboard.press("Escape"); await closed();
      // a finger that goes 40 px is a drag, however long it is held: a bond is drawn on the empty canvas, and no menu
      // (Escape went to the canvas after a menu a finger opened, and there it also picks the select tool: the bond tool again)
      await tool(pg, "bond:1"); await want(pg, { tool: "bond:1" });
      const t1 = await pg.evaluate("performance.now()"); await palmOver(pg, t1);
      await touch("touchStart", [[1, cx - 200, cy + 200]]); await touch("touchMove", [[1, cx - 180, cy + 200]]); await touch("touchMove", [[1, cx - 160, cy + 200]]);
      await hold(pg, 700); await touch("touchEnd", []);
      await want(pg, { atoms: 4, bonds: 2 });
      assert(await pg.evaluate("document.getElementById('d2-menu').hidden"), "a drag asks for no menu");
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1 });
    } finally { await t.ctx.close(); }
  });
  await step("tablet with touch and a pen: a messy scheme is selected and laid out by the button, with a finger and with a pen, and each press is undone", async () => {
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/scheme-row.json"), "utf8")).cases[0];
    const openMessy = async () => { await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold.request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 8, objects: 4 }); };       // (the page repaints on the next command)
    await openMessy();
    const messy = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await tool(pg, "all"); await want(pg, { selected: 16 });             // by tapping the select-all button
    await reveal(pg, '[data-testid="d2-scheme-row"]'); await pg.tap('[data-testid="d2-scheme-row"]'); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), gold.out.mzdraw);
    eq(await pg.evaluate("window.MZDRAW.save('svg')"), gold.out.svg);
    await shot(pg, "plan-13-scheme-row-touch");
    await tool(pg, "undo"); eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), messy);
    // a pen: the pointer of the pen presses the same button
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, '[data-testid="d2-scheme-row"]');
    const b = await pg.locator('[data-testid="d2-scheme-row"]').boundingBox(), px = b.x + b.width / 2, py = b.y + b.height / 2;
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: px, y: py, pointerType: "pen", button: "none", buttons: 0 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", x: px, y: py, pointerType: "pen", button: "left", buttons: 1, clickCount: 1 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: px, y: py, pointerType: "pen", button: "left", buttons: 0, clickCount: 1 });
    await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), gold.out.mzdraw);
    await tool(pg, "undo"); eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), messy);
  });

  await step("tablet with touch and a pen: the buttons align, distribute and the field turn arrange the drawing by a tap and by a pen, and each is undone", async () => {
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/arrange.json"), "utf8")).cases;
    const g = name => gold.find(c => c.name === name).out.mzdraw;
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold[0].request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 9, objects: 1 });
    const save = () => pg.evaluate("window.MZDRAW.save('mzdraw')"), start = await save();
    const BT = c => `[data-testid="d2-${c}"]`;
    await tool(pg, "all"); await want(pg, { selected: 17 });
    await reveal(pg, BT("align:top")); await pg.tap(BT("align:top")); await frames(pg);
    eq(await save(), g("whole drawing: align top"));
    await shot(pg, "cd-15-arrange-touch");
    await tool(pg, "undo"); eq(await save(), start);
    await tool(pg, "all");
    await reveal(pg, "#d2-rotate"); await pg.fill("#d2-rotate", "90"); await pg.press("#d2-rotate", "Enter"); await frames(pg);
    eq(await save(), g("whole drawing: turn by 90"));
    await tool(pg, "undo"); eq(await save(), start);
    // a pen presses the distribute button
    const cdp = await pg.context().newCDPSession(pg);
    await tool(pg, "all");
    await reveal(pg, BT("distribute:h"));
    const b = await pg.locator(BT("distribute:h")).boundingBox(), px = b.x + b.width / 2, py = b.y + b.height / 2;
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: px, y: py, pointerType: "pen", button: "none", buttons: 0 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", x: px, y: py, pointerType: "pen", button: "left", buttons: 1, clickCount: 1 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: px, y: py, pointerType: "pen", button: "left", buttons: 0, clickCount: 1 });
    await frames(pg);
    eq(await save(), g("whole drawing: distribute across"));
    await tool(pg, "undo"); eq(await save(), start);
  });

  await step("tablet with a pen and a finger: the field Scale by scales the drawing after a pen tap and after a finger tap on the field; the bytes of the command, each undone", async () => {
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/arrange.json"), "utf8")).cases;
    const want15 = gold.find(c => c.name === "whole drawing: scale by 1.5").out.mzdraw;
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold[0].request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 9, objects: 1 });
    const save = () => pg.evaluate("window.MZDRAW.save('mzdraw')"), start = await save();
    const cdp = await pg.context().newCDPSession(pg);
    // a pen taps the field (the pen first: a finger right after a pen is a resting palm), the factor is typed, Enter
    await reveal(pg, "#d2-scale");
    const b = await pg.locator("#d2-scale").boundingBox(), px = b.x + b.width / 2, py = b.y + b.height / 2;
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: px, y: py, pointerType: "pen", button: "none", buttons: 0 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", x: px, y: py, pointerType: "pen", button: "left", buttons: 1, clickCount: 1 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: px, y: py, pointerType: "pen", button: "left", buttons: 0, clickCount: 1 });
    await pg.fill("#d2-scale", "1.5"); await shot(pg, "arrange-scale-touch"); await pg.press("#d2-scale", "Enter"); await frames(pg);
    eq(await save(), want15);
    await tool(pg, "undo"); eq(await save(), start);
    // a finger taps the field
    await hold(pg, 800);
    await reveal(pg, "#d2-scale"); await pg.tap("#d2-scale"); await pg.fill("#d2-scale", "1.5"); await pg.press("#d2-scale", "Enter"); await frames(pg);
    eq(await save(), want15);
    await tool(pg, "undo"); eq(await save(), start);
    // a finger taps the field and one axis is typed
    await hold(pg, 800);
    await reveal(pg, "#d2-scale"); await pg.tap("#d2-scale"); await pg.fill("#d2-scale", "x:2"); await pg.press("#d2-scale", "Enter"); await frames(pg);
    eq(await save(), gold.find(c => c.name === "whole drawing: scale along x by 2").out.mzdraw);
    await tool(pg, "undo"); eq(await save(), start);
  });

  await step("tablet with a pen and a finger: a pen marquee selects the first acid, a finger tap on Turn others to selection turns the other acids to it; the bytes of the command, undone", async () => {
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/core-align.json"), "utf8")).cases[0];
    const save = () => pg.evaluate("window.MZDRAW.save('mzdraw')"), live = () => pg.innerText("#d2-live");
    const say = (key, what) => pg.evaluate(([k, w]) => /** @type {any} */ (window).I18N.t(k, { what: w }), [key, what]);
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold.request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 14 });
    const start = await save(), BT = '[data-testid="d2-core:align"]';
    // where the first acid is on the screen: the first primitive of the display list is the line of its first bond (two carbons)
    const box = async () => {
      const bb = await pg.locator("#d2-canvas").boundingBox(), sc = await pg.evaluate("Array.from(window.MZDRAW.scene()).slice(0, 5)"), a = JSON.parse(await save()).atoms;
      eq(sc[0], 1);
      const unit = Math.hypot(sc[3] - sc[1], sc[4] - sc[2]) / Math.hypot(a[1].x - a[0].x, a[1].y - a[0].y);
      const at = q => [bb.x + sc[1] + unit * (q.x - a[0].x), bb.y + sc[2] - unit * (q.y - a[0].y)];
      const pts = a.slice(0, 4).map(at), xs = pts.map(q => q[0]), ys = pts.map(q => q[1]), m = 0.45 * unit;
      return [[Math.min(...xs) - m, Math.min(...ys) - m], [Math.max(...xs) + m, Math.max(...ys) + m]];
    };
    const cdp = await pg.context().newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" && !down ? "none" : "left", buttons: down ? 1 : 0, clickCount: 1 });
    let down = false;
    const [p, q] = await box();
    await pen("mouseMoved", ...p); down = true; await pen("mousePressed", ...p);
    await pen("mouseMoved", (p[0] + q[0]) / 2, (p[1] + q[1]) / 2); await pen("mouseMoved", ...q);
    down = false; await pen("mouseReleased", ...q);
    await want(pg, { selected: 7 });
    await hold(pg, 800);                                                    // a finger right after a pen is a resting palm
    await reveal(pg, BT); await pg.tap(BT); await frames(pg);
    eq(await save(), gold.out.mzdraw); eq(await live(), await say("draw2.say.coreAligned", "2"));
    await shot(pg, "core-align-touch");
    await tool(pg, "undo"); eq(await save(), start);
  });

  await step("tablet with touch and a pen: the button Clean up cleans the drawing by a tap and by a pen, the bytes of the command clean, each undone", async () => {
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/clean-up.json"), "utf8")).cases.find(c => c.name === "page: a drawing out of shape, cleaned whole");
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold.request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 12 });
    const save = () => pg.evaluate("window.MZDRAW.save('mzdraw')"), start = await save(), BT = '[data-testid="d2-clean"]';
    await reveal(pg, BT); await pg.tap(BT); await frames(pg);
    eq(await save(), gold.out.mzdraw);
    await shot(pg, "arch-std-15-clean-up-touch");
    await tool(pg, "undo"); eq(await save(), start);
    // a pen presses the button
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, BT);
    const b = await pg.locator(BT).boundingBox(), px = b.x + b.width / 2, py = b.y + b.height / 2;
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: px, y: py, pointerType: "pen", button: "none", buttons: 0 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", x: px, y: py, pointerType: "pen", button: "left", buttons: 1, clickCount: 1 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: px, y: py, pointerType: "pen", button: "left", buttons: 0, clickCount: 1 });
    await frames(pg);
    eq(await save(), gold.out.mzdraw);
    await tool(pg, "undo"); eq(await save(), start);
  });

  await step("tablet with touch and a pen: on a reloaded page the button Arrange pathway lays the messy star out by a tap and by a pen; a cycle is refused with its text; each press is undone", async () => {
    const g = JSON.parse(readFileSync(path.join(root, "tests/data/log/pathway-page.json"), "utf8")).cases[0];
    const cyc = JSON.parse(readFileSync(path.join(root, "tests/data/log/pathway.json"), "utf8")).refused[0].request.import;
    const PT = '[data-testid="d2-pathway-tree"]';
    await pg.reload(); await until(pg, "document.documentElement.dataset.d2Ready === '1'");
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    const open = async text => { await pg.evaluate(t => /** @type {any} */ (window).MZDRAW.open(t), text); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); };
    const saved = what => pg.evaluate(`window.MZDRAW.save(${JSON.stringify(what)})`);
    await open(g.request.import); await want(pg, { atoms: 12 });
    const messy = await saved("mzdraw");
    await reveal(pg, PT); await pg.tap(PT); await frames(pg);
    eq(await saved("mzdraw"), g.out.mzdraw); eq(await saved("svg"), g.out.svg);
    eq(await pg.innerText("#d2-live"), "Pathway arranged: 4 structures, 3 arrows, no gap widened.");
    await shot(pg, "tp-06-messy-star-touch");
    await tool(pg, "undo"); eq(await saved("mzdraw"), messy);
    // a pen: the pointer of the pen presses the same button
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, PT);
    const b = await pg.locator(PT).boundingBox(), px = b.x + b.width / 2, py = b.y + b.height / 2;
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: px, y: py, pointerType: "pen", button: "none", buttons: 0 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", x: px, y: py, pointerType: "pen", button: "left", buttons: 1, clickCount: 1 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: px, y: py, pointerType: "pen", button: "left", buttons: 0, clickCount: 1 });
    await frames(pg);
    eq(await saved("mzdraw"), g.out.mzdraw);
    await tool(pg, "undo"); eq(await saved("mzdraw"), messy);
    // a cycle: the refusal in words, nothing moves
    await open(cyc); await want(pg, { atoms: 12 });
    const before = await saved("mzdraw");
    await reveal(pg, PT); await pg.tap(PT); await frames(pg);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('error.draw2.schemeCycle')"));
    eq(await saved("mzdraw"), before);
    await tool(pg, "clear");
  });

  await step("tablet with touch and a pen: a text with a subscript is placed by a tap and by a pen, as runs", async () => {
    await pg.reload(); await until(pg, "document.documentElement.dataset.d2Ready === '1'");
    await tool(pg, "clear"); await want(pg, { atoms: 0, objects: 0 });
    const saved = what => pg.evaluate(`window.MZDRAW.save(${JSON.stringify(what)})`);
    const objs = async () => JSON.parse(await saved("mzdraw")).objects || [];
    await reveal(pg, "#d2-text-tool"); await pg.fill("#d2-text-tool", "H_2O"); await pg.press("#d2-text-tool", "Enter");
    const b = await pg.locator("#d2-canvas").boundingBox();
    await pg.tap("#d2-canvas", { position: { x: b.width / 2, y: b.height / 3 } }); await want(pg, { objects: 1 });
    eq((await objs())[0].runs, [{ t: "H" }, { t: "2", sub: true }, { t: "O" }]);
    // a pen: the same text on another spot
    const cdp = await pg.context().newCDPSession(pg);
    const px = b.x + b.width / 2, py = b.y + 2 * b.height / 3;
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: px, y: py, pointerType: "pen", button: "none", buttons: 0 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", x: px, y: py, pointerType: "pen", button: "left", buttons: 1, clickCount: 1 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: px, y: py, pointerType: "pen", button: "left", buttons: 0, clickCount: 1 });
    await frames(pg); await want(pg, { objects: 2 });
    eq((await objs())[1].runs.length, 3);
    await shot(pg, "text-runs-touch");
    await tool(pg, "clear");
  });

  await step("tablet with touch and a pen: the button Label arrows writes the labels by a tap and by a pen, keeps the person's text, and each press is undone (tp-07)", async () => {
    const lg = JSON.parse(readFileSync(path.join(root, "tests/data/log/pathway-label.json"), "utf8")).cases[0];
    const PL = '[data-testid="d2-pathway-label"]';
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.evaluate(t => /** @type {any} */ (window).MZDRAW.open(t), lg.request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg);
    const before = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await reveal(pg, PL); await pg.tap(PL); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), lg.out.mzdraw); eq(await pg.evaluate("window.MZDRAW.save('svg')"), lg.out.svg);
    await shot(pg, "tp-07-labels-touch");
    await tool(pg, "undo"); eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), before);
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, PL);
    const b = await pg.locator(PL).boundingBox(), px = b.x + b.width / 2, py = b.y + b.height / 2;
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: px, y: py, pointerType: "pen", button: "none", buttons: 0 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", x: px, y: py, pointerType: "pen", button: "left", buttons: 1, clickCount: 1 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: px, y: py, pointerType: "pen", button: "left", buttons: 0, clickCount: 1 });
    penAt = await pg.evaluate("performance.now()");
    await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), lg.out.mzdraw);
    await tool(pg, "undo"); eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), before);
    await tool(pg, "clear");
  });

  await step("atom map by touch: tap the atom, tap the field, type, tap Set; the number is drawn and written to SMILES and RXN files", async () => {
    await palmOver(pg, penAt);                           // the step before ended with a pen: a finger within half a second of it is a palm
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:1"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    await tool(pg, "select"); await pg.touchscreen.tap(cx, cy); await want(pg, { selected: 1 });
    await tapPalette(pg, "data", true);                 // the field is in the Data palette, which the tablet preset keeps hidden
    if (!(await pg.evaluate("document.querySelector('#d2-data-more').open"))) await pg.locator("#d2-data-more summary").evaluate(el => el.click());
    await until(pg, "document.querySelector('#d2-data-more').open"); await frames(pg);

    // the palettes lay themselves out again after a toggle or a scroll: tap where the target has stopped moving (two frames apart, the same box)
    const tapOn = async sel => {
      await pg.locator(sel).scrollIntoViewIfNeeded();
      let b = null;
      for (let i = 0; i < 200; i++) {
        await frames(pg); const c = await pg.locator(sel).boundingBox();
        if (b && c && b.x === c.x && b.y === c.y && b.width === c.width && b.height === c.height) break;
        b = c;
      }
      await pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2);
    };
    await tapOn("#d2-map"); await pg.keyboard.type("4"); await tapOn("#d2-map-set");
    await until(pg, "document.querySelector('#d2-map-note').textContent === I18N.t('draw2.map.done', { n: 4 })");
    assert((await pg.evaluate("window.MZDRAW.save('mzdraw')")).includes('"map":4'), "the document keeps the map");
    assert((await pg.evaluate("window.MZDRAW.save('smiles')")).includes(":4]"), "SMILES carries the class");
    assert((await pg.evaluate("window.MZDRAW.save('svg')")).includes(">4</text>"), "the number is drawn");
    await pg.locator("#d2-canvas").scrollIntoViewIfNeeded(); await shot(pg, "atom-map");
    await tool(pg, "undo"); assert(!(await pg.evaluate("window.MZDRAW.save('mzdraw')")).includes('"map"'), "undo takes it away");
    // a number out of range is refused in words and changes nothing
    await tool(pg, "select"); await pg.touchscreen.tap(cx, cy); await want(pg, { selected: 1 });
    await pg.fill("#d2-map", "1000"); await tapOn("#d2-map-set");
    await until(pg, "document.querySelector('#d2-map-note').textContent === I18N.t('error.draw2.map')");
    assert(!(await pg.evaluate("window.MZDRAW.save('mzdraw')")).includes('"map"'), "refused");
  });

  await step("atom map by keyboard: focus an atom with Home, Tab to the field, type, Enter; display.maps turns the number off", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:1"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    await tool(pg, "select");
    await pg.locator("#d2-canvas").focus(); await pg.keyboard.press("Home"); await until(pg, "!!" + STATE + ".focus");
    await tapPalette(pg, "data", true);
    if (!(await pg.evaluate("document.querySelector('#d2-data-more').open"))) await pg.locator("#d2-data-more summary").evaluate(el => el.click());
    // a fraction is refused by the module in words (the page sends the raw text), nothing changes
    await pg.fill("#d2-map", "1.5"); await pg.locator("#d2-map").focus(); await pg.keyboard.press("Enter");
    await until(pg, "document.querySelector('#d2-map-note').textContent === I18N.t('error.draw2.map')");
    assert(!(await pg.evaluate("window.MZDRAW.save('mzdraw')")).includes('"map"'), "1.5 is no map");
    await pg.fill("#d2-map", ""); await pg.locator("#d2-map").focus(); await pg.keyboard.type("12"); await pg.keyboard.press("Enter");
    await until(pg, "document.querySelector('#d2-map-note').textContent === I18N.t('draw2.map.done', { n: 12 })");
    assert((await pg.evaluate("window.MZDRAW.save('molfile')")).includes("  0 12  0  0"), "the molfile atom line carries the number");
    assert((await pg.evaluate("window.MZDRAW.save('svg')")).includes(">12</text>"), "the number is drawn");
    await pg.evaluate("window.MZDRAW.set('display.maps=off')");
    assert(!(await pg.evaluate("window.MZDRAW.save('svg')")).includes(">12</text>"), "off: not drawn");
    assert((await pg.evaluate("window.MZDRAW.save('molfile')")).includes("  0 12  0  0"), "off: still written");
    // a format with no place for maps says so (the module counts, the page shows)
    eq(await pg.evaluate("window.MZDRAW.maps_lost('cdxml')"), 1); eq(await pg.evaluate("window.MZDRAW.maps_lost('molfile')"), 0);
    // saving as CDXML says what it cannot hold, under Save, by the keyboard path of the page (the file is still written)
    const [dl] = await Promise.all([pg.waitForEvent("download"), saveAs(pg, "#d2-ex-cdxml")]);
    eq(dl.suggestedFilename(), "drawing.cdxml");
    await until(pg, "document.querySelector('#d2-ex-note').textContent === I18N.t('draw2.export.mapsLost', { n: 1 })");
    await tapPalette(pg, "data", false);
  });

  await step("transformation by mouse and keyboard: parent, arrow and product are drawn, two atoms on each side are mapped by keyboard, trasf/1 is saved and opens again; an unmapped drawing is refused with its atoms", async () => {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")), key = k => pg.keyboard.press(k);
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:1"); await pg.mouse.click(cx - 288, cy); await want(pg, { atoms: 2, bonds: 1 });
    await tool(pg, "arrow"); await pg.mouse.click(cx - 223, cy); await want(pg, { objects: 1 });
    await tool(pg, "bond:1"); await pg.mouse.click(cx - 108, cy); await want(pg, { atoms: 4, bonds: 2 });
    // nothing is mapped yet: the save is refused and the message names the four atoms
    const ids = (await doc()).atoms.map(a => a.id).join(", ");
    await saveAs(pg, "#d2-ex-trasf");
    await until(pg, "document.querySelector('#d2-ex-note').textContent.length > 0");
    eq(await pg.innerText("#d2-ex-note"), await pg.evaluate(`I18N.t('error.draw2.trasfMap', { atoms: ${JSON.stringify(ids)} })`));
    // the keyboard walks to each atom; the end atom of the product becomes oxygen
    await tapPalette(pg, "data", true);
    if (!(await pg.evaluate("document.querySelector('#d2-data-more').open"))) await pg.locator("#d2-data-more summary").evaluate(el => el.click());
    const goto = async i => {
      const a = (await doc()).atoms, base = i >= 2 ? 2 : 0, dx = a[i].x - a[base].x, dy = a[i].y - a[base].y;
      await pg.locator("#d2-canvas").focus(); await key("Home"); if (base) await key("PageDown");
      if (i !== base) await key(Math.abs(dx) >= Math.abs(dy) ? (dx > 0 ? "ArrowRight" : "ArrowLeft") : (dy > 0 ? "ArrowUp" : "ArrowDown"));
    };
    await goto(3); await key("o");
    for (const [i, n] of [[0, 1], [1, 2], [2, 1], [3, 2]]) {
      await goto(i); await pg.fill("#d2-map", String(n)); await pg.locator("#d2-map").focus(); await key("Enter");
      await until(pg, `document.querySelector('#d2-map-note').textContent === I18N.t('draw2.map.done', { n: ${n} })`);
    }
    // Save by keyboard: focus the button, Enter
    await reveal(pg, "#d2-ex-trasf"); await pg.focus("#d2-ex-trasf");
    const [dl] = await Promise.all([pg.waitForEvent("download"), key("Enter")]);
    eq(dl.suggestedFilename(), "drawing.trasf.json");
    const file = readFileSync(await dl.path(), "utf8");
    eq(file, await pg.evaluate("window.MZDRAW.save('trasf')"));
    const lines = file.trim().split("\n"), rec = JSON.parse(lines[0]);
    eq([lines.length, rec.format, rec.delta, rec.map.length, rec.added.length, rec.centre.length], [3, "trasf/1", "+O-CH2", 2, 0, 1]);
    assert(lines.slice(1).every(l => JSON.parse(l).format === "mol/1"), "the two records beside it");
    await shot(pg, "trasf-mapped");
    // opened again: parent, arrow, product, the maps drawn
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.setInputFiles("#d2-file", { name: "drawing.trasf.json", mimeType: "application/json", buffer: Buffer.from(file) }); await want(pg, { atoms: 4, bonds: 2, objects: 1 });
    eq((await doc()).atoms.map(a => a.map || 0).join(","), "1,2,1,2");
    eq((await pg.evaluate("window.MZDRAW.save('trasf')")).split("\n")[0], lines[0]);       // the same record (the layout of an opened file is its own, so the coordinates may differ)
    // a record that is not a pair is refused in words
    await pg.setInputFiles("#d2-file", { name: "bad.json", mimeType: "application/json", buffer: Buffer.from(lines.slice(0, 2).join("\n") + "\n") });
    await until(pg, "document.querySelector('#d2-note').textContent.length > 0");
    eq(await pg.innerText("#d2-note"), await pg.evaluate("I18N.t('error.draw2.trasf')"));
    await tapPalette(pg, "data", false);
  });

  await step("transformation by touch: the maps are set by tapping atoms, the field and Set; trasf/1 is saved by tapping", async () => {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    const tap = (x, y) => pg.touchscreen.tap(x, y);       // the tablet: the Data palette, once shown, takes the right of the canvas (x 488 on, y 54 on), so the drawing stays left of it
    const tapOn = async sel => { await pg.locator(sel).scrollIntoViewIfNeeded(); const b = await pg.locator(sel).boundingBox(); await tap(b.x + b.width / 2, b.y + b.height / 2); };
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:1"); await tap(cx - 288, cy); await want(pg, { atoms: 2, bonds: 1 });
    await tool(pg, "arrow"); await tap(cx - 223, cy); await want(pg, { objects: 1 });
    await tool(pg, "bond:1"); await tap(cx - 108, cy); await want(pg, { atoms: 4, bonds: 2 });
    const at = async i => { const a = (await doc()).atoms, base = i >= 2 ? 2 : 0, px = base ? cx - 108 : cx - 288; return [px + (a[i].x - a[base].x) * 40, cy - (a[i].y - a[base].y) * 40]; };
    await tool(pg, "atom:O"); await tap(...await at(3)); await want(pg, { atoms: 4, bonds: 2 });         // the end atom of the product becomes oxygen
    await tapPalette(pg, "data", true);
    if (!(await pg.evaluate("document.querySelector('#d2-data-more').open"))) await pg.locator("#d2-data-more summary").evaluate(el => el.click());
    await tool(pg, "select");
    for (const [i, n] of [[0, 1], [1, 2], [2, 1], [3, 2]]) {
      const [x, y] = await at(i);
      await pg.locator("#d2-canvas").scrollIntoViewIfNeeded(); await tap(x, y); await want(pg, { selected: 1 });
      await pg.fill("#d2-map", String(n)); await tapOn("#d2-map-set");
      await until(pg, `document.querySelector('#d2-map-note').textContent === I18N.t('draw2.map.done', { n: ${n} })`);
    }
    eq((await doc()).atoms.map(a => a.map || 0).join(","), "1,2,1,2");
    await reveal(pg, "#d2-ex-trasf");
    const [dl] = await Promise.all([pg.waitForEvent("download"), tapOn("#d2-ex-trasf")]);
    const lines = readFileSync(await dl.path(), "utf8").trim().split("\n");
    eq([lines.length, JSON.parse(lines[0]).format, JSON.parse(lines[0]).delta], [3, "trasf/1", "+O-CH2"]);
    // the same button pressed with a pen gives the same record
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, "#d2-ex-trasf");
    const bb = await pg.locator("#d2-ex-trasf").boundingBox(), pen = { x: bb.x + bb.width / 2, y: bb.y + bb.height / 2, button: "left", clickCount: 1, pointerType: "pen" };
    const [dl2] = await Promise.all([pg.waitForEvent("download"), (async () => { await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", ...pen }); await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", ...pen }); })()]);
    eq(readFileSync(await dl2.path(), "utf8").trim().split("\n")[0], lines[0]);
    await shot(pg, "trasf-touch");
    await tapPalette(pg, "data", false);
  });

  await step("tablet with touch: a CDX file is opened by tapping Open", async () => {
    // a page of its own; the Open button of the file palette is on the page from the start
    const t = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    try {
      const tap = async sel => { const b = await t.pg.locator(sel).boundingBox(); await t.pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2); };
      const [fc] = await Promise.all([t.pg.waitForEvent("filechooser"), tap('[data-testid="d2-open"]')]);
      await fc.setFiles({ name: "dimethylamine.cdx", mimeType: "chemical/x-cdx", buffer: CDX }); await want(t.pg, { atoms: 3, bonds: 2 });
    } finally { await t.ctx.close(); }
  });

  await step("style palette: no row is wider than the palette: with Your own values open (by mouse, by keyboard, by a finger and by a pen) no side palette scrolls sideways, and a list brought into view leaves the names of the rows in view", async () => {
    const MORE = "#d2-style-more", SUMMARY = MORE + " > summary";
    // the side palettes whose content is wider than they are (each would scroll sideways)
    const sideways = p => p.evaluate(() => [...document.querySelectorAll(".pal.side > details")].filter(d => d.scrollWidth > d.clientWidth).map(d => /** @type {HTMLElement} */ (d.parentElement).dataset.pal));
    // the widest list of the palette brought into view: how far the palette went sideways to show it, and whether the list ends inside the palette
    const lens = p => p.evaluate(() => { const e = /** @type {HTMLElement} */ (document.getElementById("d2-style-display.lens")), d = /** @type {HTMLElement} */ (e.closest(".pal.side > details")); e.scrollIntoView({ block: "center" }); const r = e.getBoundingClientRect(), box = d.getBoundingClientRect(); return [d.scrollLeft, r.right <= box.left + d.clientLeft + d.clientWidth + 0.5 && r.width > 40]; });
    const open = p => until(p, `document.querySelector("${MORE}").open`), shut = p => until(p, `!document.querySelector("${MORE}").open`);
    const holds = async (p, how) => { eq(await sideways(p), [], how); eq(await lens(p), [0, true], how); };
    const mouse = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
    try {
      const p = mouse.pg;
      eq(await sideways(p), [], "as the page opens");
      await p.click(SUMMARY); await open(p); await holds(p, "mouse");
      await shotEl(p, '.pal.side[data-pal="style"]', "style-palette-no-sideways-scroll");
      await p.click(SUMMARY); await shut(p);
      await p.focus(SUMMARY); await p.keyboard.press("Enter"); await open(p); await holds(p, "keyboard");
    } finally { await mouse.ctx.close(); }
    const touch = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true });
    try {
      const p = touch.pg, mid = async () => { await p.locator(SUMMARY).scrollIntoViewIfNeeded(); const b = await p.locator(SUMMARY).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
      await p.touchscreen.tap(...await mid()); await open(p); await holds(p, "touch");
      await p.touchscreen.tap(...await mid()); await shut(p);
      const [x, y] = await mid(), cdp = await touch.ctx.newCDPSession(p);
      const pen = (type, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
      await pen("mouseMoved", 0); await pen("mousePressed", 1); await pen("mouseReleased", 0);
      await open(p); await holds(p, "pen");
    } finally { await touch.ctx.close(); }
  });
  await step("style: the pathway fields hold their defaults, are set by touch and by keyboard, and a value out of bounds is refused with its key", async () => {
    const t = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true });
    try {
      const f = k => `[id="d2-style-pathway.${k}"]`;
      const tap = async sel => { await t.pg.locator(sel).scrollIntoViewIfNeeded(); const b = await t.pg.locator(sel).boundingBox(); await t.pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2); };
      const style = async () => JSON.parse(await t.pg.evaluate("window.MZDRAW.style()")).style;
      await tap("#d2-style-more summary");
      eq([await t.pg.inputValue(f("col_gap")), await t.pg.inputValue(f("row_gap")), await t.pg.inputValue(f("max_angle")), await t.pg.inputValue(f("min_arrow"))], ["2.5", "1", "40", "1.2"]);
      // by touch: tap the field, enter the value
      await tap(f("col_gap")); await t.pg.fill(f("col_gap"), "3"); await t.pg.press(f("col_gap"), "Enter");
      await until(t.pg, "JSON.parse(window.MZDRAW.style()).style['pathway.col_gap'] === 3");
      // by keyboard: focus, type, Enter
      await t.pg.focus(f("max_angle")); await t.pg.fill(f("max_angle"), "30"); await t.pg.keyboard.press("Enter");
      await until(t.pg, "JSON.parse(window.MZDRAW.style()).style['pathway.max_angle'] === 30");
      // out of bounds: refused with its key, nothing changes
      await t.pg.fill(f("max_angle"), "95"); await t.pg.keyboard.press("Enter");
      await until(t.pg, "document.querySelector('[id=\"d2-style-pathway.max_angle\"]').getAttribute('aria-invalid') === 'true'");
      eq(await t.pg.innerText("#d2-style-note"), await t.pg.evaluate("I18N.t('error.draw2.styleValue')"));
      eq((await style())["pathway.max_angle"], 30);
      // the labels and the unit come from the language file
      eq(await t.pg.evaluate("I18N.t('draw2.style.unit.deg')"), "degrees");
    } finally { await t.ctx.close(); }
  });

  await step("tablet with touch: the PFAS scale and level 2c of the annotation, set by tapping", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:down"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    const tapOn = async sel => { const b = await pg.locator(sel).boundingBox(); await pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2); };
    await tapPalette(pg, "annotation", true);
    if (!(await pg.evaluate("document.querySelector('#d2-ann-more').open"))) { await pg.locator("#d2-ann-more summary").scrollIntoViewIfNeeded(); await tapOn("#d2-ann-more summary"); }
    const af = "#d2-ann fieldset:nth-of-type(1)";
    await pg.selectOption(`${af} .d2-annf:nth-of-type(1) select`, "charbonnet-2022");   // the native picker of a select is the system's: the choice is made on the element
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-ann fieldset:nth-of-type(1) .d2-annf:nth-of-type(2) select option')].map(o => o.value)"), ["", "1a", "1b", "2a", "2b", "2c", "3a", "3b", "3c", "3d", "4", "5a", "5b"]);
    await pg.selectOption(`${af} .d2-annf:nth-of-type(2) select`, "2c");
    await pg.locator(`${af} button`).scrollIntoViewIfNeeded(); await tapOn(`${af} button`);
    await until(pg, "document.querySelector('#d2-ann-note').textContent === I18N.t('draw2.ann.done', { level: '2c' })");
    eq(await pg.evaluate("(a => a.scale + '/' + a.level)(JSON.parse(window.MZDRAW.state()).outline[0].ann)"), "charbonnet-2022/2c");
    assert((await pg.innerText("#d2-outline li:nth-of-type(1)")).endsWith(await pg.evaluate("I18N.t('draw2.outline.level', { level: '2c' })")), "the outline says the level");
    await shot(pg, "annotation-scale");
    await tapPalette(pg, "annotation", false);
  });

  await step("PDF out by touch: the same file, downloaded with a tap and opened again", async () => {
    const pdf = await pdfRoundTrip(pg, async () => { await reveal(pg, "#d2-ex-pdf"); const b = await pg.locator("#d2-ex-pdf").boundingBox(); await pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2); });
    eq(pdf.subarray(0, 5).toString("latin1"), "%PDF-");
  });

  await step("PDF out by pen: the button pressed with a pen gives the same file", async () => {
    const cdp = await pg.context().newCDPSession(pg);
    const pdf = await pdfRoundTrip(pg, async () => {
      await reveal(pg, "#d2-ex-pdf");
      const b = await pg.locator("#d2-ex-pdf").boundingBox(), at = { x: b.x + b.width / 2, y: b.y + b.height / 2, button: "left", clickCount: 1, pointerType: "pen" };
      await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", ...at }); await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", ...at });
    });
    eq(pdf.subarray(0, 5).toString("latin1"), "%PDF-");
  });

  await step("scheme orient by touch and by pen: a tap and a pen press on the button turn the structure after the arrow onto the one before it, each one undo step", async () => {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    const sel = '[data-testid="d2-scheme-orient"]';
    const load = async deg => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 });
      await pg.evaluate(`(() => { const d = new DataTransfer(); d.setData('text/plain', ${JSON.stringify(orientScheme(deg))}); document.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); })()`);
      await want(pg, { atoms: 14, objects: 1 });
    };
    const off = async () => { const d = await doc(), ids = d.atoms.map(a => a.id).sort((a, b) => a - b); return Math.abs((bondAngle(d, ids[7], ids[13]) - bondAngle(d, ids[0], ids[6]) + 540) % 360 - 180); };
    await load(70); assert(await off() > 30, "drawn turned");
    await reveal(pg, sel); const b = await pg.locator(sel).boundingBox();
    await pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2);
    await until(pg, "document.querySelector('#d2-live').textContent.length > 0");
    assert(await off() < 0.1, `a tap orients it (off by ${await off()})`);
    await tool(pg, "undo"); assert(await off() > 30, "one undo step");
    await load(130);
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, sel); const c = await pg.locator(sel).boundingBox();
    const at = { x: c.x + c.width / 2, y: c.y + c.height / 2, button: "left", clickCount: 1, pointerType: "pen" };
    await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", ...at }); await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", ...at });
    assert(await off() < 0.1, `a pen orients it (off by ${await off()})`);
    await tool(pg, "fit"); await shot(pg, "plan-14-scheme-orient-touch");
  });

  await step("drawing checks by touch: a tap on the line selects the atom and bond it is about", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0, std: 0 });
    await tool(pg, "bond:1"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    await tool(pg, "bond:up"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 3, bonds: 2, std: 1 });
    await tapPalette(pg, "check", true);
    if (!(await pg.evaluate("document.querySelector('#d2-std').open"))) await pg.locator("#d2-std summary").tap();
    await pg.locator("#d2-std-list button").tap();
    await want(pg, { selected: 2 });
    await shotEl(pg, "#d2-std-panel", "std-tablet");
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.std.selected', { n: 2 })"));
    assert(await pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), "the panel does not scroll the page sideways");
    await tapPalette(pg, "check", false);
  });

  await step("tablet with touch: a group label on the left of its bond is written reversed", async () => {
    const drawn = () => pg.evaluate("Array.from(window.MZDRAW.strings())");
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await tool(pg, "bond:1"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    await fillIn(pg, "#d2-label", "CO2H"); await pg.press("#d2-label", "Enter"); await want(pg, { tool: "label:CO2H" });
    await pg.touchscreen.tap(cx, cy);
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).atoms.map(a => a.lab || ""), ["CO2H", ""]);
    eq((await drawn()).filter(t => ["HO", "2", "C", "CO", "H"].includes(t)), ["HO", "2", "C"]);
    await shot(pg, "label-reversal-touch");
  });

  await step("two fingers pan and zoom without drawing; a long press selects; a cancelled touch commits nothing; a pen draws and its eraser end erases", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([id, x, y]) => ({ id, x, y })) });
    const doc = () => pg.evaluate("window.MZDRAW.save('mzdraw')");
    // the width of the first line of the display list grows with the zoom: it tells that the view changed
    const firstX = () => pg.evaluate("window.MZDRAW.scene()[1]");
    await tool(pg, "clear"); await tool(pg, "fit"); await tool(pg, "ring:6a"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 6, bonds: 6 });
    await tool(pg, "bond:1");
    const before = await doc(), x0 = await firstX();
    // spread two fingers, then move them together, then lift: the view changed, the drawing did not
    await touch("touchStart", [[1, cx - 60, cy + 150]]);
    await touch("touchStart", [[1, cx - 60, cy + 150], [2, cx + 60, cy + 150]]);
    await touch("touchMove", [[1, cx - 120, cy + 150], [2, cx + 120, cy + 150]]);
    await touch("touchMove", [[1, cx - 100, cy + 190], [2, cx + 140, cy + 190]]);
    await touch("touchEnd", [[1, cx - 100, cy + 190]]);
    await touch("touchMove", [[1, cx - 20, cy + 100]]);
    await touch("touchEnd", []);
    eq(await doc(), before);
    assert((await firstX()) !== x0, "the view moved");
    eq((await state(pg)).atoms, 6);
    // a finger held still for 700 ms on an atom selects it instead of sprouting a bond
    await tool(pg, "fit");
    const atom = await pg.evaluate("(() => { const d = window.MZDRAW.scene(); return [d[1], d[2]]; })()");       // the first line starts at an atom
    const box = await pg.locator("#d2-canvas").boundingBox();
    const [ax, ay] = [box.x + atom[0], box.y + atom[1]];
    await touch("touchStart", [[1, ax, ay]]);
    await hold(pg);
    await touch("touchEnd", []);
    await want(pg, { selected: 1, atoms: 6, bonds: 6 });
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.selected')"));
    // a drag taken away by the system commits nothing
    await touch("touchStart", [[1, ax, ay]]);
    await touch("touchMove", [[1, ax + 40, ay - 60]]);
    await touch("touchCancel", []);
    eq(await doc(), before);
    // a quick tap still draws
    await touch("touchStart", [[1, ax, ay]]); await touch("touchEnd", []);
    await want(pg, { atoms: 7, bonds: 7 });
    // the pen: its tip draws with the tool, its eraser end (button 5, buttons 32) erases, and the tool comes back
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    await pen("mouseMoved", ax, ay); await pen("mousePressed", ax, ay); await pen("mouseReleased", ax, ay);
    await want(pg, { atoms: 8, bonds: 8 });
    // (the browser's test protocol cannot press button 5, so the eraser end is sent as pointer events built in the page)
    await pg.evaluate(`(() => { const c = document.querySelector("#d2-canvas"), r = c.getBoundingClientRect();
      for (const [type, buttons] of [["pointerdown", 32], ["pointerup", 0]])
        c.dispatchEvent(new PointerEvent(type, { pointerType: "pen", pointerId: 77, button: 5, buttons, clientX: ${ax}, clientY: ${ay}, bubbles: true, cancelable: true })); })()`);
    // the erased atom had its two ring bonds and the two bonds sprouted above: 8 atoms and 8 bonds become 7 and 4
    await want(pg, { atoms: 7, bonds: 4, tool: "bond:1" });
    await shot(pg, "touch");
  });
  await step("tablet 768x1024: handles of 44 px; palettes dragged by a finger and by a pen, docked and floating; the menu by tapping; reset", async () => {
    const cdp = await ctx.newCDPSession(pg);
    await tool(pg, "clear"); await frames(pg);
    const home = await rects(pg);
    eq(Object.entries(home).filter(([, r]) => r).map(([id]) => id).sort(), ["edit", "file", "history", "tools", "view"]);
    eq(await pg.evaluate("[...document.querySelectorAll('.grip')].filter(g => g.offsetParent && Math.min(g.offsetWidth, g.offsetHeight) < 44).map(g => g.dataset.testid)"), []);
    await tidy(pg, 768, 1024);
    // the kept kinds are in view here too, 44 px each, and a finger runs them
    const KEPT = ["select", "erase", "bond:2", "ring:6", "ring:5", "atom:C", "atom:N", "atom:O", "plus", "head-bonds", "head-rings", "head-atoms", "head-charges", "head-objects", "head-text"];
    eq(await pg.evaluate(k => k.filter(c => { const b = document.querySelector(`[data-testid="d2-${c}"]`); return !b || !b.offsetParent || Math.min(b.offsetWidth, b.offsetHeight) < 44; }), KEPT), []);
    for (const [c, tl] of [["ring:6", "ring:6"], ["bond:2", "bond:2"], ["plus", "plus"], ["head-bonds", "bond:1"], ["head-rings", "ring:6a"]]) {
      const b = await pg.locator(`[data-testid="d2-${c}"]`).boundingBox();
      await pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2); await want(pg, { tool: tl });
    }
    await tool(pg, "select");
    await tool(pg, "ring:6a"); await pg.mouse.click(cx, cy + 100); await want(pg, { atoms: 6 });
    await shot(pg, "palettes-tablet");
    await setTheme(pg, "dark"); await shot(pg, "palettes-tablet-dark"); await setTheme(pg, "light");
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    // the menu by tapping: a side palette hidden on a tablet is shown, and hidden again
    await pg.tap('[data-testid="d2-palettes"]'); await pg.tap('[data-testid="d2-menu-hidden-check"]'); await frames(pg);
    assert((await rects(pg)).check, "a side palette shown from the menu");
    // the boxes of the menu are 44 px on a touch screen
    eq(await pg.evaluate("[...document.querySelectorAll('.menu input')].filter(i => Math.min(i.offsetWidth, i.offsetHeight) < 44).length"), 0);
    await shot(pg, "palettes-tablet-menu");
    await pg.tap('[data-testid="d2-palettes"]'); await pg.mouse.move(1, 1); await frames(pg);       // the menu closed: the palette shown is not covered
    await shot(pg, "palettes-tablet-side");
    await pg.tap('[data-testid="d2-palettes"]'); await frames(pg);
    await pg.tap('[data-testid="d2-menu-hidden-check"]'); await frames(pg);
    eq((await rects(pg)).check, null);
    await pg.tap('[data-testid="d2-palettes"]'); eq(await pg.getAttribute('[data-testid="d2-palettes"]', "aria-expanded"), "false");
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const finger = async (id, x, y) => {
      const [gx, gy] = await margin(pg, `[data-testid="d2-grip-${id}"]`);
      await touch("touchStart", [[gx, gy]]);
      for (let i = 1; i <= 6; i++) await touch("touchMove", [[gx + (x - gx) * i / 6, gy + (y - gy) * i / 6]]);
      await touch("touchEnd", []); await frames(pg);
    };
    const pen = async (id, x, y) => {
      const [gx, gy] = await margin(pg, `[data-testid="d2-grip-${id}"]`), send = (type, px, py, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x: px, y: py, pointerType: "pen", button: "left", buttons, clickCount: 1 });
      await send("mouseMoved", gx, gy, 0); await send("mousePressed", gx, gy, 1);
      for (let i = 1; i <= 6; i++) await send("mouseMoved", gx + (x - gx) * i / 6, gy + (y - gy) * i / 6, 1);
      await send("mouseReleased", x, y, 0); await frames(pg);
    };
    await finger("edit", 384, 500);
    await finger("view", 384, 1023);
    await pen("history", 767, 400);
    const r = await rects(pg);
    eq([r.edit.dock, r.view.dock, r.view.orient, r.view.y + r.view.h, r.history.dock, r.history.orient, r.history.x + r.history.w], ["float", "bottom", "h", 1024, "right", "v", 768]);
    await tidy(pg, 768, 1024);
    await shot(pg, "palettes-tablet-moved");
    // a tap on the canvas still draws: the palettes take nothing from it
    await tool(pg, "bond:1"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    // (after a synthetic touch drag, on a palette or on the canvas alike, the test protocol drops the click of the next tap: the
    // reset is clicked)
    await pg.click('[data-testid="d2-palettes"]'); await pg.click('[data-testid="d2-menu-reset"]'); await frames(pg);
    eq(await rects(pg), home);
  });
  await step("stereo guard by touch and pen: a tap on the mirror button, a finger drag and a pen drag of one neighbour across the others say where the configuration changed", async () => {
    const say = what => pg.evaluate(`I18N.t('draw2.say.stereoChanged', { what: ${JSON.stringify(String(what))} })`);
    const shown = () => pg.evaluate("document.querySelector('#d2-status .d2-notice')?.textContent.trim() || ''");
    const tapOn = async sel => { await reveal(pg, sel); await pg.locator(sel).scrollIntoViewIfNeeded(); const b = await pg.locator(sel).boundingBox(); await pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2); };
    const g = await chiral(pg, cx, cy, (x, y) => pg.touchscreen.tap(x, y)), was = await g.smiles();
    await tool(pg, "select"); await pg.keyboard.press("Control+a");
    await tapOn('[data-testid="d2-flip-h"]');
    eq(await shown(), await say(g.centre)); assert((await g.smiles()) !== was, "the mirror image");
    await tapOn('[data-testid="d2-undo"]'); eq(await shown(), ""); eq(await g.smiles(), was);
    // a finger drags the C neighbour to the other side of the centre
    const cdp = await pg.context().newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    await tool(pg, "select"); await pg.touchscreen.tap(cx + 250, cy + 250);
    const from = await g.px(g.c), at = await g.px(g.centre), to = i => [from[0] + 2 * (at[0] - from[0]) * i / 8, from[1] + 2 * (at[1] - from[1]) * i / 8];
    await touch("touchStart", [from]); for (let i = 1; i <= 8; i++) await touch("touchMove", [to(i)]);
    eq(await shown(), "", "nothing is said while the finger is down");
    await touch("touchEnd", []);
    assert((await g.smiles()) !== was, "the finger drag changed the configuration"); eq(await shown(), await say(g.centre));
    // (after a synthetic touch drag the test protocol drops the click of the next tap: the next presses are clicks)
    await tool(pg, "undo"); eq(await g.smiles(), was);
    // the pen does the same
    await pg.mouse.click(cx + 250, cy + 250);
    const pen = (type, x, y, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: "left", buttons, clickCount: 1 });
    await pen("mouseMoved", ...from, 0); await pen("mousePressed", ...from, 1);
    for (let i = 1; i <= 8; i++) await pen("mouseMoved", ...to(i), 1);
    eq(await shown(), "", "nothing is said while the pen is down");
    await pen("mouseReleased", ...to(8), 0);
    assert((await g.smiles()) !== was, "the pen drag changed the configuration"); eq(await shown(), await say(g.centre));
    // (last step of this context: the tap that follows a synthetic drag is dropped, so nothing that needs a tap comes after it)
  });
  await ctx.close();
  // The context menu of the canvas (web/context.js paints what Editor::context_menu builds; Rust decides every item)
  const ring = async (pg, cx, cy) => { await tool(pg, "clear"); await tool(pg, "ring:6a"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 6, bonds: 6 }); await tool(pg, "select"); };
  /** the pixel of the first line of the display list (it starts at an atom) and its middle (the bond) */
  const firstLine = async pg => {
    const d = await pg.evaluate("window.MZDRAW.scene().slice(0, 5)"), b = await pg.locator("#d2-canvas").boundingBox();
    return { atom: [b.x + d[1], b.y + d[2]], end: [b.x + d[3], b.y + d[4]], bond: [b.x + (d[1] + d[3]) / 2, b.y + (d[2] + d[4]) / 2] };
  };
  /** the pixel of a stereocentre of the drawing and of an atom that is none: every end of a line of the display list is asked for its
   * menu (a right-click, then Escape); the centre is the atom whose menu has the group Stereo group */
  const centreAndOther = async pg => {
    const d = await pg.evaluate("window.MZDRAW.scene()"), b = await pg.locator("#d2-canvas").boundingBox(), ends = [];
    for (let i = 0; i < d.length;) {
      const op = d[i];
      if (op === 1) { ends.push([b.x + d[i + 1], b.y + d[i + 2]], [b.x + d[i + 3], b.y + d[i + 4]]); i += 7; }
      else i += op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5;
    }
    let centre = null, other = null;
    for (const p of ends) {
      if (centre && other) break;
      await pg.mouse.click(...p, { button: "right" }); await shown(pg);
      const m = await menuNow(pg);
      if (m.target === "atom" && m.ids.includes("atom.stg")) centre = centre || p;
      else if (m.target === "atom") other = other || p;
      await pg.keyboard.press("Escape"); await shown(pg, false);
    }
    assert(centre && other, "a centre and another atom are found");
    return { centre, other };
  };
  /** the pixel of the right-most end of a line of the display list, an atom on the right of the drawing: a menu opened there leaves the structure in view */
  const rightmost = async pg => {
    const d = await pg.evaluate("window.MZDRAW.scene()"), b = await pg.locator("#d2-canvas").boundingBox(); let best = null;
    for (let i = 0; i < d.length;) {
      const op = d[i];
      if (op === 1) { for (const [x, y] of [[d[i + 1], d[i + 2]], [d[i + 3], d[i + 4]]]) if (!best || x > best[0]) best = [x, y]; i += 7; }
      else i += op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5;
    }
    return [b.x + best[0], b.y + best[1]];
  };
  const doc = () => pg.evaluate("window.MZDRAW.save('mzdraw')");
  const menuNow = pg => pg.evaluate(`(() => { const m = document.getElementById("d2-menu"); return m.hidden ? null : { target: m.dataset.target, kind: m.dataset.kind,
    ids: [...m.querySelectorAll("button[data-id]")].map(b => b.dataset.id), active: document.activeElement.dataset.id || document.activeElement.className }; })()`);
  const shown = (pg, on = true) => until(pg, `document.getElementById("d2-menu").hidden === ${!on}`);
  const item = id => `[data-testid="d2-ctx-${id}"]`;
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, permissions: ["clipboard-read", "clipboard-write"] }));
  await step("context menu, mouse: each target has its menu, the items run as one undo step, the keys are shown, the menu closes on any change and a stale one is refused", async () => {
    const live = () => pg.innerText("#d2-live");
    // an empty spot of the canvas, 60 px inside its left edge (the palettes at the sides take as much as they need, so it is not cx - 450)
    const box = await pg.locator("#d2-canvas").boundingBox(), empty = [box.x + 60, cy - 300];
    const open = async (x, y, target) => { await pg.mouse.click(x, y, { button: "right" }); await shown(pg); eq((await menuNow(pg)).target, target); };
    // the menu of the browser never opens on the canvas (the event is cancelled) and the page opens nothing for it: the module decides
    const cancelled = sel => pg.evaluate(`(() => { const e = new MouseEvent("contextmenu", { cancelable: true, bubbles: true }); document.querySelector(${JSON.stringify(sel)}).dispatchEvent(e); return e.defaultPrevented; })()`);
    eq(await cancelled("#d2-canvas"), true); await shown(pg, false);
    await ring(pg, cx, cy);
    await tool(pg, "arrow"); await pg.mouse.click(cx + 250, cy + 100); await want(pg, { objects: 1 }); await tool(pg, "select");
    const { atom, bond } = await firstLine(pg), before = await doc();
    // an atom: its element is changed from the group, one undo step; the keys of the module are shown; it asks the page for its fields
    await open(...atom, "atom");
    eq((await menuNow(pg)).ids.slice(0, 9), ["atom.element", "atom.el.C", "atom.el.N", "atom.el.O", "atom.el.S", "atom.el.P", "atom.el.F", "atom.el.Cl", "atom.el.Br"]);
    eq(await pg.innerText(`${item("edit.copy")} .k`), "Ctrl+C"); eq(await pg.innerText(`${item("atom.el.Cl")} .k`), "Shift+C");
    eq(await pg.getAttribute(item("atom.el.C"), "aria-checked"), "true");
    assert(!(await pg.isVisible(item("atom.el.N"))), "the group is folded");
    eq(await cancelled("#d2-menu .ctx button"), true);                   // no menu of the browser on ours either
    await pg.click(item("atom.element")); await pg.click(item("atom.el.N")); await shown(pg, false);
    assert((await doc()) !== before, "the element changed"); eq(await pg.evaluate("document.activeElement.id"), "d2-canvas");
    // it is the atom that was clicked that changed, and only that one: another atom gets its own element from its own menu
    const els = async () => JSON.parse(await doc()).atoms.map(a => a.el).join("");
    const changed = (await els()).indexOf("N"); assert(changed >= 0 && (await els()).split("N").length === 2, "one atom is nitrogen: " + (await els()));
    const other = (await firstLine(pg)).end;
    await open(...other, "atom"); await pg.click(item("atom.element")); await pg.click(item("atom.el.O")); await shown(pg, false);
    const now = await els(); eq([now.indexOf("N"), now.split("O").length - 1], [changed, 1]); assert(now.indexOf("O") !== changed, "another atom: " + now);
    await pg.keyboard.press("Control+z"); await pg.keyboard.press("Control+z"); eq(await doc(), before);
    await open(...atom, "atom"); await pg.click(item("atom.label")); await shown(pg, false);
    eq(await pg.evaluate("document.activeElement.id"), "d2-label");
    await pg.focus("#d2-canvas");
    // a bond: its order and its wedge; the item that is already the state is checked
    await open(...bond, "bond");
    eq((await menuNow(pg)).ids, ["bond.o.1", "bond.o.2", "bond.o.3", "bond.s.up", "bond.s.down", "bond.s.wavy", "bond.reverse", "bond.pos", "bond.pos.auto", "bond.pos.c", "bond.pos.l", "bond.pos.r", "bond.k", "bond.k.solid", "bond.k.dash", "bond.k.bdash", "bond.k.hash", "bond.k.bold", "bond.k.dative", "bond.k.hbond", "edit.colour", "colour.auto", "colour.black", "colour.red", "colour.orange", "colour.yellow", "colour.green", "colour.teal", "colour.blue", "colour.purple", "colour.magenta", "colour.brown", "colour.grey", "colour.custom", "hot.add", "hot.fuseBenzene", "hot.fuse.6", "hot.fuse.5", "hot.fuse.3", "hot.fuse.4", "hot.fuse.7", "hot.fuse.8", "hot.repeat", "bond.delete"]);   // the group Colour of colour-selection is folded in the menu and listed here with its children; then the group Grow of the hover-key commands (fused rings) and Repeat
    // an item that is not offered is not on the keyboard walk
    await pg.focus("#d2-menu .ctx"); const walk = [];
    for (let i = 0; i < 12; i++) { await pg.keyboard.press("ArrowDown"); walk.push((await menuNow(pg)).active); }
    assert(!walk.includes("bond.reverse") && walk.includes("bond.delete") && walk.includes("bond.o.1"), "the walk skips the disabled item: " + walk);
    eq(await pg.getAttribute(item("bond.reverse"), "aria-disabled"), "true");
    await pg.click(item("bond.s.up")); await shown(pg, false);
    assert((await doc()) !== before, "the wedge was set");
    await open(...bond, "bond"); eq(await pg.getAttribute(item("bond.s.up"), "aria-checked"), "true"); eq(await pg.getAttribute(item("bond.reverse"), "aria-disabled"), null, "a marked bond can be reversed");
    await pg.keyboard.press("Escape"); await pg.keyboard.press("Control+z"); eq(await doc(), before);
    // an object: edit asks for the text field; delete is one undo step
    await open(cx + 250, cy + 100, "object"); eq((await menuNow(pg)).ids, ["obj.edit", "pathway.anchor", "pathway.free", "edit.colour", "colour.auto", "colour.black", "colour.red", "colour.orange", "colour.yellow", "colour.green", "colour.teal", "colour.blue", "colour.purple", "colour.magenta", "colour.brown", "colour.grey", "colour.custom", "edit.delete"]);
    await pg.click(item("edit.delete")); await want(pg, { objects: 0 }); await pg.keyboard.press("Control+z"); await want(pg, { objects: 1 });
    // a selection: a click inside it keeps it; rotate is one undo step; copy as SMILES reaches the clipboard of the system
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await want(pg, { selected: 13 });
    await open(...atom, "selection"); eq((await state(pg)).selected, 13);
    const ids = (await menuNow(pg)).ids;
    for (const id of ["edit.cut", "edit.copy", "edit.paste", "edit.duplicate", "sel.rotate.l", "sel.flip.h", "edit.delete", "sel.copyas.molfile", "sel.copyas.smiles", "sel.copyas.svg", "sel.copyas.png"]) assert(ids.includes(id), id);
    await pg.click(item("sel.rotate.l")); assert((await doc()) !== before, "rotated"); await pg.keyboard.press("Control+z"); eq(await doc(), before);
    await open(...atom, "selection"); await pg.click(item("sel.copyas")); await pg.click(item("sel.copyas.smiles")); await shown(pg, false);
    await until(pg, "document.getElementById('d2-live').textContent.startsWith('Copied')");
    assert((await pg.evaluate("navigator.clipboard.readText()")).length > 3, "the SMILES is on the clipboard");
    // the menu closes when the module says it no longer describes the state: here the keys of the canvas change the selection, the
    // clipboard and the drawing while the menu is open (the focus is put back on the canvas by hand: the menu would keep it)
    const closesOn = async (target, keys, prepare = async () => { }) => {
      await pg.keyboard.press("Escape"); await pg.focus("#d2-canvas"); await prepare();
      await open(...atom, target); await pg.focus("#d2-canvas"); await pg.keyboard.press(keys); await shown(pg, false);
    };
    await closesOn("atom", "Control+a"); await want(pg, { selected: 13 });                  // the selection changed
    await closesOn("selection", "Control+c", async () => { await pg.keyboard.press("Control+a"); });       // the clipboard changed
    await pg.keyboard.press("Escape");
    const steps0 = await doc();
    await closesOn("atom", "Control+z"); assert((await doc()) !== steps0, "the drawing changed"); // the drawing changed
    await pg.keyboard.press("Control+Shift+z"); eq(await doc(), steps0);
    // a right-button drag pans the view and opens no menu; a click in place does
    await pg.keyboard.press("Escape"); await pg.focus("#d2-canvas");
    const where = (await firstLine(pg)).atom;
    // (the drag starts inside the canvas, 60 px from its left edge: the palettes at the sides take as much as they need)
    const [px, py] = empty;
    await pg.mouse.move(px, py); await pg.mouse.down({ button: "right" }); await pg.mouse.move(px + 60, py + 20, { steps: 5 }); await pg.mouse.up({ button: "right" });
    await shown(pg, false);
    const moved = (await firstLine(pg)).atom; eq([moved[0] - where[0], moved[1] - where[1]], [60, 20]);
    await pg.mouse.move(px + 60, py + 20); await pg.mouse.down({ button: "middle" }); await pg.mouse.move(px + 90, py + 20, { steps: 3 }); await pg.mouse.up({ button: "middle" });
    await shown(pg, false); eq((await firstLine(pg)).atom[0] - moved[0], 30);
    await pg.keyboard.press("Control+a"); await pg.keyboard.press("Escape");
    // an empty spot: the canvas menu; the menu closes on any change (here the wheel) and a stale one is refused
    await open(...empty, "canvas"); eq((await state(pg)).selected, 0);
    await pg.mouse.move(cx, cy); await pg.mouse.wheel(0, -120); await shown(pg, false);
    const atom2 = (await firstLine(pg)).atom;                           // the wheel moved the view
    await open(...atom2, "atom");
    await pg.evaluate("window.MZDRAW.command('undo')");                // a change the page does not see: the module still knows
    const after = await doc();
    await pg.click(item("atom.chg.plus")); await shown(pg, false);
    eq(await doc(), after); eq(await live(), await pg.evaluate("I18N.err({ error_key: 'error.draw2.contextStale', params: {} }).message"));
    await pg.keyboard.press("Control+Shift+z");
    // Clear all, then the empty document: no export item, a notice in words instead
    await open(...empty, "canvas"); await pg.click(item("canvas.clear")); await want(pg, { atoms: 0, objects: 0 });
    await open(...empty, "canvas");
    assert(!(await menuNow(pg)).ids.includes("canvas.save"), "no export on an empty canvas");
    eq(await pg.innerText("#d2-menu .note"), await pg.evaluate("I18N.t('draw2.ctx.empty')"));
    eq(await pg.getAttribute(item("canvas.clear"), "aria-disabled"), "true");
    await pg.keyboard.press("Escape");
    await ring(pg, cx, cy);
    await open(...empty, "canvas"); eq((await menuNow(pg)).ids.includes("canvas.save"), true);
    await shot(pg, "context-menu-light");
    await pg.keyboard.press("Escape");
  });

  await step("context menu, the secondary click of a Mac: Control with the main button, then the menu event of the system, opens the menu and uses no tool; without Control, with a finger, with a pen and from the keyboard that event opens nothing of its own", async () => {
    // a Mac sends Control + click as a press of the main button with Control held and then asks for its menu (`contextmenu`); this
    // machine sends no such event for that press, so the step sends it between the press and the release, as a Mac does
    const asks = (x, y, more = {}) => pg.evaluate(`document.getElementById("d2-canvas").dispatchEvent(new PointerEvent("contextmenu", ${JSON.stringify({ clientX: x, clientY: y, cancelable: true, bubbles: true, ...more })}))`);
    const { atom } = await firstLine(pg);
    for (const name of ["atom:N", "select"]) {
      await tool(pg, name); const before = await doc();
      await pg.keyboard.down("Control"); await pg.mouse.move(...atom); await pg.mouse.down();
      eq(await asks(...atom, { ctrlKey: true }), false);                 // cancelled: no menu of the browser
      await shown(pg); eq((await menuNow(pg)).target, "atom");
      await pg.mouse.up(); await pg.keyboard.up("Control");
      await shown(pg); eq(await doc(), before);                          // the release used no tool and left the menu open
      await pg.keyboard.press("Escape"); await shown(pg, false);
    }
    // without Control the press is a press: the event of the system opens nothing and the tool acts at the release
    await tool(pg, "atom:N"); const before = await doc();
    await pg.mouse.move(...atom); await pg.mouse.down(); await asks(...atom); await pg.mouse.up();
    await shown(pg, false); assert((await doc()) !== before, "the tool acted"); await pg.keyboard.press("Control+z"); eq(await doc(), before);
    await tool(pg, "select");
    // a finger and a pen: their short press with that event in it opens nothing (their long press asks by itself)
    for (const pointerType of ["touch", "pen"]) {
      const ev = type => pg.evaluate(`document.getElementById("d2-canvas").dispatchEvent(new PointerEvent("${type}", ${JSON.stringify({ clientX: atom[0], clientY: atom[1], pointerId: 7, pointerType, isPrimary: true, ctrlKey: true, buttons: type === "pointerdown" ? 1 : 0, cancelable: true, bubbles: true })}))`);
      await ev("pointerdown"); await asks(...atom, { pointerType, pointerId: 7, ctrlKey: true }); await ev("pointerup");
      await shown(pg, false); eq(await doc(), before);
    }
    // the keyboard: Shift+F10 asks through its key; the menu event that the browser sends with it adds nothing
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Shift+F10"); await shown(pg);
    await pg.keyboard.press("Escape"); await shown(pg, false);
    await pg.keyboard.press("Escape");                                    // nothing selected for the next step
  });

  await step("context menu, keyboard: the Menu key and Shift+F10 open it on the focused atom, arrows, Home, End and letters walk it, Enter runs, Escape gives the canvas back", async () => {
    await ring(pg, cx, cy); await pg.focus("#d2-canvas");
    await pg.keyboard.press("Home"); await until(pg, `${STATE}.focus === 1`);
    const before = await doc();
    await pg.keyboard.press("ContextMenu"); await shown(pg);
    let m = await menuNow(pg);
    eq([m.target, m.kind, m.active], ["atom", "key", "atom.element"]);
    eq([await pg.getAttribute("#d2-menu .ctx", "role"), await pg.getAttribute("#d2-menu .ctx", "aria-orientation")], ["menu", "vertical"]);
    await pg.keyboard.press("ArrowDown"); eq((await menuNow(pg)).active, "atom.chg.plus", "the focus moved to the next item");
    await pg.keyboard.press("ArrowUp"); eq((await menuNow(pg)).active, "atom.element");
    await pg.keyboard.press("End"); eq((await menuNow(pg)).active, "atom.connected");
    await pg.keyboard.press("ArrowDown"); eq((await menuNow(pg)).active, "atom.element", "the walk wraps");
    await pg.keyboard.press("ArrowRight"); eq((await menuNow(pg)).active, "atom.el.C", "Right opens the group");
    await pg.keyboard.press("ArrowLeft"); eq((await menuNow(pg)).active, "atom.element"); assert(!(await pg.isVisible(item("atom.el.N"))), "folded again");
    await pg.keyboard.press("c"); eq((await menuNow(pg)).active, "atom.chg.plus", "a letter goes to the next item that starts with it");
    await pg.keyboard.press("Home"); await pg.keyboard.press("ArrowDown"); await pg.keyboard.press("Enter");
    await shown(pg, false);
    eq(await pg.evaluate("document.activeElement.id"), "d2-canvas");
    assert((await doc()) !== before, "Enter ran the charge item");
    await pg.keyboard.press("Control+z"); eq(await doc(), before);
    // Enter on a group opens it and moves the focus in; Space runs an item as Enter does
    await pg.keyboard.press("ContextMenu"); await shown(pg);
    await pg.keyboard.press("Enter"); eq((await menuNow(pg)).active, "atom.el.C", "Enter on a group opens it and moves the focus in");
    await pg.keyboard.press("ArrowDown"); await pg.keyboard.press(" "); await shown(pg, false);
    assert((await doc()) !== before, "Space ran the element item"); await pg.keyboard.press("Control+z"); eq(await doc(), before);
    // Shift+F10 does the same; Escape closes it and nothing changed
    await pg.keyboard.press("Shift+F10"); await shown(pg); eq((await menuNow(pg)).target, "atom");
    await pg.keyboard.press("Escape"); await shown(pg, false); eq(await pg.evaluate("document.activeElement.id"), "d2-canvas"); eq(await doc(), before);
    // no focus and no selection: the middle of the canvas; the menu of an empty spot
    await pg.keyboard.press("Escape"); await pg.keyboard.press("ContextMenu"); await shown(pg);
    const c = await menuNow(pg);
    assert(["canvas", "atom", "bond"].includes(c.target), c.target);
    await pg.keyboard.press("Escape");
  });
  await step("moved keys in the menu: a key the settings moved is shown as it is now in the context menu of an atom, opened with the mouse and with the Menu key; a command without a key shows none; the defaults come back", async () => {
    const K = id => pg.evaluate(sel => document.querySelector(sel)?.querySelector(".k")?.textContent ?? null, item(id));
    await ring(pg, cx, cy); await tool(pg, "select");
    // the defaults first, with the mouse: the right button on an atom
    const atom = await rightmost(pg);
    await pg.mouse.click(...atom, { button: "right" }); await shown(pg);
    eq([await K("atom.chg.plus"), await K("atom.label"), await K("edit.copy")], ["+", "L", "Ctrl+C"]);
    await pg.keyboard.press("Escape"); await shown(pg, false);
    // the charge key moved, the label key taken away (the settings of the Keys part of the Preferences)
    await pg.evaluate("window.MZDRAW.set('shortcuts.keys.tool.charge.plus=Ctrl+Alt+P'); window.MZDRAW.set('shortcuts.keys.label=')");
    await pg.mouse.click(...atom, { button: "right" }); await shown(pg);
    eq([await K("atom.chg.plus"), await K("atom.label"), await K("edit.copy"), await K("atom.chg.minus")], ["Ctrl+Alt+P", null, "Ctrl+C", "-"]);
    eq(await pg.getAttribute(item("atom.chg.plus"), "aria-keyshortcuts"), "Control+Alt+P");
    await shot(pg, "shortcuts-shown-menu");
    await pg.keyboard.press("Escape"); await shown(pg, false);
    // keyboard: the Menu key on the focused atom shows the same
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await until(pg, `${STATE}.focus === 1`);
    await pg.keyboard.press("ContextMenu"); await shown(pg);
    eq([await K("atom.chg.plus"), await K("atom.label")], ["Ctrl+Alt+P", null]);
    await pg.keyboard.press("Escape"); await shown(pg, false);
    // the shown chord is the one that works: the charge of the focused atom goes up by it, not by the old key
    const before = await doc();
    await pg.keyboard.press("+"); await frames(pg); eq(await doc(), before);
    await pg.keyboard.press("Control+Alt+p"); await frames(pg); assert((await doc()) !== before, "the moved key charges the atom");
    await pg.keyboard.press("Control+z"); eq(await doc(), before);
    // back to the defaults
    await pg.evaluate("window.MZDRAW.set('shortcuts.keys.tool.charge.plus=Plus'); window.MZDRAW.set('shortcuts.keys.label=L')");
    await pg.keyboard.press("ContextMenu"); await shown(pg);
    eq([await K("atom.chg.plus"), await K("atom.label")], ["+", "L"]);
    await pg.keyboard.press("Escape"); await shown(pg, false);
    await pg.keyboard.press("Escape"); await tool(pg, "clear");
  });
  await step("stereo group menu (arch-std-12): the menu of a stereocentre has Stereo group, by mouse and by keyboard; an item is stereo.group, one undo step, the live line and the focus line say the group; an atom that is no centre has none", async () => {
    const stg = async () => JSON.parse(await doc()).atoms.map(a => a.stg || "");
    await tool(pg, "clear");
    await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: text, out: "mzdraw" }))); }, "C[C@H](N)C(=O)O");
    await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 6 });
    const start = await doc(), at = await centreAndOther(pg);
    eq(await doc(), start);                                       // looking at the menus changed nothing
    // mouse: an atom that is no centre has no such group, the centre has it
    await pg.mouse.click(...at.other, { button: "right" }); await shown(pg);
    let m0 = await menuNow(pg); eq(m0.target, "atom"); assert(!m0.ids.includes("atom.stg"), "no Stereo group on an atom that is no centre");
    await pg.keyboard.press("Escape"); await shown(pg, false);
    await pg.mouse.click(...at.centre, { button: "right" }); await shown(pg);
    let m = await menuNow(pg); eq(m.target, "atom"); assert(m.ids.includes("atom.stg"), "Stereo group on the centre");
    await pg.click(item("atom.stg"));
    eq(await pg.getAttribute(item("atom.stg.none"), "aria-checked"), "true");
    await shot(pg, "arch-std-12-stereo-menu");
    await pg.click(item("atom.stg.and1")); await shown(pg, false);
    eq(await stg(), ["", "and1", "", "", "", ""]);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.stereoGroup', { what: 'and1' })"));
    const log = JSON.parse(await pg.evaluate("window.MZDRAW.save('log')"));
    eq(log[log.length - 1], { op: "stereo.group", atoms: [2], g: "and1" });
    assert((await pg.evaluate("window.MZDRAW.save('smiles')")).includes("|&1:1|"), "the group is written to the SMILES");
    await shot(pg, "arch-std-12-stereo-menu-set");
    await pg.keyboard.press("Control+z"); eq(await doc(), start);                   // one undo step
    // keyboard: the focus walks to the centre, the Menu key opens its menu, the letter S reaches the group, Right opens it, Enter runs
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape"); await pg.keyboard.press("Home"); await until(pg, `${STATE}.focus === 1`);
    for (const k of ["ArrowRight", "ArrowLeft", "ArrowUp", "ArrowDown"]) { if ((await state(pg)).focus === 2) break; await pg.keyboard.press(k); await frames(pg); }
    await until(pg, `${STATE}.focus === 2`);
    await pg.keyboard.press("ContextMenu"); await shown(pg);
    for (let i = 0; i < 12 && (await menuNow(pg)).active !== "atom.stg"; i++) await pg.keyboard.press("ArrowDown");
    eq((await menuNow(pg)).active, "atom.stg");
    await pg.keyboard.press("ArrowRight"); eq((await menuNow(pg)).active, "atom.stg.abs", "Right opens the group");
    await pg.keyboard.press("ArrowDown"); await pg.keyboard.press("ArrowDown"); eq((await menuNow(pg)).active, "atom.stg.or1");
    await pg.keyboard.press("Enter"); await shown(pg, false);
    eq(await stg(), ["", "or1", "", "", "", ""]);
    // the focus line says the group of the atom
    await pg.keyboard.press("ArrowLeft"); await frames(pg); await pg.keyboard.press("Home"); await frames(pg);
    for (const k of ["ArrowRight", "ArrowLeft", "ArrowUp", "ArrowDown"]) { if ((await state(pg)).focus === 2) break; await pg.keyboard.press(k); await frames(pg); }
    assert((await pg.innerText("#d2-live")).includes(await pg.evaluate("I18N.t('draw2.focus.atom.group', { what: 'or1' })")), await pg.innerText("#d2-live"));
    await pg.keyboard.press("Escape"); await pg.keyboard.press("Control+z"); eq(await doc(), start);
  });
  await ctx.close();

  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, colorScheme: "dark" }));
  await setTheme(pg, "dark");       // the first visit is light whatever the system prefers: this step is the dark one, as a host sets it
  await step("fields under a finger: where the main pointer is a finger every field has text of 16 px (an iPhone enlarges the page for a smaller one), reached by a tap, by a pen and by the keyboard; with a mouse the fields are as they were; nothing gets wider than its room", async () => {
    // the text sizes of every field that takes text or shows a choice (a check box has no text)
    const sizes = p => p.evaluate(() => [...document.querySelectorAll("input, select, textarea")].filter(e => !["checkbox", "radio", "file", "color"].includes(/** @type {HTMLInputElement} */ (e).type)).map(e => parseFloat(getComputedStyle(e).fontSize)));
    const focused = p => p.evaluate(() => { const e = /** @type {HTMLElement} */ (document.activeElement); return [e.id, parseFloat(getComputedStyle(e).fontSize) >= 16, /** @type {VisualViewport} */ (window.visualViewport).scale]; });
    const fits = p => p.evaluate(() => [document.documentElement.scrollWidth <= window.innerWidth, [...document.querySelectorAll(".pal.side .field")].filter(f => !f.querySelector("select")).every(f => f.scrollWidth <= f.clientWidth)]);   // (the rows of the lists are held by the step of the Style palette)
    const FIELDS = "#d2-style-fields input";
    const mouse = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
    try {
      const all = await sizes(mouse.pg);
      assert(all.length > 20 && all.every(s => s < 16), "with a mouse the fields keep their size");
      eq(await mouse.pg.evaluate(`getComputedStyle(document.querySelector("${FIELDS}")).fontSize`), "14px");
    } finally { await mouse.ctx.close(); }
    const touch = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true });
    try {
      const p = touch.pg, ids = await p.evaluate(`[...document.querySelectorAll("${FIELDS}")].slice(0, 3).map(e => e.id)`);
      const all = await sizes(p);
      assert(all.length > 20 && all.every(s => s >= 16), `a field under 16 px: ${Math.min(...all)}`);
      eq(await fits(p), [true, true]);
      const mid = async id => { const l = p.locator(`[id="${id}"]`); await l.scrollIntoViewIfNeeded(); const b = await l.boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2]; };
      // a finger: Your own values opened, then its first field
      { const l = p.locator("#d2-style-more > summary"); await l.scrollIntoViewIfNeeded(); const b = await l.boundingBox(); await p.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2); await until(p, 'document.querySelector("#d2-style-more").open'); }
      await p.touchscreen.tap(...await mid(ids[0])); eq(await focused(p), [ids[0], true, 1]);
      // the keyboard: the next field
      await p.keyboard.press("Tab"); eq(await focused(p), [ids[1], true, 1]);
      // a pen
      const [x, y] = await mid(ids[2]), cdp = await touch.ctx.newCDPSession(p);
      const pen = (type, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
      await pen("mouseMoved", 0); await pen("mousePressed", 1); await pen("mouseReleased", 0);
      eq(await focused(p), [ids[2], true, 1]);
      await shotEl(p, '.pal.side[data-pal="style"]', "ios-no-focus-zoom");
    } finally { await touch.ctx.close(); }
    // a phone: the same, and the page is not wider than the window
    const phone = await context(browser, { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    try {
      const all = await sizes(phone.pg);
      assert(all.length > 20 && all.every(s => s >= 16), `a field under 16 px on a phone: ${Math.min(...all)}`);
      eq((await fits(phone.pg))[0], true);
    } finally { await phone.ctx.close(); }
  });

  await step("context menu, dark: the colours come from the page's variables", async () => {
    await ring(pg, cx, cy);
    const { atom } = await firstLine(pg);
    await pg.mouse.click(...atom, { button: "right" }); await shown(pg);
    await pg.click(item("atom.element"));
    const bg = await pg.evaluate("getComputedStyle(document.querySelector('#d2-menu .ctx')).backgroundColor");
    assert(bg !== "rgb(243, 244, 246)" && bg !== "rgba(0, 0, 0, 0)", "the dark panel colour " + bg);
    // the group is open and the menu grew: it still lies inside the window
    const r = await pg.locator("#d2-menu .ctx").boundingBox();
    assert(r.x >= 0 && r.y >= 0 && r.x + r.width <= 1280 && r.y + r.height <= 800, "inside the window: " + JSON.stringify(r));
    await shot(pg, "context-menu-dark");
    await pg.keyboard.press("Escape");
  });
  // smart paste: the pasted part lands in a free place, never on the drawing, and the view does not change
  const pasted = {
    atoms: async pg => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).atoms,
    /** the pixel ends of every line the page paints: a rezoom or a pan would move them */
    lines: async pg => { const d = await pg.evaluate("window.MZDRAW.scene()"), out = []; for (let i = 0; i < d.length;) { const op = d[i]; if (op === 1) { out.push([d[i + 1], d[i + 2], d[i + 3], d[i + 4]].map(v => Math.round(v * 100) / 100).join(",")); i += 7; } else i += op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : op === 7 ? 13 : 5; } return out; },
    text: "(() => { const d = new DataTransfer(); d.setData('text/plain', 'c1ccccc1'); document.dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); })()",
  };
  /** the middle of the lines the page paints is the middle of the canvas (the page told the module its size) */
  const centred = async pg => {
    const p = (await pasted.lines(pg)).map(l => l.split(",").map(Number)), w = await pg.evaluate("[document.getElementById('d2-canvas').clientWidth, document.getElementById('d2-canvas').clientHeight]");
    const xs = p.flatMap(l => [l[0], l[2]]), ys = p.flatMap(l => [l[1], l[3]]);
    const mid = [(Math.min(...xs) + Math.max(...xs)) / 2, (Math.min(...ys) + Math.max(...ys)) / 2];
    assert(Math.abs(mid[0] - w[0] / 2) < 4 && Math.abs(mid[1] - w[1] / 2) < 4, `a paste on an empty drawing is at the view centre: ${mid} vs ${w}`);
  };
  const apart = async pg => { const a = await pasted.atoms(pg); let m = Infinity; for (let i = 0; i < a.length; i++) for (let j = i + 1; j < a.length; j++) m = Math.min(m, Math.hypot(a[i].x - a[j].x, a[i].y - a[j].y)); assert(m > 0.5, "no two atoms closer than half a bond: " + m); };
  const still = async (pg, before) => { const now = new Set(await pasted.lines(pg)); assert(before.every(l => now.has(l)), "the view did not move: what was drawn is where it was"); };
  await step("smart paste by keyboard and mouse: a SMILES pasted twice and a copy pasted from the context menu land apart, in a free place, and the view does not move", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0 }); await pg.focus("#d2-canvas");
    await pg.evaluate(pasted.text); await want(pg, { atoms: 6, bonds: 6 });
    await centred(pg);
    const first = await pasted.lines(pg);
    await pg.evaluate(pasted.text); await want(pg, { atoms: 12, bonds: 12 });
    await apart(pg); await still(pg, first);
    await pg.keyboard.press("Control+a"); await pg.keyboard.press("Control+c");
    await until(pg, "!document.querySelector('[data-testid=\"d2-paste\"]').disabled");
    // a real Ctrl+V of the own clipboard (the page forwards the key's paste event to the module)
    const typed = await pasted.lines(pg);
    await pg.keyboard.press("Control+v"); await want(pg, { atoms: 24 });
    await apart(pg); await still(pg, typed);
    const box = await pg.locator("#d2-canvas").boundingBox(), seen = await pasted.lines(pg);
    await pg.mouse.click(box.x + 60, box.y + 60, { button: "right" }); await shown(pg);
    await pg.click(item("edit.paste")); await shown(pg, false); await want(pg, { atoms: 36 });
    await apart(pg); await still(pg, seen);
    await shot(pg, "smart-paste");
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 24 });
  });
  await ctx.close();

  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true }));
  await step("smart paste by touch: Paste in the context menu, opened by a long press, lands apart and the view does not move", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    await tool(pg, "ring:6a"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 6, bonds: 6 });
    await tool(pg, "select"); await tool(pg, "all"); await tool(pg, "copy");
    await tool(pg, "atom:N");        // a tool that draws: the long press opens the menu and draws nothing
    await pg.keyboard.press("Escape"); await want(pg, { selected: 0 });
    const seen = await pasted.lines(pg), spot = [cx - 300, cy - 300];
    await touch("touchStart", [spot]); await hold(pg); await touch("touchEnd", []);
    await shown(pg); eq((await menuNow(pg)).target, "canvas");
    const [bx, by] = await center(pg, item("edit.paste")); await pg.touchscreen.tap(bx, by);
    await shown(pg, false); await want(pg, { atoms: 12 });
    await apart(pg); await still(pg, seen);
    await shot(pg, "smart-paste-touch");
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
  });
  await step("context menu, touch and pen: a long press opens it (on an atom and on an empty canvas), a short tap draws, the items are 44 px and a tap runs one", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    await tool(pg, "ring:6a"); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 6, bonds: 6 }); await tool(pg, "select");
    const atom = await rightmost(pg), before = await doc();
    // a short tap opens nothing; a finger held still opens the menu of what is under it and selects it
    await touch("touchStart", [atom]); await touch("touchEnd", []);
    await shown(pg, false);
    await touch("touchStart", [atom]); await hold(pg); await touch("touchEnd", []);
    await shown(pg); let m = await menuNow(pg); eq([m.target, m.kind], ["atom", "touch"]); await want(pg, { selected: 1 });
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-menu .ctx > button')].filter(b => b.getBoundingClientRect().height < 44).length"), 0);
    const r = await pg.locator("#d2-menu .ctx").boundingBox();
    assert(r.x >= 0 && r.y >= 0 && r.x + r.width <= 768 && r.y + r.height <= 1024, "the menu is inside the window");
    await shot(pg, "context-menu-tablet");
    // a tap on an item runs it
    const [bx, by] = await center(pg, item("atom.chg.plus"));
    await pg.touchscreen.tap(bx, by); await shown(pg, false);
    assert((await doc()) !== before, "the charge item ran"); await pg.keyboard.press("Control+z"); eq(await doc(), before);
    // an empty spot held still: the canvas menu, nothing is drawn even with a tool that draws
    await tool(pg, "atom:N");
    await touch("touchStart", [[cx - 300, cy - 300]]); await hold(pg); await touch("touchEnd", []);
    await shown(pg); eq((await menuNow(pg)).target, "canvas"); eq(await doc(), before);
    // a press elsewhere only closes it (menu-outside-tap.md; it used to draw as well): nothing is drawn; the press after it draws
    await touch("touchStart", [[cx - 300, cy - 300]]); await touch("touchEnd", []);
    await shown(pg, false); await frames(pg); eq(await doc(), before);
    await touch("touchStart", [[cx - 300, cy - 300]]); await touch("touchEnd", []);
    await want(pg, { atoms: 7 }); await pg.keyboard.press("Control+z");
    // the pen: held still opens it (the pen kind), a stroke does not
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    await pen("mouseMoved", ...atom); await pen("mousePressed", ...atom); await hold(pg); await pen("mouseReleased", ...atom);
    await shown(pg); eq((await menuNow(pg)).kind, "pen");
    await pg.keyboard.press("Escape"); await shown(pg, false);
    // the barrel button of a pen asks for the menu at the press, and the tool does not act (no stray atom)
    await tool(pg, "atom:N"); const d0 = await doc();
    const barrel = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "right", buttons: type === "mousePressed" ? 2 : 0, clickCount: 1 });
    await barrel("mouseMoved", ...atom); await barrel("mousePressed", ...atom);
    await shown(pg); eq([(await menuNow(pg)).kind, (await menuNow(pg)).target], ["pen", "atom"]);
    await barrel("mouseReleased", ...atom); await hold(pg, 100);       // the same 100 ms as before, on the page's clock: the menu must still be there
    eq(await doc(), d0); assert((await menuNow(pg)) !== null, "the menu stays after the release");
    await pg.keyboard.press("Escape"); await shown(pg, false);
    // a menu from the keyboard on a device that also has a finger has the large targets
    await pg.focus("#d2-canvas"); await pg.keyboard.press("ContextMenu"); await shown(pg); eq((await menuNow(pg)).kind, "key");
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-menu .ctx button')].filter(b => b.offsetParent && b.getBoundingClientRect().height < 44).length"), 0);
    await pg.keyboard.press("Escape"); await shown(pg, false);
  });
  await step("moved keys in the menu, touch and pen: the menu a held finger opens, and the one of a pen's barrel button, show the moved key", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const K = id => pg.evaluate(sel => document.querySelector(sel)?.querySelector(".k")?.textContent ?? null, item(id));
    // (the step before ended with a pen: a finger right after a pen is a resting palm, so the tap waits)
    await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "ring:6a"); await hold(pg, 800); await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 6, bonds: 6 }); await tool(pg, "select");
    await pg.evaluate("window.MZDRAW.set('shortcuts.keys.tool.charge.plus=Ctrl+Alt+P')");
    const atom = await rightmost(pg);
    // a pen first (a finger right after a pen is a resting palm): its barrel button on the atom
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: atom[0], y: atom[1], pointerType: "pen", button: "none", buttons: 0 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", x: atom[0], y: atom[1], pointerType: "pen", button: "right", buttons: 2, clickCount: 1 });
    await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: atom[0], y: atom[1], pointerType: "pen", button: "right", buttons: 0, clickCount: 1 });
    await shown(pg); eq(await K("atom.chg.plus"), "Ctrl+Alt+P");
    await pg.keyboard.press("Escape"); await shown(pg, false);
    await hold(pg, 800);
    // a finger held still on the atom
    await touch("touchStart", [atom]); await hold(pg); await touch("touchEnd", []);
    await shown(pg); eq(await K("atom.chg.plus"), "Ctrl+Alt+P");
    await shot(pg, "shortcuts-shown-menu-touch");
    await pg.keyboard.press("Escape"); await shown(pg, false);
    await pg.evaluate("window.MZDRAW.set('shortcuts.keys.tool.charge.plus=Plus')");
    await tool(pg, "clear");
  });
  // speed-05: the commands of the hover keys in the menu of an atom and of a bond: the route of a finger and a pen, which have no key
  await step("hover-key commands in the menu: a finger held on an atom opens its menu, Grow then =O adds a carbonyl oxygen in one undo step; Repeat does it again from the menu of another atom; a pen held on a bond fuses a benzene ring from Grow; by the keyboard the Menu key reaches the same items; an item the key would refuse is disabled", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    // (the step before ends with a pen: a finger within half a second of it is a palm; the wait is on the page's clock, from now)
    const t0 = await pg.evaluate("performance.now()");
    await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "chain");
    await palmOver(pg, t0);
    await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 3, bonds: 2 }); await tool(pg, "select");
    const d0 = JSON.parse(await doc()), px = id => { const A = d0.atoms[0], P = d0.atoms.find(x => x.id === id); return [cx + 40 * (P.x - A.x), cy - 40 * (P.y - A.y)]; };
    const tapItem = async id => { const [x, y] = await center(pg, item(id)); await pg.touchscreen.tap(x, y); };
    // a finger held on the first atom: its menu; Grow opens the group, =O runs the command of the key =
    await touch("touchStart", [px(d0.atoms[0].id)]); await hold(pg); await touch("touchEnd", []);
    await shown(pg); eq((await menuNow(pg)).target, "atom");
    eq(await pg.getAttribute(item("hot.repeat"), "aria-disabled"), "true", "nothing to repeat yet");
    // the items are worded from the catalog of the page (the same texts the module gives a request)
    const worded = async ids => { for (const id of ids) eq(await pg.evaluate(i => document.querySelector(i).textContent, item(id) + " .n"), await pg.evaluate(k => I18N.t(k), "draw2.ctx." + id), id); };
    await worded(["hot.add", "hot.repeat"]);
    await tapItem("hot.add"); await tapItem("hot.sprout.O2"); await shown(pg, false);
    await want(pg, { atoms: 4, bonds: 3 });
    eq(JSON.parse(await doc()).bonds.at(-1).o, 2);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.sproutDouble', { what: 'O' })"));
    await shot(pg, "hot-menu-touch");
    // Repeat, from the menu of the last atom of the chain
    await touch("touchStart", [px(d0.atoms[2].id)]); await hold(pg); await touch("touchEnd", []);
    await shown(pg); eq(await pg.getAttribute(item("hot.repeat"), "aria-disabled"), null);
    await tapItem("hot.repeat"); await shown(pg, false); await want(pg, { atoms: 5, bonds: 4 });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 4, bonds: 3 });                   // one undo step per item
    // the middle atom (two bonds): a ring that shares it needs two valences, it has two; with =O added it has none left for a ring
    await touch("touchStart", [px(d0.atoms[1].id)]); await hold(pg); await touch("touchEnd", []);
    await shown(pg); await tapItem("hot.add"); await tapItem("hot.sprout.O2"); await shown(pg, false); await want(pg, { atoms: 5, bonds: 4 });
    await touch("touchStart", [px(d0.atoms[1].id)]); await hold(pg); await touch("touchEnd", []);
    await shown(pg); await tapItem("hot.add");
    eq(await pg.getAttribute(item("hot.six"), "aria-disabled"), "true", "no valence left for a ring on this atom");
    await pg.keyboard.press("Escape"); await pg.keyboard.press("Escape"); await shown(pg, false);
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 4, bonds: 3 });                   // the =O of the middle atom is taken back
    // a pen held on the second bond: Grow, Fuse a benzene ring
    const b = d0.bonds[1], [p, q] = [px(b.a), px(b.b)], mid = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
    await pen("mouseMoved", ...mid); await pen("mousePressed", ...mid); await hold(pg); await pen("mouseReleased", ...mid);
    penAt = await pg.evaluate("performance.now()");
    await shown(pg); eq([(await menuNow(pg)).kind, (await menuNow(pg)).target], ["pen", "bond"]);
    await pg.click(item("hot.add")); await worded(["hot.fuseBenzene", "hot.fuse.6", "hot.fuse.5", "hot.fuse.8"]); await pg.click(item("hot.fuseBenzene")); await shown(pg, false);
    await want(pg, { atoms: 8, bonds: 8 });
    // the keyboard: the Menu key on the focused atom, the group Grow, its first item by Enter
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await until(pg, `${STATE}.focus === 1`);
    await pg.keyboard.press("ContextMenu"); await shown(pg);
    assert((await menuNow(pg)).ids.includes("hot.add"), "the group is in the menu opened by the key");
    await pg.focus(item("hot.add")); await pg.keyboard.press("ArrowRight"); eq((await menuNow(pg)).active, "hot.sprout.C");
    await worded(["hot.sprout.C", "hot.sprout.Br", "hot.sprout.O2", "hot.six", "hot.sixBenzene", "hot.chain.2", "hot.chain.4"]);
    await pg.keyboard.press("Enter"); await shown(pg, false); await want(pg, { atoms: 9, bonds: 9 });
  });
  await step("a phone held upright (412x839 and 320x568) and on its side: the menu a finger opens stands beside the finger, never under it; the lift presses no item (nothing is deleted), the menu stays open, Grow unfolds inside the window and its item adds the oxygen", async () => {
    for (const [w, h, name] of [[412, 839, "menu-beside-finger-phone"], [320, 568, ""], [863, 360, ""]]) {
      // (a page of its own: the tap comes before the synthetic touch points)
      const t = await context(browser, { viewport: { width: w, height: h }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
      const { pg, cx, cy } = t;
      try {
        const cdp = await t.ctx.newCDPSession(pg);
        const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([id, x, y]) => ({ id, x, y })) });
        // where the menu is, whether the finger's point is in it, whether it is inside the window
        const menu = () => pg.evaluate(([x, y]) => {
          const host = document.getElementById("d2-menu"), r = host?.firstElementChild?.getBoundingClientRect();
          if (!host || host.hidden || !r) return null;
          return { over: x >= r.left && x <= r.right && y >= r.top && y <= r.bottom, inside: r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight };
        }, [cx, cy]);
        await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });       // a bond from (cx, cy)
        // a finger held on the atom: in the middle of a narrow page no side holds the menu
        await touch("touchStart", [[1, cx, cy]]); await hold(pg, 700); await touch("touchEnd", []);
        await until(pg, "!document.getElementById('d2-menu').hidden");
        await frames(pg);
        // the browser's click that follows the lift found no item under the finger: the menu is open, the atom is selected, nothing is gone
        eq(await menu(), { over: false, inside: true });
        await want(pg, { atoms: 2, bonds: 1, selected: 1 });
        if (name) await shot(pg, name);
        // the group unfolds: the menu is longer, still beside the finger and inside the window (it scrolls inside)
        await pg.locator('[data-testid="d2-ctx-hot.add"]').scrollIntoViewIfNeeded(); await pg.tap('[data-testid="d2-ctx-hot.add"]');
        await until(pg, "document.querySelector('[data-testid=\"d2-ctx-hot.add\"]').getAttribute('aria-expanded') === 'true'");
        eq(await menu(), { over: false, inside: true });
        await pg.locator('[data-testid="d2-ctx-hot.sprout.O2"]').scrollIntoViewIfNeeded(); await pg.tap('[data-testid="d2-ctx-hot.sprout.O2"]');
        await want(pg, { atoms: 3, bonds: 2 });
        eq(await pg.evaluate("window.MZDRAW.save('smiles')"), "C(C)=O");
        await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1 });
      } finally { await t.ctx.close(); }
    }
  });
  await step("a tap beside the open menu only closes it: with a finger, a pen and the mouse the bond tool draws nothing on that press and draws on the next; the secondary button still opens the menu of the new point", async () => {
    // (a page of its own: the tap comes before the synthetic touch points)
    const t = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    const { pg, cx, cy } = t;
    try {
      const cdp = await t.ctx.newCDPSession(pg);
      const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([id, x, y]) => ({ id, x, y })) });
      const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
      const open = () => until(pg, "!document.getElementById('d2-menu').hidden"), closed = () => until(pg, "document.getElementById('d2-menu').hidden");
      await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });           // a bond from (cx, cy), the bond tool stays
      // a finger held on the atom opens its menu; a finger tap on the empty canvas closes it and draws nothing
      await touch("touchStart", [[1, cx, cy]]); await hold(pg, 700); await touch("touchEnd", []);
      await open(); await want(pg, { atoms: 2, bonds: 1, selected: 1 });
      await touch("touchStart", [[1, cx - 200, cy + 250]]); await touch("touchEnd", []);
      await closed(); await frames(pg); await want(pg, { atoms: 2, bonds: 1 });
      // the same tap again is for the tool: a bond
      await touch("touchStart", [[1, cx - 200, cy + 250]]); await touch("touchEnd", []);
      await want(pg, { atoms: 4, bonds: 2 });
      // a pen: its barrel button opens the menu of the empty canvas, a pen tap beside it closes it and draws nothing, the next draws
      await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", x: cx + 200, y: cy - 300, pointerType: "pen", button: "right", buttons: 2, clickCount: 1 });
      await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", x: cx + 200, y: cy - 300, pointerType: "pen", button: "right", buttons: 0, clickCount: 1 });
      await open();
      for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) await pen(type, cx + 200, cy + 300);
      await closed(); await frames(pg); await want(pg, { atoms: 4, bonds: 2 });
      for (const type of ["mouseMoved", "mousePressed", "mouseReleased"]) await pen(type, cx + 200, cy + 300);
      await want(pg, { atoms: 6, bonds: 3 });
      for (const [a, b] of [[4, 2], [2, 1]]) { await pg.keyboard.press("Control+z"); await want(pg, { atoms: a, bonds: b }); }
    } finally { await t.ctx.close(); }
    // the mouse: the secondary button opens the menu, a click beside it closes it and draws nothing; the secondary button beside an open menu opens the menu there
    const m = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 });
    try {
      const { pg, cx, cy } = m, open = () => until(pg, "!document.getElementById('d2-menu').hidden"), closed = () => until(pg, "document.getElementById('d2-menu').hidden");
      await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
      await pg.mouse.click(cx + 200, cy + 200, { button: "right" }); await open();
      await pg.mouse.click(cx - 250, cy + 200); await closed(); await frames(pg); await want(pg, { atoms: 2, bonds: 1 });
      await pg.mouse.click(cx - 250, cy + 200); await want(pg, { atoms: 4, bonds: 2 });
      await pg.mouse.click(cx + 200, cy + 200, { button: "right" }); await open();
      eq(await pg.evaluate("document.getElementById('d2-menu').dataset.target"), "canvas");
      await pg.mouse.click(cx, cy, { button: "right" }); await open();
      eq(await pg.evaluate("document.getElementById('d2-menu').dataset.target"), "atom");
      await pg.keyboard.press("Escape"); await closed(); await want(pg, { atoms: 4, bonds: 2 });
    } finally { await m.ctx.close(); }
  });
  await step("stereo group menu (arch-std-12) by pen and touch: with everything selected a pen held still opens the menu of the selection and sets the group of the centre it holds; a finger held still opens it again and takes the group away", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const stg = async () => JSON.parse(await doc()).atoms.map(a => a.stg || "");
    await tool(pg, "clear");
    await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: text, out: "mzdraw" }))); }, "C[C@H](N)C(=O)O");
    await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 6 });
    // everything selected (6 atoms, 5 bonds): a press held still on an atom of the selection opens the menu of the selection
    await tool(pg, "all"); await want(pg, { selected: 11 });
    const at = await rightmost(pg);
    // the pen first (a finger that lands right after a pen is a resting palm, so the finger comes later)
    await pen("mouseMoved", ...at); await pen("mousePressed", ...at); await hold(pg); await pen("mouseReleased", ...at);
    await shown(pg); let m = await menuNow(pg); eq(m.target, "selection");
    assert(m.ids.includes("atom.stg"), "Stereo group in the menu of a selection that holds a centre");
    await penTap(...await center(pg, item("atom.stg"))); await frames(pg);
    await penTap(...await center(pg, item("atom.stg.or1"))); await shown(pg, false);
    eq(await stg(), ["", "or1", "", "", "", ""]);                 // the centre alone: the other selected atoms are left as they were
    assert((await pg.evaluate("window.MZDRAW.save('smiles')")).includes("|o1:1|"), "the group is written to the SMILES");
    // a finger, once the pen is away: the menu shows the group ticked, a tap on "No group" takes it away
    await hold(pg, 800);
    await touch("touchStart", [at]); await hold(pg); await touch("touchEnd", []);
    await shown(pg); eq((await menuNow(pg)).kind, "touch");
    await pg.touchscreen.tap(...await center(pg, item("atom.stg"))); await frames(pg);
    eq(await pg.getAttribute(item("atom.stg.or1"), "aria-checked"), "true");
    await shot(pg, "arch-std-12-stereo-menu-touch");
    await pg.touchscreen.tap(...await center(pg, item("atom.stg.none"))); await shown(pg, false);
    eq(await stg(), ["", "", "", "", "", ""]);
  });
  await step("smart paste by pen: Paste in the context menu, opened by the barrel button, lands apart and the view does not move", async () => {
    const cdp = await ctx.newCDPSession(pg), spot = [cx - 300, cy - 300];
    await tool(pg, "clear"); await tool(pg, "atom:N"); await want(pg, { atoms: 0 });
    await pg.evaluate(pasted.text); await want(pg, { atoms: 6, bonds: 6 });
    await tool(pg, "all"); await tool(pg, "copy"); await tool(pg, "atom:N");
    const kept = await pasted.lines(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "right", buttons: type === "mousePressed" ? 2 : 0, clickCount: 1 });
    await pen("mouseMoved", ...spot); await pen("mousePressed", ...spot); await shown(pg); await pen("mouseReleased", ...spot);
    const tapPen = async sel => { const [x, y] = await center(pg, sel); const p = (type, b) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 }); await p("mouseMoved"); await p("mousePressed"); await p("mouseReleased"); };
    await tapPen(item("edit.paste")); await shown(pg, false); await want(pg, { atoms: 12 });
    await apart(pg); await still(pg, kept);
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
  });
  await ctx.close();

  // tp-02: arrows anchored by hand. Two benzene rings 500 px apart (a bond length is 40 px); the arrow tool anchors an arrow drawn from one to the other.
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }));
  const pathDoc = async pg => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
  /** the smallest atom id of the left ring and of the right ring (the ids a tool-made anchor carries) */
  const ringIds = async pg => { const d = await pathDoc(pg), mid = (Math.min(...d.atoms.map(a => a.x)) + Math.max(...d.atoms.map(a => a.x))) / 2; const m = f => Math.min(...d.atoms.filter(f).map(a => a.id)); return [m(a => a.x < mid), m(a => a.x > mid)]; };
  const twoRings = async (pg, cx, cy, dx) => {
    await tool(pg, "clear"); await tool(pg, "fit");
    await tool(pg, "ring:6a"); await pg.mouse.click(cx - dx, cy); await pg.mouse.click(cx + dx, cy); await want(pg, { atoms: 12, bonds: 12 });
  };
  /** the page's own log replayed by the module gives the page's document and picture: the CLI route gives the bytes of the page */
  const replayEq = async pg => pg.evaluate(`(() => {
    const log = JSON.parse(window.MZDRAW.save("log")), out = {};
    for (const k of ["mzdraw", "svg"]) out[k] = window.MZDRAW.replay(JSON.stringify({ log, out: k })) === window.MZDRAW.save(k);
    return out; })()`);
  await step("arrow tool, mouse and keyboard: an arrow drawn between two structures is anchored and routed at once; the parent moved with Alt+Arrow, the arrow follows; the page equals the replay of its log", async () => {
    await twoRings(pg, cx, cy, 250);
    await tool(pg, "arrow"); await pg.mouse.move(cx - 250, cy); await pg.mouse.down(); await pg.mouse.move(cx, cy + 6, { steps: 6 }); await pg.mouse.move(cx + 250, cy + 4, { steps: 6 }); await pg.mouse.up();
    await want(pg, { objects: 1 });
    let a = (await pathDoc(pg)).objects[0];
    eq([a.from, a.to], await ringIds(pg));                       // the smallest atom id of each ring
    assert(a.x > -250 / 40 + 1 && a.x2 < 250 / 40 - 1, "routed: the ends are outside the boxes of the rings");
    assert((await pg.innerText("#d2-live")).includes("\u2192"), "the live line says what was anchored");
    await shot(pg, "tp02-arrow-anchored");
    const before = await pathDoc(pg);
    // a free arrow (ended on empty canvas) stays free
    await tool(pg, "arrow"); await pg.mouse.move(cx - 60, cy + 120); await pg.mouse.down(); await pg.mouse.move(cx, cy + 120, { steps: 4 }); await pg.mouse.move(cx + 60, cy + 120, { steps: 4 }); await pg.mouse.up();
    await want(pg, { objects: 2 });
    const free = (await pathDoc(pg)).objects[1];
    eq([free.from || 0, free.to || 0], [0, 0]);
    await tool(pg, "undo"); await want(pg, { objects: 1 }); eq(await pathDoc(pg), before);
    // the parent is selected by a band and moved by the keyboard; the arrow follows (its tail moves up with the structure)
    await tool(pg, "select"); await pg.mouse.move(cx - 340, cy - 90); await pg.mouse.down(); await pg.mouse.move(cx - 250, cy, { steps: 4 }); await pg.mouse.move(cx - 160, cy + 90, { steps: 4 }); await pg.mouse.up();
    await until(pg, `${STATE}.selected >= 6`);
    await pg.focus("#d2-canvas");
    for (let i = 0; i < 3; i++) await pg.keyboard.press("Alt+ArrowUp");
    const moved = (await pathDoc(pg)).objects[0];
    assert(moved.y > a.y + 1e-6 || moved.y2 !== a.y2, "the arrow followed the move: " + JSON.stringify([a, moved]));
    eq([moved.from, moved.to], await ringIds(pg));
    await shot(pg, "tp02-arrow-followed");
    eq(await replayEq(pg), { mzdraw: true, svg: true });
  });
  await step("pathway: a cycle drawn by hand with the arrow tool (A to B, then B to A) is refused by Arrange pathway with its text and nothing moves; once the second arrow is undone the layout runs", async () => {
    await twoRings(pg, cx, cy, 250);
    const drag = async (x0, y0, x1, y1) => { await tool(pg, "arrow"); await pg.mouse.move(x0, y0); await pg.mouse.down(); await pg.mouse.move((x0 + x1) / 2, (y0 + y1) / 2, { steps: 5 }); await pg.mouse.move(x1, y1, { steps: 5 }); await pg.mouse.up(); };
    await drag(cx - 250, cy - 15, cx + 250, cy - 15); await want(pg, { objects: 1 });
    await drag(cx + 250, cy + 15, cx - 250, cy + 15); await want(pg, { objects: 2 });
    const [l, r] = await ringIds(pg), arrows = (await pathDoc(pg)).objects;
    eq(arrows.map(a => [a.from, a.to]), [[l, r], [r, l]]);                      // anchored both ways: a cycle
    const before = await pathDoc(pg);
    await tool(pg, "pathway-tree"); await frames(pg);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('error.draw2.schemeCycle')"));
    eq(await pathDoc(pg), before);
    eq(await replayEq(pg), { mzdraw: true, svg: true });
    await tool(pg, "undo"); await want(pg, { objects: 1 });                     // one direction only: a pathway of two structures
    await tool(pg, "pathway-tree"); await frames(pg);
    eq(await pg.innerText("#d2-live"), "Pathway arranged: 2 structures, 1 arrow, no gap widened.");
    eq(await replayEq(pg), { mzdraw: true, svg: true });
  });
  await step("pathway:anchor by keyboard: a free arrow is selected, the context menu opens with Shift+F10, A then Enter anchors it; Route arrows (Menu key, R, Enter) puts displaced arrows back and the page equals the golden; one undo each", async () => {
    await twoRings(pg, cx, cy, 250);
    await tool(pg, "arrow"); await pg.mouse.move(cx - 180, cy + 10); await pg.mouse.down(); await pg.mouse.move(cx, cy + 10, { steps: 4 }); await pg.mouse.move(cx + 180, cy + 10, { steps: 4 }); await pg.mouse.up();
    await want(pg, { objects: 1 });
    let a = (await pathDoc(pg)).objects[0];
    eq([a.from || 0, a.to || 0], [0, 0]);                       // 30 px (3/4 of a bond length) from each ring: out of the box, so free
    await tool(pg, "select"); await pg.mouse.click(cx, cy + 10); await want(pg, { selected: 1 });
    const before = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Shift+F10"); await shown(pg);
    eq((await menuNow(pg)).target, "object");
    await pg.keyboard.press("a"); eq((await menuNow(pg)).active, "pathway.anchor");
    await pg.keyboard.press("Enter"); await shown(pg, false);
    a = (await pathDoc(pg)).objects[0];
    eq([a.from, a.to], await ringIds(pg));
    assert((await pg.innerText("#d2-live")).includes("\u2192"), "the live line says what was anchored");
    await pg.keyboard.press("Control+z"); eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), before);
    await pg.keyboard.press("Control+Shift+z"); eq([(await pathDoc(pg)).objects[0].from, (await pathDoc(pg)).objects[0].to], await ringIds(pg));
    // Route arrows (canvas menu) on arrows that are already routed moves nothing and says so
    eq(await replayEq(pg), { mzdraw: true, svg: true });
    const routed = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await pg.mouse.click(cx, cy - 250, { button: "right" }); await shown(pg); eq((await menuNow(pg)).target, "canvas");
    assert(await pg.isVisible(item("pathway.route")), "the canvas menu has Route arrows");
    await pg.click(item("pathway.route")); await shown(pg, false);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.routeNone')"));
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), routed);
    // a really displaced arrow: a document opened with raw arrows (anchored, but not where the route puts them); Route arrows by the keyboard
    // moves them, and the page equals the golden case of tests/data/log/pathway-tools.json (the native replay of the same request), not only its own log
    const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/pathway-tools.json"), "utf8")).cases.find(c => c.name.startsWith("pathway:route puts displaced"));
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), gold.request.import);
    await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 6, objects: 2 });
    const raw = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    assert(raw !== gold.out.mzdraw, "the opened arrows are displaced");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape"); await pg.keyboard.press("ContextMenu"); await shown(pg);
    eq((await menuNow(pg)).target, "canvas");
    await pg.keyboard.press("r"); eq((await menuNow(pg)).active, "pathway.route");
    await pg.keyboard.press("Enter"); await shown(pg, false); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), gold.out.mzdraw);
    eq(await pg.evaluate("window.MZDRAW.save('svg')"), gold.out.svg);
    // the module replays the same request (the opened document and the command) to the same bytes: the CLI route of the page
    eq(await pg.evaluate(r => window.MZDRAW.replay(JSON.stringify({ ...r, out: "svg" })), gold.request), gold.out.svg);
    await pg.keyboard.press("Control+z"); eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), raw);          // one step
    await pg.keyboard.press("Control+Shift+z"); eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), gold.out.mzdraw);
  });
  await ctx.close();

  // the same on a tablet: a finger and a pen draw the arrow between two structures
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true }));
  await step("arrow tool by touch and by pen: an arrow dragged from one structure to another is anchored and routed; the page equals the replay of its log", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    await tool(pg, "clear"); await tool(pg, "fit"); await tool(pg, "ring:6a");
    await pg.touchscreen.tap(cx - 160, cy); await pg.touchscreen.tap(cx + 160, cy); await want(pg, { atoms: 12, bonds: 12 });
    await tool(pg, "arrow");
    await touch("touchStart", [[cx - 160, cy]]); await touch("touchMove", [[cx - 60, cy + 4]]); await touch("touchMove", [[cx + 60, cy + 4]]); await touch("touchMove", [[cx + 160, cy]]); await touch("touchEnd", []);
    await want(pg, { objects: 1 });
    let a = (await pathDoc(pg)).objects[0];
    eq([a.from, a.to], await ringIds(pg));
    assert(a.x > -160 / 40 + 1 && a.x2 < 160 / 40 - 1, "routed");
    await shot(pg, "tp02-arrow-touch");
    await pen("mouseMoved", cx + 160, cy); await pen("mousePressed", cx + 160, cy); await pen("mouseMoved", cx, cy + 6); await pen("mouseMoved", cx - 160, cy); await pen("mouseReleased", cx - 160, cy);
    await want(pg, { objects: 2 });
    a = (await pathDoc(pg)).objects[1];
    eq([a.from, a.to], (await ringIds(pg)).reverse());           // right to left: from the second ring to the first
    eq(await replayEq(pg), { mzdraw: true, svg: true });
  });
  await ctx.close();

  // tp-03: Derive TP (menu item, Shift+D; off by default, setting pathway.derive) copies the structure with its maps and an anchored,
  // routed arrow; the page equals the golden after each way of asking for it
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  const tpGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/tp-derive.json"), "utf8")).cases.find(c => c.name.startsWith("a plain derive"));
  const tpDoc = () => pg.evaluate("window.MZDRAW.save('mzdraw')"), tpSvg = () => pg.evaluate("window.MZDRAW.save('svg')");
  const tpMenu = () => pg.evaluate(`(() => { const m = document.getElementById("d2-menu"); return m.hidden ? null : { target: m.dataset.target, kind: m.dataset.kind, ids: [...m.querySelectorAll("button[data-id]")].map(b => b.dataset.id) }; })()`);
  const tpShown = (on = true) => until(pg, `document.getElementById("d2-menu").hidden === ${!on}`);
  const tpOpen = async () => { await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), tpGold.request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 8, objects: 0 }); return tpDoc(); };
  const tpAtom = async () => { const d = await pg.evaluate("window.MZDRAW.scene().slice(0, 5)"), b = await pg.locator("#d2-canvas").boundingBox(); return [b.x + d[1], b.y + d[2]]; };
  const tpSame = async what => { eq(await tpDoc(), tpGold.out.mzdraw, what + ": document"); eq(await tpSvg(), tpGold.out.svg, what + ": picture"); await want(pg, { atoms: 16, objects: 1 }); };
  await step("tp:derive is off by default: no menu item, Shift+D does nothing; the setting pathway.derive=on offers both", async () => {
    const before = await tpOpen(); await shot(pg, "tp03-parent");
    const at = await tpAtom(); await pg.mouse.click(...at, { button: "right" }); await tpShown();
    assert(!(await tpMenu()).ids.includes("tp.derive"), "no Derive TP while the setting is off");
    await pg.keyboard.press("Escape"); await tpShown(false);
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await until(pg, `${STATE}.focus === 1`); await pg.keyboard.press("Shift+D"); await frames(pg);
    eq(await tpDoc(), before);
    await pg.evaluate("window.MZDRAW.set('pathway.derive=on')");
    await pg.mouse.click(...at, { button: "right" }); await tpShown();
    assert((await tpMenu()).ids.includes("tp.derive"), "Derive TP once it is on");
    await pg.keyboard.press("Escape"); await tpShown(false);
  });
  await step("tp:derive by mouse (right-click) and keyboard (Shift+D): the page equals the golden (document and picture), the copy is selected, a chemical edit of the copy through the page replays from the log, one undo each", async () => {
    await pg.evaluate("window.MZDRAW.set('pathway.derive=on')");
    let before = await tpOpen(); const at = await tpAtom();
    await pg.mouse.click(...at, { button: "right" }); await tpShown(); eq((await tpMenu()).target, "atom");
    eq((await pg.innerText(`[data-testid="d2-ctx-tp.derive"]`)).split("\n"), [await pg.evaluate("I18N.t('draw2.ctx.tp.derive')"), "Shift+D"]);
    await pg.click('[data-testid="d2-ctx-tp.derive"]'); await tpShown(false); await frames(pg);
    await tpSame("mouse"); await want(pg, { selected: 16 }); await shot(pg, "tp03-derived");
    // the next edit applies to the copy: Escape clears the selection, the menu of an atom of the copy changes its element, the parent stays
    const derived = await tpDoc(); await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape");
    const d = await pg.evaluate("window.MZDRAW.scene()"), b = await pg.locator("#d2-canvas").boundingBox();
    const copyAtom = (() => { let best = null; for (let i = 0; i < d.length;) { const op = d[i]; if (op === 1) { for (const [x, y] of [[d[i + 1], d[i + 2]], [d[i + 3], d[i + 4]]]) if (!best || x > best[0]) best = [x, y]; i += 7; } else i += op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5; } return [b.x + best[0], b.y + best[1]]; })();
    await pg.mouse.click(...copyAtom, { button: "right" }); await tpShown(); eq((await tpMenu()).target, "atom");
    await pg.click('[data-testid="d2-ctx-atom.element"]'); await pg.click('[data-testid="d2-ctx-atom.el.N"]'); await tpShown(false);
    const edited = JSON.parse(await tpDoc());
    eq(edited.atoms.filter(a => a.id <= 8).map(a => a.el), JSON.parse(derived).atoms.filter(a => a.id <= 8).map(a => a.el));
    const nitrogens = ids => edited.atoms.filter(a => ids(a.id) && a.el === "N").length;
    eq([nitrogens(i => i <= 8), nitrogens(i => i > 8)], [1, 2], "the copy has one more nitrogen, the parent is as it was");
    eq(JSON.stringify(edited.atoms.filter(a => a.id <= 8)), JSON.stringify(JSON.parse(derived).atoms.filter(a => a.id <= 8)), "the parent atoms are unchanged");
    await shot(pg, "tp03-edited");
    eq(await pg.evaluate(`(() => { const log = JSON.parse(window.MZDRAW.save("log")); return window.MZDRAW.replay(JSON.stringify({ import: ${JSON.stringify(before)}, log, out: "svg" })) === window.MZDRAW.save("svg"); })()`), true);
    await pg.keyboard.press("Control+z"); eq(await tpDoc(), derived); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
    // keyboard: Home focuses the first atom, Shift+D derives
    before = await tpOpen(); await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await until(pg, `${STATE}.focus === 1`);
    await pg.keyboard.press("Shift+D"); await frames(pg); await tpSame("keyboard");
    eq([JSON.parse(await tpDoc()).objects[0].from, JSON.parse(await tpDoc()).objects[0].to], [1, 17]);
    await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  await step("tp:derive by touch (long press, tap on the item) and by pen (barrel button, then the item): the page equals the golden; one undo each", async () => {
    await pg.evaluate("window.MZDRAW.set('pathway.derive=on')");
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    let before = await tpOpen(); let at = await tpAtom();
    await touch("touchStart", [at]); await hold(pg); await touch("touchEnd", []);
    await tpShown(); eq((await tpMenu()).kind, "touch");
    const [bx, by] = await center(pg, '[data-testid="d2-ctx-tp.derive"]');
    await pg.touchscreen.tap(bx, by); await tpShown(false); await frames(pg);
    await tpSame("touch"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
    before = await tpOpen(); at = await tpAtom();
    const barrel = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "right", buttons: type === "mousePressed" ? 2 : 0, clickCount: 1 });
    await barrel("mouseMoved", ...at); await barrel("mousePressed", ...at); await tpShown(); eq((await tpMenu()).kind, "pen"); await barrel("mouseReleased", ...at);
    const [px, py] = await center(pg, '[data-testid="d2-ctx-tp.derive"]');
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    await pen("mouseMoved", px, py); await pen("mousePressed", px, py); await pen("mouseReleased", px, py);
    await tpShown(false); await frames(pg); await tpSame("pen");
    await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  // tp-11: the step field (the item "Apply step..." of the context menu; no key of its own): type a step, pick a site, derive. The rings and the ghost
  // are an overlay; the page equals the goldens of tests/data/log/step-field.json after the keyboard, the touch and the pen way
  const stGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/step-field.json"), "utf8")).cases;
  const stField = async () => JSON.parse(await pg.evaluate("window.MZDRAW.step_field()"));
  const stOpen = async () => { await pg.evaluate("window.MZDRAW.set('pathway.derive=on')"); await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: text, out: "mzdraw" }))); }, stGold[0].request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 4, objects: 0 }); return tpDoc(); };
  /** the rings of the sites, in page pixels, in site order (the accent rings of the scene, the focused site's second ring dropped) */
  const stRings = async () => {
    const d = await pg.evaluate("Array.from(window.MZDRAW.scene())"), b = await pg.locator("#d2-canvas").boundingBox(), out = [];
    for (let i = 0; i < d.length;) { const op = d[i]; if (op === 5 && d[i + 4] === 11 && !out.some(p => Math.abs(p[0] - d[i + 1]) < 1 && Math.abs(p[1] - d[i + 2]) < 1)) out.push([d[i + 1], d[i + 2]]); i += op === 1 ? 7 : op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5; }
    return out.map(([x, y]) => [b.x + x, b.y + y]);
  };
  const stSame = async (gold, what) => { eq(await tpDoc(), gold.out.mzdraw, what + ": document"); eq(await tpSvg(), gold.out.svg, what + ": picture"); eq((await stField()).open, false); await want(pg, { atoms: 9, objects: 1 }); };
  const stMenuKey = async () => { await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await until(pg, `${STATE}.focus === 1`); await pg.keyboard.press("Shift+F10"); await tpShown(); await pg.keyboard.press("A"); await pg.keyboard.press("A"); eq(await pg.evaluate("document.activeElement.dataset.id"), "tp.step"); await pg.keyboard.press("Enter"); await tpShown(false); await until(pg, `document.getElementById("d2-step").hidden === false && document.activeElement.id === "d2-step-text"`); };
  await step("step field by keyboard: Shift+F10 and the item Apply step... open it on the focused structure (Shift+T stays the text tool: the kill test of tp-11 did not pass), +O lists hydroxylation and n-oxidation, ] twice moves to the third site, Enter derives; the page equals the golden, the overlay is no operation, one undo", async () => {
    const before = await stOpen();
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await until(pg, `${STATE}.focus === 1`);
    eq((await stField()).open, false);
    await pg.keyboard.press("["); await pg.keyboard.press("]"); eq(await tpDoc(), before);                    // bare [ and ] are unbound with the field closed
    await pg.keyboard.press("Shift+T"); await frames(pg); eq(await pg.evaluate(`document.getElementById("d2-step").hidden`), true);   // no key of its own
    await pg.keyboard.press("Escape"); await pg.keyboard.press("Home");
    await stMenuKey();
    await pg.keyboard.type("+O"); await frames(pg);
    eq((await stField()).rows.map(r => r.name), ["hydroxylation", "n-oxidation"]);
    eq(await pg.locator("#d2-step-list li").allInnerTexts(), ["hydroxylation\n+O +15.9949", "n-oxidation\n+O +15.9949"]);
    eq((await stField()).sites, [1, 3, 4]);
    eq((await stRings()).length, 3, "a ring on each site");
    await shot(pg, "tp11-field");
    await pg.keyboard.press("]"); await pg.keyboard.press("]"); await frames(pg);
    eq((await stField()).site, 2);
    eq(await pg.innerText("#d2-step-line"), "hydroxylation, +O, at C4, site 3 of 3");
    eq(await tpDoc(), before, "the overlay is no operation");
    await pg.keyboard.press("Enter"); await frames(pg); await stSame(stGold[0], "keyboard");
    await until(pg, `document.getElementById("d2-step").hidden`);
    await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
    // Escape closes the field and leaves the drawing as it was
    await stMenuKey();
    await pg.keyboard.press("Escape"); await until(pg, `document.getElementById("d2-step").hidden`); eq(await tpDoc(), before);
    // Alt+[ and Alt+] still turn the selection with the field open
    await stMenuKey(); await pg.keyboard.press("Alt+["); eq((await stField()).open, true);
    // "Apply step..." chosen again while the field is open: a fresh field, the input shows the module's (empty) text and the list is whole
    await pg.keyboard.type("+O"); await frames(pg); eq(await pg.inputValue("#d2-step-text"), "+O");
    await pg.mouse.click(...(await stRings())[0], { button: "right" }); await tpShown(); await pg.click('[data-testid="d2-ctx-tp.step"]'); await tpShown(false); await frames(pg);
    eq(await pg.inputValue("#d2-step-text"), ""); eq((await stField()).rows.length, 13); eq(await pg.locator("#d2-step-list li").count(), 13);
    await pg.keyboard.press("Escape");
  });
  await step("step field by touch: long press the structure, Apply step..., tap the second ring, tap Derive; the page equals the golden, one undo", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const before = await stOpen();
    await stMenuKey(); await pg.keyboard.type("+O");
    const rings = await stRings(); await pg.keyboard.press("Escape"); await until(pg, `document.getElementById("d2-step").hidden`);
    await touch("touchStart", [rings[0]]); await hold(pg); await touch("touchEnd", []);
    await tpShown(); eq((await tpMenu()).kind, "touch");
    eq((await pg.innerText(`[data-testid="d2-ctx-tp.step"]`)).split("\n"), [await pg.evaluate("I18N.t('draw2.ctx.tp.step')")]);
    const [bx, by] = await center(pg, '[data-testid="d2-ctx-tp.step"]');
    await pg.touchscreen.tap(bx, by); await tpShown(false); await until(pg, `document.getElementById("d2-step").hidden === false`);
    await pg.fill("#d2-step-text", "+O"); await frames(pg);
    const two = await stRings(); eq(two.length, 3);
    await pg.touchscreen.tap(...two[1]); await frames(pg);
    eq((await stField()).site, 1); eq(await tpDoc(), before, "a tap on a ring makes no operation");
    await shot(pg, "tp11-field-touch");
    const [dx, dy] = await center(pg, "#d2-step-derive"); await pg.touchscreen.tap(dx, dy); await frames(pg);
    await stSame(stGold[1], "touch"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  await step("step field by pen: barrel button on the structure, Apply step..., a pen tap on the second ring, a pen tap on Derive; the page equals the golden, one undo", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y, barrel = false) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : barrel ? "right" : "left", buttons: type === "mousePressed" ? (barrel ? 2 : 1) : 0, clickCount: 1 });
    const tap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const before = await stOpen();
    await stMenuKey(); await pg.keyboard.type("+O");
    const rings = await stRings(); await pg.keyboard.press("Escape"); await until(pg, `document.getElementById("d2-step").hidden`);
    await pen("mouseMoved", ...rings[0], true); await pen("mousePressed", ...rings[0], true); await tpShown(); eq((await tpMenu()).kind, "pen"); await pen("mouseReleased", ...rings[0], true);
    await tap(...await center(pg, '[data-testid="d2-ctx-tp.step"]')); await tpShown(false); await until(pg, `document.getElementById("d2-step").hidden === false`);
    await pg.fill("#d2-step-text", "+O"); await frames(pg);
    await tap(...(await stRings())[1]); await frames(pg);
    eq((await stField()).site, 1); eq(await tpDoc(), before, "a tap on a ring makes no operation");
    await tap(...await center(pg, "#d2-step-derive")); await frames(pg);
    await stSame(stGold[1], "pen"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  await step("step field: a mass shift filters too (+15.99 lists the same two rows with their shifts), a row is picked by a tap and gives n-oxidation; with the pathway features off the menu has no such item", async () => {
    const before = await stOpen();
    await stMenuKey(); await pg.keyboard.type("+15.99"); await frames(pg);
    eq((await stField()).rows.map(r => [r.name, r.mass]), [["hydroxylation", "+15.9949"], ["n-oxidation", "+15.9949"]]);
    await pg.click("#d2-step-list li:nth-child(2)"); await frames(pg);
    eq((await stField()).step, "n-oxidation");
    await pg.click("#d2-step-derive"); await frames(pg); await stSame(stGold[2], "pick");
    await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
    await pg.evaluate("window.MZDRAW.set('pathway.derive=off')");
    const at = (await stRings())[0] ?? null; eq(at, null, "no ring with the field closed");
    await pg.mouse.click(...(await tpAtom()), { button: "right" }); await tpShown();
    assert(!(await tpMenu()).ids.includes("tp.step"), "no Apply step while the setting is off");
    await pg.keyboard.press("Escape"); await tpShown(false);
  });
  await step("step field by keyboard: Ctrl+Alt+Z, A, D and Y typed in the open input (AltGr arrives as Ctrl and Alt) are not the drawing's undo, select-all, duplicate or redo: the document is unchanged and the field still takes text, a bracket key and Escape", async () => {
    const before = await stOpen();
    await stMenuKey(); await pg.keyboard.type("+O"); await frames(pg);
    for (const k of ["Control+Alt+z", "Control+Alt+a", "Control+Alt+d", "Control+Alt+y", "Control+Alt+Shift+z"]) { await pg.keyboard.press(k); await frames(pg); eq(await tpDoc(), before, k); eq((await stField()).open, true, k); }
    eq(await pg.inputValue("#d2-step-text"), "+O");
    eq((await stField()).rows.map(r => r.name), ["hydroxylation", "n-oxidation"]);
    await pg.keyboard.press("Control+Alt+]"); await frames(pg); eq((await stField()).site, 1);   // the bracket keys of AltGr are still the field's
    await pg.keyboard.press("Escape"); await until(pg, `document.getElementById("d2-step").hidden`); eq(await tpDoc(), before);
  });
  // colour-selection: a part of the drawing is selected and a colour is clicked (the toolbar flyout, the field for a typed colour, the context
  // menu). The module judges and applies it as one undo step; the page equals the goldens of tests/data/log/colour.json after each way
  const clGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/colour.json"), "utf8")).cases;
  const clOpen = async () => { await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), clGold[0].request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 4 }); return tpDoc(); };
  const clSame = async (gold, what) => { eq(await tpDoc(), gold.out.mzdraw, what + ": document"); eq(await tpSvg(), gold.out.svg, what + ": picture"); };
  /** the pixel of the oxygen of the drawing (its label in the display list) */
  const clOxygen = async () => {
    const d = await pg.evaluate("Array.from(window.MZDRAW.scene())"), t = await pg.evaluate("Array.from(window.MZDRAW.strings())"), b = await pg.locator("#d2-canvas").boundingBox();
    for (let i = 0; i < d.length;) { const op = d[i]; if (op === 2 && t[d[i + 5]] === "O") return [b.x + d[i + 1], b.y + d[i + 2]]; i += op === 1 ? 7 : op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5; }
    throw new Error("no oxygen in the display list");
  };
  await step("colour by keyboard: select all (Ctrl+A), reach the Colour flyout of the toolbar by the arrow key, Enter on Red; the page equals the golden, the name is text, the colour in use is pressed, one undo; Automatic gives the element colours back", async () => {
    const before = await clOpen();
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await until(pg, `${STATE}.selected > 0`);
    await reveal(pg, '[data-testid="d2-colour-red"]');
    // the name of each colour is text, not colour only
    eq(await pg.locator("#d2-colour-list .txt").allInnerTexts(), ["Automatic", "Black", "Red", "Orange", "Yellow", "Green", "Teal", "Blue", "Purple", "Magenta", "Brown", "Grey"]);
    await pg.focus('[data-testid="d2-colour-red"]'); await pg.keyboard.press("Enter"); await frames(pg);
    await clSame(clGold[2], "keyboard, palette");
    eq(await pg.getAttribute('[data-testid="d2-colour-red"]', "aria-pressed"), "true");
    eq(await pg.innerText("#d2-colour-note"), "Colour set: Red.");
    await shot(pg, "colour-flyout"); await shotEl(pg, "#d2-fly-colour", "colour-flyout-el");
    await pg.keyboard.press("Escape"); await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
    // Automatic takes the colour away again: the document is as it was before the first colour
    await pg.keyboard.press("Control+y"); await clSame(clGold[2], "redo");
    await reveal(pg, '[data-testid="d2-colour-auto"]'); await pg.focus('[data-testid="d2-colour-auto"]'); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await tpDoc(), before); eq(await pg.getAttribute('[data-testid="d2-colour-auto"]', "aria-pressed"), "true");
  });
  await step("colour by keyboard, typed: the focused atom (Home) takes #0F8 from the field and Enter; the page equals the golden; a word that is no colour is refused with its text and changes nothing", async () => {
    const before = await clOpen();
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await until(pg, `${STATE}.focus === 1`);
    await fillIn(pg, "#d2-colour-hex", "red"); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await tpDoc(), before); eq(await pg.getAttribute("#d2-colour-hex", "aria-invalid"), "true");
    eq(await pg.innerText("#d2-colour-note"), await pg.evaluate("I18N.t('error.draw2.colour')"));
    await pg.fill("#d2-colour-hex", "#0F8"); await pg.keyboard.press("Enter"); await frames(pg);
    await clSame(clGold[3], "typed");
    eq(await pg.inputValue("#d2-colour-hex"), "");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
    // nothing selected, nothing focused: the word says so
    const area = await pg.locator("#d2-canvas").boundingBox(); await pg.mouse.click(area.x + 12, area.y + area.height - 12); await frames(pg);
    await pg.keyboard.press("Escape");
    await fillIn(pg, "#d2-colour-hex", "#d00000"); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await tpDoc(), before); eq(await pg.innerText("#d2-colour-note"), await pg.evaluate("I18N.t('error.draw2.colourNone')"));
  });
  await step("colour: the mono style does not erase an explicit colour (the page equals the golden picture), and the files with no place for colours say what they left out", async () => {
    await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(text); m.set("style.colour=mono"); }, clGold[1].out.mzdraw);
    await frames(pg); eq(await tpSvg(), clGold[1].out.svg);
    await pg.evaluate("window.MZDRAW.set('style.colour=element')");
    eq(await pg.evaluate("window.MZDRAW.colours_lost('molfile')"), 4); eq(await pg.evaluate("window.MZDRAW.colours_lost('cdxml')"), 0); eq(await pg.evaluate("window.MZDRAW.colours_lost('svg')"), 0);
    await saveAs(pg, "#d2-ex-molfile"); await until(pg, `document.getElementById("d2-ex-note").textContent.includes("colours")`);
    eq(await pg.innerText("#d2-ex-note"), "This format has no place for colours: 4 atoms, bonds and objects are written without theirs.");
  });
  await step("colour by mouse: right-click the oxygen, the group Colour, Blue; the page equals the golden, the item that is in use is checked, one undo", async () => {
    const before = await clOpen(), at = await clOxygen();
    await pg.mouse.click(...at, { button: "right" }); await tpShown();
    assert((await tpMenu()).ids.includes("colour.blue") && (await tpMenu()).ids.includes("colour.auto") && (await tpMenu()).ids.includes("colour.custom"), "the colour items");
    await pg.click('[data-testid="d2-ctx-edit.colour"]'); await pg.click('[data-testid="d2-ctx-colour.blue"]'); await tpShown(false); await frames(pg);
    await clSame(clGold[4], "mouse");
    await pg.mouse.click(...at, { button: "right" }); await tpShown(); await pg.click('[data-testid="d2-ctx-edit.colour"]');
    eq(await pg.getAttribute('[data-testid="d2-ctx-colour.blue"]', "aria-checked"), "true");
    // Custom... gives the keyboard to the field of the flyout
    await pg.click('[data-testid="d2-ctx-colour.custom"]'); await tpShown(false); await until(pg, `document.activeElement.id === "d2-colour-hex"`);
    await pg.keyboard.press("Escape"); await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  /** the Colour flyout of the toolbar open (a tap on its opener when it is shut: one tap toggles it) */
  const clFly = async tap => { const red = '[data-testid="d2-colour-red"]'; if (await pg.isVisible(red)) return; await reveal(pg, '[data-testid="d2-colour"]'); await tap(...await center(pg, '[data-testid="d2-colour"]')); await until(pg, `!document.getElementById("d2-fly-colour").hidden`); };
  await step("colour by touch: long press the oxygen, tap Colour, tap Blue; the page equals the golden, one undo", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const before = await clOpen(), at = await clOxygen();
    await touch("touchStart", [at]); await hold(pg); await touch("touchEnd", []);
    await tpShown(); eq((await tpMenu()).kind, "touch");
    await pg.touchscreen.tap(...await center(pg, '[data-testid="d2-ctx-edit.colour"]'));
    await pg.touchscreen.tap(...await center(pg, '[data-testid="d2-ctx-colour.blue"]')); await tpShown(false); await frames(pg);
    await clSame(clGold[4], "touch"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
    // the flyout of the toolbar by touch: select all by the keyboard-free route is the toolbar's Select all, then a tap on Red
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a");
    await clFly((x, y) => pg.touchscreen.tap(x, y));
    const box = await pg.locator('[data-testid="d2-colour-red"]').boundingBox(); assert(box.height >= 40, "a finger-size swatch: " + box.height);
    await shot(pg, "colour-flyout-touch");
    await pg.touchscreen.tap(...await center(pg, '[data-testid="d2-colour-red"]')); await frames(pg);
    await clSame(clGold[2], "touch, toolbar");
    await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  await step("colour by pen: barrel button on the oxygen, Colour, Blue; a pen tap on Red of the flyout after Select all; the page equals the goldens, one undo each", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y, barrel = false) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : barrel ? "right" : "left", buttons: type === "mousePressed" ? (barrel ? 2 : 1) : 0, clickCount: 1 });
    const tap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const before = await clOpen(), at = await clOxygen();
    await pen("mouseMoved", ...at, true); await pen("mousePressed", ...at, true); await tpShown(); eq((await tpMenu()).kind, "pen"); await pen("mouseReleased", ...at, true);
    await tap(...await center(pg, '[data-testid="d2-ctx-edit.colour"]')); await tap(...await center(pg, '[data-testid="d2-ctx-colour.blue"]')); await tpShown(false); await frames(pg);
    await clSame(clGold[4], "pen"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a");
    await clFly(tap); await tap(...await center(pg, '[data-testid="d2-colour-red"]')); await frames(pg);
    await clSame(clGold[2], "pen, toolbar"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  // mass-label-ui: the mass-label choice of a scheme (document field `labels`, operation `doc.labels`). The items of the canvas menu choose the mode and
  // the adduct; the module writes the field and the labels in one undo step; the page equals the goldens of tests/data/log/mass-label-ui.json
  const mlGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/mass-label-ui.json"), "utf8")).values;
  const mlOpen = async () => { await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: text, out: "mzdraw" }))); }, mlGold[0].request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 9 }); return tpDoc(); };
  const mlItem = id => `[data-testid="d2-ctx-${id}"]`;
  const mlLabels = () => pg.evaluate("JSON.parse(window.MZDRAW.state()).labels");
  await step("mass labels by mouse: right-click the canvas, the group Label mode, delta+mass, then the group Label adduct; the page equals the goldens, one undo each; the button says, for assistive tools, what the mode means", async () => {
    const before = await mlOpen(), area = await pg.locator("#d2-canvas").boundingBox(), at = [area.x + 12, area.y + area.height - 12];
    eq((await mlLabels()).mode, "delta"); eq((await mlLabels()).own, false);
    const PL = '[data-testid="d2-pathway-label"]';
    eq(await pg.getAttribute(PL, "aria-description"), await pg.evaluate("I18N.t('draw2.labels.now.delta')"));
    await pg.mouse.click(...at, { button: "right" }); await tpShown();
    const ids = (await tpMenu()).ids;
    assert(["pathway.labelmode", "labelmode.delta", "labelmode.mass", "labelmode.delta+mass", "labelmode.name+delta", "pathway.labeladduct", "labeladduct.none", "labeladduct.[M+H]+"].every(i => ids.includes(i)), "the items: " + ids);
    eq(await pg.getAttribute(mlItem("labelmode.delta"), "aria-checked"), "true");
    eq(await pg.getAttribute(mlItem("pathway.labeladduct"), "aria-disabled"), "true");     // no numbers in the delta mode: no adduct
    eq(await pg.innerText(mlItem("labelmode.delta+mass") + " .n"), await pg.evaluate("I18N.t('draw2.ctx.labelmode.delta+mass')"));
    await pg.click(mlItem("pathway.labelmode")); await pg.click(mlItem("labelmode.mass")); await tpShown(false); await frames(pg);
    eq(await tpSvg(), mlGold[0].out); eq((await mlLabels()).own, true);
    await tool(pg, "undo"); eq(await tpDoc(), before);
    // delta+mass, then the adduct [M+H]+
    await pg.mouse.click(...at, { button: "right" }); await tpShown();
    await pg.click(mlItem("pathway.labelmode")); await pg.click(mlItem("labelmode.delta+mass")); await tpShown(false); await frames(pg);
    await pg.mouse.click(...at, { button: "right" }); await tpShown();
    eq(await pg.getAttribute(mlItem("labelmode.delta+mass"), "aria-checked"), "true");
    await pg.click(mlItem("pathway.labeladduct")); await pg.click(mlItem("labeladduct.[M+H]+")); await tpShown(false); await frames(pg);
    eq(await tpSvg(), mlGold[1].out);
    eq(await pg.getAttribute(PL, "aria-description"), await pg.evaluate("I18N.t('draw2.labels.nowAdduct.delta+mass', { adduct: '[M+H]+' })"));
    await shot(pg, "mass-label-ui-menu");
    // the file keeps the choice: saved, cleared, opened again
    const saved = await tpDoc(); assert(saved.includes('"labels":{"adduct":"[M+H]+","mode":"delta+mass"}'), "the document holds the choice");
    await tool(pg, "undo"); await tool(pg, "undo"); eq(await tpDoc(), before);
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), saved); await frames(pg);
    eq((await mlLabels()).mode, "delta+mass"); eq((await mlLabels()).adduct, "[M+H]+"); eq(await tpSvg(), mlGold[1].out);
  });
  await step("mass labels by keyboard: the Menu key, the group, Enter on the mode; Escape leaves it; the page equals the golden, one undo", async () => {
    const before = await mlOpen();
    await pg.evaluate("window.MZDRAW.pan(0, 500)"); await tool(pg, "select"); await frames(pg);
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Escape"); await pg.keyboard.press("ContextMenu"); await tpShown();
    await pg.focus(mlItem("pathway.labelmode")); await pg.keyboard.press("Enter");
    eq(await pg.getAttribute(mlItem("pathway.labelmode"), "aria-expanded"), "true");
    await pg.focus(mlItem("labelmode.mass")); await pg.keyboard.press("Enter"); await tpShown(false); await frames(pg);
    eq((await mlLabels()).mode, "mass");
    assert((await tpDoc()).includes('"mode":"mass"') && (await tpDoc()).includes('"text":"+15.9949"'), "the keyboard wrote the field and the labels");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  await step("mass labels by touch: long press the canvas, tap the group, tap the mode and the adduct; the page equals the golden, one undo each", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const before = await mlOpen(), area = await pg.locator("#d2-canvas").boundingBox(), at = [area.x + 12, area.y + area.height - 12];
    const menu = async () => { await touch("touchStart", [at]); await hold(pg); await touch("touchEnd", []); await tpShown(); eq((await tpMenu()).kind, "touch"); };
    const tap = (x, y) => pg.touchscreen.tap(x, y);
    await menu(); await tap(...await center(pg, mlItem("pathway.labelmode")));
    const b = await pg.locator(mlItem("labelmode.mass")).boundingBox(); assert(b.height >= 40, "a finger-size item: " + b.height);
    await tap(...await center(pg, mlItem("labelmode.delta+mass"))); await tpShown(false); await frames(pg);
    await menu(); await tap(...await center(pg, mlItem("pathway.labeladduct"))); await tap(...await center(pg, mlItem("labeladduct.[M+H]+"))); await tpShown(false); await frames(pg);
    eq(await tpSvg(), mlGold[1].out);
    await shot(pg, "mass-label-ui-touch");
    await pg.keyboard.press("Control+z"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  await step("mass labels by pen: the barrel button on the canvas, the group, the mode and the adduct; the page equals the golden, one undo each", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y, barrel = false) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : barrel ? "right" : "left", buttons: type === "mousePressed" ? (barrel ? 2 : 1) : 0, clickCount: 1 });
    const tap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const before = await mlOpen(), area = await pg.locator("#d2-canvas").boundingBox(), at = [area.x + 12, area.y + area.height - 12];
    const menu = async () => { await pen("mouseMoved", ...at, true); await pen("mousePressed", ...at, true); await tpShown(); eq((await tpMenu()).kind, "pen"); await pen("mouseReleased", ...at, true); };
    await menu(); await tap(...await center(pg, mlItem("pathway.labelmode"))); await tap(...await center(pg, mlItem("labelmode.delta+mass"))); await tpShown(false); await frames(pg);
    await menu(); await tap(...await center(pg, mlItem("pathway.labeladduct"))); await tap(...await center(pg, mlItem("labeladduct.[M+H]+"))); await tpShown(false); await frames(pg);
    eq(await tpSvg(), mlGold[1].out);
    await shot(pg, "mass-label-ui-pen");
    await pg.keyboard.press("Control+z"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  // the same groups are in the menu of an anchored arrow: the right button, the Menu key (the arrow selected), a long press and the barrel button, on the arrow itself
  const mlArrow = async () => { const d = await pg.evaluate("window.MZDRAW.scene().slice(0, 5)"), b = await pg.locator("#d2-canvas").boundingBox(); return [b.x + d[1] + 3.75 * (d[3] - d[1]), b.y + d[2]]; };
  await step("mass labels on an anchored arrow: its menu has the groups (mouse, keyboard, touch, pen); the page equals the golden after each, one undo each", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const pen = (type, x, y, barrel = false) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : barrel ? "right" : "left", buttons: type === "mousePressed" ? (barrel ? 2 : 1) : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const ways = {
      mouse: { menu: async at => { await pg.mouse.click(...at, { button: "right" }); }, tap: (x, y) => pg.mouse.click(x, y) },
      keyboard: { menu: async at => { await pg.mouse.click(...at); await pg.focus("#d2-canvas"); await pg.keyboard.press("ContextMenu"); }, tap: (x, y) => pg.mouse.click(x, y) },
      touch: { menu: async at => { await touch("touchStart", [at]); await hold(pg); await touch("touchEnd", []); }, tap: (x, y) => pg.touchscreen.tap(x, y) },
      pen: { menu: async at => { await pen("mouseMoved", ...at, true); await pen("mousePressed", ...at, true); await tpShown(); await pen("mouseReleased", ...at, true); }, tap: penTap },
    };
    for (const [way, w] of Object.entries(ways)) {
      const before = await mlOpen(), at = await mlArrow();
      await w.menu(at); await tpShown();
      eq((await tpMenu()).target, "object", way);
      assert((await tpMenu()).ids.includes("labelmode.mass") && (await tpMenu()).ids.includes("labeladduct.[M+H]+"), way + ": the groups are in the menu of the arrow");
      await w.tap(...await center(pg, mlItem("pathway.labelmode"))); await w.tap(...await center(pg, mlItem("labelmode.delta+mass"))); await tpShown(false); await frames(pg);
      await w.menu(await mlArrow()); await tpShown();
      await w.tap(...await center(pg, mlItem("pathway.labeladduct"))); await w.tap(...await center(pg, mlItem("labeladduct.[M+H]+"))); await tpShown(false); await frames(pg);
      eq(await tpSvg(), mlGold[1].out, way);
      if (way === "mouse") await shot(pg, "mass-label-ui-arrow-menu");
      await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+z"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before, way);
    }
  });
  await step("mass labels default: the Preferences hold the mode and the adduct for a scheme with no choice of its own; the scheme's own choice wins; the page equals the golden", async () => {
    await pg.evaluate("window.MZDRAW.set_style('mzlab')"); const before = await mlOpen();
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await until(pg, `!document.getElementById("d2-fly-prefs").hidden`);
    const sel = setting => `#d2-fly-prefs [data-setting="${setting}"]`;
    eq(await pg.locator(sel("pathway.label") + " option").allInnerTexts(), await pg.evaluate("['delta', 'mass', 'delta+mass', 'name+delta'].map(w => I18N.t('draw2.prefs.pathway.label.' + w))"));
    eq(await pg.locator(sel("pathway.adduct") + " option").count(), 8);
    await pg.selectOption(sel("pathway.label"), "delta+mass"); await pg.selectOption(sel("pathway.adduct"), "[M-H]-"); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('pathway.label') + '|' + window.MZDRAW.get('pathway.adduct')"), "delta+mass|[M-H]-");
    eq((await mlLabels()).mode, "delta+mass"); eq((await mlLabels()).own, false);
    await shot(pg, "mass-label-ui-prefs");
    await pg.keyboard.press("Escape"); await until(pg, `document.getElementById("d2-fly-prefs").hidden`);
    // "Label arrows" writes the default for this scheme; the document gets no field (the choice is not the scheme's)
    const PL = '[data-testid="d2-pathway-label"]'; await reveal(pg, PL); await pg.focus(PL); await pg.keyboard.press("Enter"); await frames(pg);
    assert((await tpDoc()).includes("[M-H]-") && !(await tpDoc()).includes('"labels"'), "the default was used, no field written");
    eq(await tpSvg(), mlGold[3].out);
    await tool(pg, "undo"); eq(await tpDoc(), before);
    await pg.evaluate("window.MZDRAW.set('pathway.label=delta'); window.MZDRAW.set('pathway.adduct=none')");
    await tool(pg, "clear");
  });
  // struct-props: the owner chooses which lines stay written under a molecule. A tick of the Check palette goes to the module, which keeps the choice
  // on the molecule in one undo step; the page equals the goldens of tests/data/log/struct-props.json after each way of ticking
  const spGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/struct-props.json"), "utf8")).cases;
  const spPlain = spGold.find(c => c.name.includes("taken back")), spChosen = spGold.find(c => c.name.includes("one tick at a time"));
  const spOpen = async () => { await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), spPlain.out.mzdraw); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 3 }); await setOpen(pg, "#d2-props", true); return tpDoc(); };
  const spSame = async what => { eq(await tpDoc(), spChosen.out.mzdraw, what + ": document"); eq(await tpSvg(), spChosen.out.svg, what + ": picture"); };
  const spBox = key => `[data-testid="d2-props-${key}"]`;
  /** a tap (touch or pen) on the tick of a line, the row scrolled into view first (the palette scrolls) */
  const spTap = async (tap, key) => { await pg.locator(spBox(key)).scrollIntoViewIfNeeded(); await tap(...await center(pg, spBox(key))); await frames(pg); };
  const spTicked = () => pg.evaluate("[...document.querySelectorAll('#d2-props-lines input')].filter(i => i.checked).map(i => i.dataset.key)");
  await step("struct-props by keyboard: with nothing selected the ticks are off and the words say why; select all (Ctrl+A), Space on Formula and on Hydrogen-bond donors; the page equals the golden, each tick is one undo step, the numbers beside the ticks are the module's", async () => {
    const before = await spOpen();
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-props-lines input')].every(i => i.disabled)"), true);
    eq(await pg.innerText("#d2-props-note"), await pg.evaluate("I18N.t('draw2.props.none')"));
    eq(await pg.locator("#d2-props-lines .txt > span:not(.val)").allInnerTexts(), await pg.evaluate("['formula','mw','exact','ea','mz','logp','tpsa','hbd','hba','rotb','heavy'].map(k => I18N.t('draw2.props.line.' + k))"));
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await until(pg, `${STATE}.selected > 0`);
    await until(pg, `!document.querySelector('${spBox("formula")}').disabled`);
    eq(await pg.innerText("#d2-props-note"), "");        // the words for "no molecule" are gone when there is one
    eq(await pg.innerText(`${spBox("exact")} + .txt .val`), "Exact mass 46.0419");
    eq(await pg.innerText(`${spBox("ea")} + .txt .val`), "%C 52.14; %H 13.13; %O 34.73");
    // the method is visible text beside each value (not a tooltip only), the words of the catalog
    eq(await pg.locator("#d2-props-lines .how").allInnerTexts(), await pg.evaluate("['formula','mw','exact','ea','mz','logp','tpsa','hbd','hba','rotb','heavy'].map(k => I18N.t('draw2.props.method.' + k))"));
    assert(await pg.isVisible(`${spBox("logp")} + .txt .how`), "the method of logP is visible");
    await pg.focus(spBox("formula")); await pg.keyboard.press("Space"); await frames(pg);
    eq(await spTicked(), ["formula"]); eq(await pg.innerText("#d2-props-note"), await pg.evaluate("I18N.t('draw2.say.lines', { what: 'formula' })"));
    await pg.focus(spBox("hbd")); await pg.keyboard.press("Space"); await frames(pg);
    eq(await spTicked(), ["formula", "hbd"]);
    await spSame("keyboard");
    await shotEl(pg, "#d2-props", "struct-props-panel"); await shot(pg, "struct-props");
    // the values copied as text: the module's own forms, three of them, the choice of the molecule
    await pg.selectOption("#d2-props-form", "tsv"); await pg.click("#d2-props-copy");
    eq(await pg.evaluate("window.MZDRAW.copy_values('tsv')"), "structure\tname\tvalue\tmethod\nC2H6O\tHBD\t1\tmzlab-mol-hbd\n");
    eq(await pg.evaluate("window.MZDRAW.copy_values('line')"), "C2H6O; HBD 1\n");
    eq(await pg.evaluate("window.MZDRAW.copy_values('text')"), "C2H6O\nHBD: 1 [mzlab-mol-hbd]\n");
    eq(await pg.innerText("#d2-props-note"), await pg.evaluate("I18N.t('draw2.props.copied', { form: I18N.t('draw2.props.form.tsv') })"));
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+z"); eq(await spTicked(), ["formula"]); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
    await pg.keyboard.press("Control+y"); await pg.keyboard.press("Control+y"); await spSame("redo");
    // a tick that is taken away gives the line back; the file that has no place for the lines says so
    await pg.focus(spBox("hbd")); await pg.keyboard.press("Space"); await frames(pg); eq(await spTicked(), ["formula"]);
    eq(await pg.evaluate("window.MZDRAW.captions_lost('molfile')"), 1); eq(await pg.evaluate("window.MZDRAW.captions_lost('cdxml')"), 0);
    await saveAs(pg, "#d2-ex-molfile"); await until(pg, `document.getElementById("d2-ex-note").textContent.includes("lines")`);
    eq(await pg.innerText("#d2-ex-note"), await pg.evaluate("I18N.t('draw2.export.captionsLost', { n: 1 })"));
    await pg.keyboard.press("Escape"); await pg.focus("#d2-canvas");        // the Save as list is left open by a note: close it
  });
  await step("struct-props by touch: select all, tap Formula and Hydrogen-bond donors (a finger-size row); the page equals the golden, one undo each", async () => {
    const before = await spOpen();
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await until(pg, `${STATE}.selected > 0`);
    await until(pg, `!document.querySelector('${spBox("formula")}').disabled`);
    const row = await pg.locator(`${spBox("formula")}`).locator("xpath=..").boundingBox(); assert(row.height >= 40, "a finger-size row: " + row.height);
    const fingerTap = (x, y) => pg.touchscreen.tap(x, y);
    await spTap(fingerTap, "formula"); await spTap(fingerTap, "hbd");
    await spSame("touch"); await shot(pg, "struct-props-touch");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+z"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
  });
  await step("struct-props by pen: a pen tap on Formula and on Hydrogen-bond donors after Select all; the page equals the golden, a refused tick (no molecule) changes nothing", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const tap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const before = await spOpen();
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await until(pg, `${STATE}.selected > 0`);
    await until(pg, `!document.querySelector('${spBox("formula")}').disabled`);
    await spTap(tap, "formula"); await spTap(tap, "hbd");
    await spSame("pen");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+z"); await pg.keyboard.press("Control+z"); eq(await tpDoc(), before);
    // nothing selected, nothing focused: the ticks are off, and a real pen tap on one changes nothing
    const area = await pg.locator("#d2-canvas").boundingBox(); await pg.mouse.click(area.x + 12, area.y + area.height - 12); await frames(pg); await pg.keyboard.press("Escape");
    await until(pg, `document.querySelector('${spBox("formula")}').disabled`);
    await spTap(tap, "formula");
    eq(await tpDoc(), before); eq(await spTicked(), []);
  });
  await ctx.close();

  // text-panel: a text is selected, edited and styled by part (the panel of the page forwards to the module: `text_style`, `text_edit`, `text_input`)
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  const txDoc = '{"format":"mzdraw/1","next":3,"atoms":[],"bonds":[],"objects":[{"id":2,"t":"text","x":0.0,"y":0.0,"text":"Hello world"}]}';
  const txSave = () => pg.evaluate("window.MZDRAW.save('mzdraw')");
  const txState = async () => JSON.parse(await pg.evaluate("window.MZDRAW.state()"));
  const txText = async () => (await txState()).text;
  const txRuns = async () => (JSON.parse(await txSave()).objects.find(o => o.id === 2) || {}).runs || [];
  /** the pixel of the start of the first line of the text, read from the display list (the canvas as a user sees it) */
  const txOrigin = async () => {
    const d = await pg.evaluate("Array.from(window.MZDRAW.scene())"), b = await pg.locator("#d2-canvas").boundingBox();
    for (let i = 0; i < d.length;) { const op = d[i]; if (op === 2 && d[i + 6] === 1) return [b.x + d[i + 1], b.y + d[i + 2]]; i += op === 1 ? 7 : op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : op === 7 ? 13 : 5; }
    throw new Error("no text in the display list");
  };
  const txOpen = async () => { await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), txDoc); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await pg.mouse.click(5, 5); await frames(pg); return txOrigin(); };
  const txShown = async open => { await until(pg, `document.getElementById("d2-textbar").hidden === ${!open}`); await frames(pg); };
  await step("text panel by keyboard: a click selects the text and the panel appears; Enter edits; Shift+arrows select a range; Ctrl+B styles only the range; the shortcuts; typing is one undo step; the panel reads the style from the module; Escape stops", async () => {
    const [ox, oy] = await txOpen(); await txShown(false);
    await pg.mouse.click(ox + 6, oy); await txShown(true);
    eq(await pg.innerText("#d2-text-edit"), "Edit text");
    eq(await pg.getAttribute('#d2-textbar [data-text="b"]', "aria-pressed"), "false");
    const plain = await txSave();
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Enter"); await until(pg, "window.MZDRAW.state().includes('\"editing\":true')");
    eq(await pg.innerText("#d2-text-edit"), "Done");
    eq(await pg.evaluate("document.activeElement.id"), "d2-text-input");
    await pg.keyboard.press("Home"); for (let i = 0; i < 5; i++) await pg.keyboard.press("Shift+ArrowRight");
    let x = await txText(); eq([x.from, x.to, x.len], [0, 5, 11]);
    eq(await pg.innerText("#d2-text-state"), "Text: 5 of 11 characters selected.");
    await shot(pg, "text-panel-range"); await shotEl(pg, "#d2-textbar", "text-panel-bar");
    await pg.keyboard.press("Control+b"); await frames(pg);
    eq((await txRuns()).map(r => [r.t, !!r.b]), [["Hello", true], [" world", false]]);
    eq(await pg.getAttribute('#d2-textbar [data-text="b"]', "aria-pressed"), "true");
    await pg.keyboard.press("Control+Shift+Z".replace("Shift+", "")); await frames(pg);       // Ctrl+Z (the undo keeps its binding while a text is edited)
    eq(await txSave(), plain);
    await pg.keyboard.press("Control+y"); await frames(pg);
    // the mixed range shows "mixed": select all, bold is on some of it
    await pg.keyboard.press("Control+a"); await frames(pg);
    eq(await pg.getAttribute('#d2-textbar [data-text="b"]', "aria-pressed"), "mixed");
    await pg.keyboard.press("Control+b"); await frames(pg); eq((await txRuns()).every(r => r.b), true);
    await pg.keyboard.press("Control+b"); await frames(pg); eq(await txRuns(), []);
    // Ctrl+, and Ctrl+. (the sub and the superscript), Ctrl+I, Ctrl+U on the first character
    await pg.keyboard.press("Home"); await pg.keyboard.press("Shift+ArrowRight");
    for (const k of ["Control+i", "Control+u", "Control+Comma"]) await pg.keyboard.press(k);
    let r = (await txRuns())[0]; eq([r.t, !!r.i, !!r.u, !!r.sub], ["H", true, true, true]);
    await pg.keyboard.press("Control+Period"); r = (await txRuns())[0]; eq([!!r.sub, !!r.sup], [false, true]);
    // typing at the end takes the style before the caret, joins one undo step, and a new line is a break
    await pg.keyboard.press("End"); const styled = await txSave();
    await pg.keyboard.type("!?"); await pg.keyboard.press("Enter"); await pg.keyboard.type("ok"); await frames(pg);
    eq(JSON.parse(await txSave()).objects[0].text, "Hello world!?\nok");
    await pg.keyboard.press("Control+z"); await frames(pg); eq(await txSave(), styled);
    await shot(pg, "text-panel-keyboard");
    await pg.keyboard.press("Escape"); await frames(pg);
    eq((await txText()).editing, false); eq(await pg.innerText("#d2-text-edit"), "Edit text");
    // the text is still selected: Escape again clears the selection and the panel goes
    await pg.keyboard.press("Escape"); await txShown(false);
    // the replay of the log of the session is the document of the page (rule 15)
    const log = await pg.evaluate("window.MZDRAW.save('log')");
    assert(log.includes('"obj.set"'), "the log holds the text ops");
    const again = await pg.evaluate(([l, d]) => /** @type {any} */ (window).MZDRAW.replay(JSON.stringify({ import: d, log: JSON.parse(l), out: "mzdraw" })), [log, txDoc]);
    eq(again, await txSave());
  });
  await step("text panel by mouse: a drag inside the text selects a range, the buttons, the font, the size and the colour change only that range; a double click selects a word; the font and size lists come from the module", async () => {
    const [ox, oy] = await txOpen();
    await pg.mouse.click(ox + 6, oy); await txShown(true);
    await pg.click("#d2-text-edit"); await until(pg, "window.MZDRAW.state().includes('\"editing\":true')");
    await pg.mouse.move(ox + 1, oy); await pg.mouse.down(); await pg.mouse.move(ox + 70, oy, { steps: 5 }); await pg.mouse.up(); await frames(pg);
    let x = await txText(); eq(x.from, 0); assert(x.to >= 3 && x.to < 11, "a range by a drag: " + JSON.stringify([x.from, x.to]));
    const to = x.to;
    await pg.click('#d2-textbar [data-text="i"]'); await frames(pg);
    eq((await txRuns()).map(r => !!r.i), [true, false]); eq((await txRuns())[0].t.length, to);
    // the lists are the module's
    eq(await pg.locator("#d2-text-font option").allInnerTexts(), ["Default font", "Arial", "Helvetica", "Times New Roman", "Courier New", "Georgia", "Verdana"]);
    eq(await pg.locator("#d2-text-size option").allInnerTexts(), ["50 %", "75 %", "100 %", "125 %", "150 %", "200 %", "300 %", "400 %"]);
    await pg.selectOption("#d2-text-font", "courier"); await pg.selectOption("#d2-text-size", "150"); await frames(pg);
    let r = (await txRuns())[0]; eq([r.font, r.sz], ["Courier New", 1.5]);
    eq(await pg.inputValue("#d2-text-font"), "courier"); eq(await pg.inputValue("#d2-text-size"), "150");
    // the colour: the palette of the module, each with its name as text
    await pg.click("#d2-text-colour"); eq(await pg.getAttribute("#d2-text-colour", "aria-expanded"), "true");
    eq((await pg.locator("#d2-text-colours span:not(.sw)").allInnerTexts()).slice(0, 3), ["Automatic", "Black", "Red"]);
    await shot(pg, "text-panel-colour");
    await pg.click('[data-testid="d2-text-colour-red"]'); await frames(pg);
    eq((await txRuns())[0].color, "#d00000"); eq((await txRuns())[1].color, undefined);
    eq(await pg.getAttribute("#d2-text-colours", "hidden"), "");
    await shot(pg, "text-panel-mouse");
    // a double click selects the word under it; one undo step per button
    await pg.mouse.dblclick(ox + 3, oy); await frames(pg);
    x = await txText(); assert(x.from === 0 && x.to === 5, "the word: " + JSON.stringify([x.from, x.to]));
    for (let i = 0; i < 4; i++) await pg.keyboard.press("Control+z");
    eq(await txRuns(), []);
  });
  await step("text panel by touch: a tap selects, the Edit button edits, a drag with a finger selects a range, a tap on Bold styles only it; the controls are finger-size", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const [ox, oy] = await txOpen();
    await pg.touchscreen.tap(ox + 6, oy); await txShown(true);
    for (const sel of ["#d2-text-edit", '#d2-textbar [data-text="b"]', "#d2-text-colour", "#d2-text-font"]) { const b = await pg.locator(sel).boundingBox(); assert(b.height >= 36 && b.width >= 36, `${sel} is finger-size: ${b.width}x${b.height}`); }
    await pg.touchscreen.tap(...await center(pg, "#d2-text-edit")); await until(pg, "window.MZDRAW.state().includes('\"editing\":true')");
    await touch("touchStart", [[ox + 1, oy]]); for (let k = 1; k <= 6; k++) await touch("touchMove", [[ox + 1 + k * 12, oy]]); await touch("touchEnd", []); await frames(pg);
    const x = await txText(); eq(x.from, 0); assert(x.to >= 3 && x.to < 11, "a range by a finger: " + JSON.stringify([x.from, x.to]));
    // (after a drag the emulated touch needs one tap on the bar's own edge before the next tap is a click: a quirk of the emulation, no page code)
    const bar = await pg.locator("#d2-textbar").boundingBox(); await pg.touchscreen.tap(bar.x + 2, bar.y + 2);
    await pg.touchscreen.tap(...await center(pg, '#d2-textbar [data-text="b"]')); await frames(pg);
    const runs = await txRuns(); eq([!!runs[0].b, runs[1] ? !!runs[1].b : null], [true, false]);
    await shot(pg, "text-panel-touch");
    await pg.touchscreen.tap(...await center(pg, "#d2-text-edit")); await frames(pg);
    eq((await txText()).editing, false);
    await pg.keyboard.press("Control+z"); await frames(pg); eq(await txRuns(), []);
  });
  await step("text panel, a cancelled press: a finger press taken away by the system (pointercancel) ends the drag of the range, and a later move over the text does not grow it", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    const [ox, oy] = await txOpen();
    await pg.mouse.click(ox + 6, oy); await txShown(true);
    await pg.click("#d2-text-edit"); await until(pg, "window.MZDRAW.state().includes('\"editing\":true')");
    await touch("touchStart", [[ox + 1, oy]]); await touch("touchMove", [[ox + 20, oy]]);
    await touch("touchCancel", []); await frames(pg);
    const x = await txText(), at = [x.from, x.to];
    await pg.mouse.move(ox + 90, oy, { steps: 4 }); await frames(pg);
    eq([(await txText()).from, (await txText()).to], at);
  });
  await step("text panel by pen: a pen drag selects a range inside the edited text and a pen tap on Subscript sets only it", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" || type === "mouseMoved" ? 1 : 0, clickCount: 1 });
    const tap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const [ox, oy] = await txOpen();
    await tap(ox + 6, oy); await txShown(true);
    await tap(...await center(pg, "#d2-text-edit")); await until(pg, "window.MZDRAW.state().includes('\"editing\":true')");
    await pen("mouseMoved", ox + 1, oy); await pen("mousePressed", ox + 1, oy); for (let k = 1; k <= 5; k++) await pen("mouseMoved", ox + 1 + k * 10, oy); await pen("mouseReleased", ox + 51, oy); await frames(pg);
    const x = await txText(); eq(x.from, 0); assert(x.to >= 2 && x.to < 11, "a range by a pen: " + JSON.stringify([x.from, x.to]));
    await tap(...await center(pg, '#d2-textbar [data-text="sub"]')); await frames(pg);
    const runs = await txRuns(); eq([!!runs[0].sub, runs[1] ? !!runs[1].sub : null], [true, false]);
    await shot(pg, "text-panel-pen");
    await pg.keyboard.press("Control+z"); await frames(pg); eq(await txRuns(), []);
  });
  await step("text preferences: the Text group of the Preferences gives a new text its font and size (a setting of the settings file, replayed by the CLI as `text.font`); a bad value is refused", async () => {
    await pg.evaluate(() => { const m = /** @type {any} */ (window).MZDRAW; m.open('{"format":"mzdraw/1","next":1,"atoms":[],"bonds":[],"objects":[]}'); });
    await tool(pg, "fit"); await tool(pg, "select");
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await until(pg, `!document.getElementById("d2-fly-prefs").hidden`);
    eq(await pg.evaluate("document.querySelector('#d2-fly-prefs fieldset[data-group=\"text\"] > legend').textContent"), "Text");
    eq(await pg.locator('#d2-fly-prefs [data-setting="text.size"] option').allInnerTexts(), ["50 %", "75 %", "100 %", "125 %", "150 %", "200 %", "300 %", "400 %"]);
    await pg.selectOption('#d2-fly-prefs [data-setting="text.font"]', "times"); await pg.selectOption('#d2-fly-prefs [data-setting="text.size"]', "150"); await frames(pg);
    eq(await pg.evaluate("JSON.parse(window.MZDRAW.style()).text"), { font: "times", size: "150" });
    await shot(pg, "text-prefs");
    await pg.keyboard.press("Escape"); await until(pg, `document.getElementById("d2-fly-prefs").hidden`);
    await pg.focus("#d2-canvas"); await pg.keyboard.press("t"); await pg.keyboard.type("CO_2"); await pg.keyboard.press("Enter");
    await pg.mouse.click(cx, cy); await want(pg, { objects: 1 });
    const o = JSON.parse(await txSave()).objects[0];
    eq(o.runs.map(r => [r.t, r.font, r.sz]), [["CO", "Times New Roman", 1.5], ["2", "Times New Roman", 1.5]]);
    // the defaults put back by the reset of the group leave a new text plain
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await until(pg, `!document.getElementById("d2-fly-prefs").hidden`);
    await pg.click('#d2-prefs-text [data-reset="text"]'); await frames(pg);
    eq(await pg.evaluate("JSON.parse(window.MZDRAW.style()).text"), undefined);
    await pg.keyboard.press("Escape");
    eq(await pg.evaluate(() => { try { /** @type {any} */ (window).MZDRAW.set("text.font=comic"); return "no error"; } catch (e) { return String(e).includes("textPref") ? "refused" : String(e); } }), "refused");
  });
  await ctx.close();

  // prefs: the Preferences flyout of the File palette (the gear), built from the module's schema; every option is a setting, so the page equals the goldens
  // of tests/data/log/prefs.json after the keyboard, the touch and the pen way, and the settings are kept and saved
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  const pfGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/prefs.json"), "utf8")).cases;
  const pfSvg = () => pg.evaluate("window.MZDRAW.save('svg')");
  /** the picture equals the golden, or says where it first differs */
  const pfSame = async (gold, what) => { const s = await pfSvg(); let i = 0; while (i < s.length && s[i] === gold[i]) i++; assert(s === gold, `${what}: differs at ${i}: ${JSON.stringify(s.slice(Math.max(0, i - 60), i + 80))} vs ${JSON.stringify(gold.slice(Math.max(0, i - 60), i + 80))}`); };
  const pfOpenDoc = async () => { await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: text, out: "mzdraw" }))); }, pfGold[0].request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); };
  const pfShown = async open => { await until(pg, `document.getElementById("d2-fly-prefs").hidden === ${!open}`); await frames(pg); };
  const pfSel = setting => `#d2-fly-prefs [data-setting="${setting}"]`;
  /** where the centre of a control of the panel is, after the panel has scrolled it into view (a finger or a pen scrolls it by hand) */
  const pfAt = async sel => { await pg.locator(sel).scrollIntoViewIfNeeded(); return center(pg, sel); };
  const pfAria = async () => pg.evaluate("document.querySelector('[data-testid=\"d2-prefs\"]').getAttribute('aria-label')");
  await step("keys (arch-std-06): a letter typed in the SMILES field, the label field or the element field changes nothing on the canvas; with Single-key shortcuts off N on the canvas does nothing and Ctrl+Z still undoes; a key is moved in its field of the Keys part and works; a conflict is refused in words; a finger and a pen draw as before", async () => {
    const doc = () => pg.evaluate("window.MZDRAW.save('mzdraw')"), toolNow = () => pg.evaluate("JSON.parse(window.MZDRAW.state()).tool");
    const openPrefs = async () => { await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await until(pg, `!document.getElementById("d2-fly-prefs").hidden`); };
    const closePrefs = async () => { await pg.keyboard.press("Escape"); await until(pg, `document.getElementById("d2-fly-prefs").hidden`); };
    await pg.evaluate("window.MZDRAW.set_style('mzlab')");
    await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "bond:1");
    await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
    await tool(pg, "select"); await pg.mouse.move(cx, cy, { steps: 2 });         // the pointer over the first atom: a letter on the canvas would set its element
    const start = await doc();
    // a letter typed in a field is the field's: the canvas has no focus, nothing changes there and no tool is picked
    for (const field of ["#d2-text", "#d2-label", "#d2-element"]) {
      await reveal(pg, field); await pg.focus(field); await pg.keyboard.type("N1w"); await frames(pg);
      eq(await doc(), start, field); eq(await toolNow(), "select", field);
      await pg.fill(field, "");
    }
    // on the canvas the same letter is the shortcut: the atom under the pointer becomes a nitrogen; undone
    await pg.focus("#d2-canvas"); await pg.mouse.move(cx + 1, cy, { steps: 2 }); await pg.keyboard.press("n"); await frames(pg);
    assert((await doc()) !== start, "N on the canvas sets the element"); await pg.keyboard.press("Control+z"); eq(await doc(), start);
    // keyboard: the switch in the Keys part of the Preferences, by its focus and Space
    await openPrefs();
    await pg.focus("#d2-keys-single"); eq(await pg.isChecked("#d2-keys-single"), true); await pg.keyboard.press("Space"); await frames(pg);
    eq(await pg.isChecked("#d2-keys-single"), false); eq(await pg.evaluate("window.MZDRAW.get('shortcuts.single_keys')"), "false");
    await pg.evaluate("document.getElementById('d2-keys-list').open = true"); await shot(pg, "arch-std-06-keys");
    await closePrefs();
    // off: N, 1 and W on the canvas do nothing; Ctrl+Z still undoes; the Alt chord still sprouts
    await pg.focus("#d2-canvas"); await pg.mouse.move(cx, cy, { steps: 2 });
    for (const k of ["n", "1", "w", "e"]) { await pg.keyboard.press(k); await frames(pg); eq(await doc(), start, k); eq(await toolNow(), "select", k); }
    await pg.keyboard.press("Alt+o"); await want(pg, { atoms: 3, bonds: 2 });
    await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1 }); eq(await doc(), start);
    // a finger and a pen are no keys: they draw as before with the shortcuts of one key off
    await tool(pg, "bond:1");
    const cdp = await pg.context().newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    await pen("mouseMoved", cx + 200, cy + 120); await pen("mousePressed", cx + 200, cy + 120); await pen("mouseReleased", cx + 200, cy + 120);
    await want(pg, { atoms: 4, bonds: 2 });
    await hold(pg, 800);                                                    // a finger right after a pen is a resting palm
    await pg.touchscreen.tap(cx - 200, cy + 120); await want(pg, { atoms: 6, bonds: 3 });
    await pg.keyboard.press("Control+z"); await pg.keyboard.press("Control+z"); eq(await doc(), start);
    await tool(pg, "select");
    // mouse: the switch back on with a click; the key of nitrogen moved in its field
    await openPrefs();
    await pg.click("#d2-keys-single"); eq(await pg.evaluate("window.MZDRAW.get('shortcuts.single_keys')"), "true");
    await pg.evaluate("document.getElementById('d2-keys-list').open = true");
    const N = '[id="d2-key-element.N"]'; eq(await pg.inputValue(N), "N");
    await pg.fill(N, "ctrl+alt+n"); await pg.press(N, "Tab"); await frames(pg);
    eq(await pg.inputValue(N), "Ctrl+Alt+N"); eq(await pg.evaluate("window.MZDRAW.get('shortcuts.keys.element.N')"), "Ctrl+Alt+N");
    // a conflict is refused in words, with the chord, and nothing changes: V and C on the select tool would leave carbon without a key
    const V = '[id="d2-key-tool.select"]';
    await pg.fill(V, "V C"); await pg.press(V, "Tab"); await frames(pg);
    eq(await pg.getAttribute(V, "aria-invalid"), "true");
    eq(await pg.innerText("#d2-prefs-note"), await pg.evaluate("I18N.t('error.draw2.shortcut', { key: 'C' })"));
    eq(await pg.evaluate("window.MZDRAW.get('shortcuts.keys.tool.select')"), "V");
    await shot(pg, "arch-std-06-keys-refused");
    await closePrefs();
    // the moved key works on the canvas, the old one does nothing; the settings file holds the map
    await pg.focus("#d2-canvas"); await pg.mouse.move(cx, cy, { steps: 2 });
    await pg.keyboard.press("n"); await frames(pg); eq(await doc(), start);
    await pg.keyboard.press("Control+Alt+n"); await frames(pg);
    eq(JSON.parse(await doc()).atoms.map(a => a.el).sort().join(""), "CN");
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.save('settings')")).shortcuts, { map: { "Ctrl+Alt+N": "element.N", N: "" } });
    // back to the defaults: the section leaves the settings file
    await pg.evaluate("window.MZDRAW.set('shortcuts.keys.element.N=N')");
    assert(!(await pg.evaluate("window.MZDRAW.save('settings')")).includes("shortcuts"), "the default keys write no section");
    await pg.keyboard.press("Control+z"); eq(await doc(), start);
    await tool(pg, "clear");
  });
  await step("moved keys in the help: the table Drawing with the keyboard shows a key as the settings leave it, redrawn when a field of the Keys part changes, by keyboard, by mouse and by a finger; the defaults come back as they were", async () => {
    const K = id => pg.evaluate(t => document.querySelector(`[data-testid="${t}"] kbd`)?.textContent ?? null, id);
    const openPrefs = async () => { await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await until(pg, `!document.getElementById("d2-fly-prefs").hidden`); await pg.evaluate("document.getElementById('d2-keys-list').open = true"); };
    const closePrefs = async () => { await pg.keyboard.press("Escape"); await until(pg, `document.getElementById("d2-fly-prefs").hidden`); };
    await pg.evaluate("window.MZDRAW.set_style('mzlab')");
    const all = () => pg.evaluate("[...document.querySelectorAll('#d2-hotkeys kbd')].map(k => k.textContent)"), start = await all();
    eq([await K("d2-hot-atom-alt-o"), await K("d2-hot-bond-1"), await K("d2-hot-atom-shift-3")], ["Alt+O", "1", "Shift+3"]);
    // keyboard: the key of "oxygen as a substituent" typed in its field
    await openPrefs();
    const O = '[id="d2-key-sprout.O"]';
    await pg.focus(O); await pg.keyboard.press("Control+a"); await pg.keyboard.type("ctrl+alt+o"); await pg.keyboard.press("Tab"); await frames(pg);
    eq(await K("d2-hot-atom-alt-o"), "Ctrl+Alt+O");
    // mouse: a second chord for the single bond; a command with no key at all shows none
    const B = '[id="d2-key-tool.bond.1"]', R = '[id="d2-key-ring.3"]';
    await pg.click(B); await pg.fill(B, "1 Ctrl+Alt+B"); await pg.press(B, "Tab"); await frames(pg);
    eq(await K("d2-hot-bond-1"), "1, Ctrl+Alt+B");
    // a finger: a tap on the field of the ring of three, emptied
    await pg.locator(R).scrollIntoViewIfNeeded(); await pg.touchscreen.tap(...await center(pg, R)); await pg.fill(R, ""); await pg.press(R, "Tab"); await frames(pg);
    eq([await K("d2-hot-atom-shift-3"), await K("d2-hot-bond-shift-3")], ["", ""]);
    // the rows the map does not touch are as they were
    eq((await all()).filter((k, i) => k !== start[i]).length, 4);
    await closePrefs();
    await pg.evaluate("(() => { const t = document.getElementById('d2-hotkeys'); for (let n = t; n; n = n.parentElement) if (n.tagName === 'DETAILS') n.open = true; [...t.querySelectorAll('tr')].find(r => r.dataset.testid === 'd2-hot-atom-alt-o').scrollIntoView({ block: 'center' }); })()"); await frames(pg);
    await shot(pg, "shortcuts-shown-help");
    // back to the defaults: the table is what it was
    await pg.evaluate("window.MZDRAW.set_style('mzlab')"); await openPrefs();
    for (const [f, v] of [[O, "Alt+O"], [B, "1"], [R, "Shift+3"]]) { await pg.fill(f, v); await pg.press(f, "Tab"); await frames(pg); }
    eq(await all(), start);
    assert(!(await pg.evaluate("window.MZDRAW.save('settings')")).includes("shortcuts"), "the default keys write no section");
    await closePrefs();
  });
  await step("moved keys in the tooltips: the title and the name of a button that names a key say the key as the settings leave it, written again when the settings change, by keyboard, by mouse and by a finger; a button with no key left names none; the defaults come back", async () => {
    const T = tip => pg.evaluate(t => { const b = document.querySelector(`[data-tip="${t}"]`); return [b.title, b.getAttribute("aria-label")]; }, tip);
    const openPrefs = async () => { await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await until(pg, `!document.getElementById("d2-fly-prefs").hidden`); await pg.evaluate("document.getElementById('d2-keys-list').open = true"); };
    const closePrefs = async () => { await pg.keyboard.press("Escape"); await until(pg, `document.getElementById("d2-fly-prefs").hidden`); };
    await pg.evaluate("window.MZDRAW.set_style('mzlab')");
    const S = "draw2.tool.select.title", B = "draw2.tool.bond.1.title", A = "draw2.tool.arrow.title";
    const [s0, b0, a0] = [await T(S), await T(B), await T(A)];
    eq([s0[0], b0[0]], ["Select and move (V)", "Single bond (1)"]);
    eq(s0[0], s0[1]);
    // keyboard: the key of the select tool typed in its field
    await openPrefs();
    const fS = '[id="d2-key-tool.select"]', fB = '[id="d2-key-tool.bond.1"]', fA = '[id="d2-key-tool.arrow"]';
    await pg.focus(fS); await pg.keyboard.press("Control+a"); await pg.keyboard.type("ctrl+alt+v"); await pg.keyboard.press("Tab"); await frames(pg);
    eq(await T(S), ["Select and move (Ctrl+Alt+V)", "Select and move (Ctrl+Alt+V)"]);
    // mouse: a second chord for the single bond
    await pg.click(fB); await pg.fill(fB, "1 Ctrl+Alt+B"); await pg.press(fB, "Tab"); await frames(pg);
    eq((await T(B))[0], "Single bond (1, Ctrl+Alt+B)");
    // a finger: a tap on the field of the arrow, emptied: the parentheses go
    await pg.locator(fA).scrollIntoViewIfNeeded(); await pg.touchscreen.tap(...await center(pg, fA)); await pg.fill(fA, ""); await pg.press(fA, "Tab"); await frames(pg);
    eq((await T(A))[0], a0[0].replace(/ \(.*\)$/, ""));
    // back to the defaults: the tooltips are what they were
    for (const [f, v] of [[fS, "V"], [fB, "1"], [fA, "Shift+A"]]) { await pg.fill(f, v); await pg.press(f, "Tab"); await frames(pg); }
    eq([await T(S), await T(B), await T(A)], [s0, b0, a0]);
    await closePrefs();
  });
  await step("keys that are off are shown nowhere: with Single-key shortcuts off the menus, the help table and the tooltips show no key of one key and keep the chords with Ctrl or Alt; switched off by keyboard, seen with the mouse and the Menu key, switched on again by a finger; the keys come back as they were", async () => {
    const T = tip => pg.evaluate(t => { const b = document.querySelector(`[data-tip="${t}"]`); return [b.title, b.getAttribute("aria-label")]; }, tip);
    const H = id => pg.evaluate(t => document.querySelector(`[data-testid="${t}"] kbd`)?.textContent ?? null, id);
    const K = id => pg.evaluate(sel => document.querySelector(sel)?.querySelector(".k")?.textContent ?? null, item(id));
    const openPrefs = async () => { await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await until(pg, `!document.getElementById("d2-fly-prefs").hidden`); };
    const closePrefs = async () => { await pg.keyboard.press("Escape"); await until(pg, `document.getElementById("d2-fly-prefs").hidden`); };
    await pg.evaluate("window.MZDRAW.set_style('mzlab')");
    await ring(pg, cx, cy); await tool(pg, "select");
    const S = "draw2.tool.select.title", D = "draw2.tool.duplicate.title", atom = await rightmost(pg);
    const help = () => pg.evaluate("[...document.querySelectorAll('#d2-hotkeys kbd')].map(k => k.textContent)"), help0 = await help(), s0 = await T(S), d0 = await T(D);
    eq([s0[0], d0[0], await H("d2-hot-bond-1"), await H("d2-hot-atom-alt-o")], ["Select and move (V)", "Duplicate the selection (Ctrl+D)", "1", "Alt+O"]);
    // keyboard: the switch off by its focus and Space
    await openPrefs(); await pg.focus("#d2-keys-single"); await pg.keyboard.press("Space"); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('shortcuts.single_keys')"), "false");
    await closePrefs();
    // the tooltips and the names of the buttons: a key of one key is gone, a chord with Ctrl stays
    eq(await T(S), ["Select and move", "Select and move"]); eq(await T(D), d0);
    // the help table: a row of one key draws no key, a row with Alt is as it was
    eq([await H("d2-hot-bond-1"), await H("d2-hot-bond-shift-w"), await H("d2-hot-atom-shift-6"), await H("d2-hot-atom-alt-o"), await H("d2-hot-atom-alt-2")], ["", "", "", "Alt+O", "Alt+2"]);
    // mouse: the menu of an atom shows no key of one key and names none to assistive technology; the keys that are no shortcut of one key stay
    await pg.mouse.click(...atom, { button: "right" }); await shown(pg);
    eq([await K("atom.chg.plus"), await K("atom.chg.minus"), await K("atom.label"), await K("hot.repeat"), await K("edit.copy"), await K("edit.delete")], [null, null, null, null, "Ctrl+C", "Del"]);
    eq(await pg.getAttribute(item("atom.label"), "aria-keyshortcuts"), null);
    await shot(pg, "keys-off-shown-menu");
    await pg.keyboard.press("Escape"); await shown(pg, false);
    // what the menu no longer shows does nothing: the charge key over the atom
    const before = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await pg.focus("#d2-canvas"); await pg.mouse.move(...atom, { steps: 2 }); await pg.keyboard.press("+"); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), before);
    // keyboard: the Menu key on the focused atom shows the same
    await pg.mouse.move(5, 5); await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await until(pg, `${STATE}.focus === 1`);
    await pg.keyboard.press("ContextMenu"); await shown(pg);
    eq([await K("atom.chg.plus"), await K("atom.label"), await K("edit.copy")], [null, null, "Ctrl+C"]);
    await pg.keyboard.press("Escape"); await shown(pg, false); await pg.keyboard.press("Escape");
    // a finger: a tap on the switch turns the keys on again, and every key is shown as it was
    await openPrefs(); await pg.locator("#d2-keys-single").scrollIntoViewIfNeeded(); await pg.touchscreen.tap(...await center(pg, "#d2-keys-single")); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('shortcuts.single_keys')"), "true");
    await closePrefs();
    eq([await T(S), await T(D), await help()], [s0, d0, help0]);
    await pg.mouse.click(...atom, { button: "right" }); await shown(pg);
    eq([await K("atom.chg.plus"), await K("atom.label")], ["+", "L"]);
    await pg.keyboard.press("Escape"); await shown(pg, false);
    assert(!(await pg.evaluate("window.MZDRAW.save('settings')")).includes("shortcuts"), "the default keys write no section");
    await tool(pg, "clear");
  });
  await step("preferences by keyboard: the gear in the File palette opens the panel without blocking the canvas, atom colours toggle to the golden pictures, Escape closes and gives the focus back; the panel is built from the schema", async () => {
    await pfOpenDoc();
    await pfSame(pfGold[0].out.svg, "the default colours");
    eq(await pfAria(), await pg.evaluate("I18N.t('draw2.tool.prefs.title')"));
    assert((await pg.locator('[data-testid="d2-prefs"] svg[data-icon="gear"]').count()) === 1, "a gear icon on a real button");
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await pfShown(true);
    // the groups and the rows are the schema's, in its order, with its texts
    const schema = JSON.parse(await pg.evaluate("window.MZDRAW.settings_schema()"));
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-fly-prefs fieldset[data-group] > legend')].map(l => l.textContent)"), await pg.evaluate(g => g.map(x => I18N.t(x.label)), schema.groups));
    eq(await pg.evaluate("[...document.querySelectorAll('#d2-fly-prefs [data-setting]')].map(e => e.dataset.setting).filter(Boolean)"), schema.prefs.map(p => p.setting));
    eq(await pg.inputValue(pfSel("style.colour")), "element");
    await pg.focus(pfSel("style.colour")); await pg.keyboard.press("ArrowDown"); await frames(pg);
    eq(await pg.inputValue(pfSel("style.colour")), "mono");
    await pfSame(pfGold[1].out.svg, "one colour: the golden picture");
    assert(await pg.evaluate("(() => JSON.parse(window.MZDRAW.style()).style.colour === 'mono')()"), "the setting is in the settings file");
    eq(await pg.inputValue("#d2-style-colour"), "mono", "the style panel shows the same");
    await shot(pg, "prefs-keyboard");
    // the canvas still takes the keyboard: the panel is no modal dialog
    eq(await pg.evaluate("document.getElementById('d2-fly-prefs').getAttribute('aria-modal')"), null);
    await pg.keyboard.press("Escape"); await pfShown(false);
    eq(await pg.evaluate("document.activeElement.dataset.testid"), "d2-prefs");
    // a number of the style, kept and refused in words
    await pg.keyboard.press("Enter"); await pfShown(true);
    await pg.fill(pfSel("style.line_width"), "999"); await pg.press(pfSel("style.line_width"), "Enter"); await until(pg, `document.querySelector('[data-setting="style.line_width"]').getAttribute("aria-invalid") === "true"`);
    eq(await pg.innerText("#d2-prefs-note"), await pg.evaluate("I18N.t('error.draw2.styleValue')"));
    await pg.fill(pfSel("style.line_width"), "2"); await pg.press(pfSel("style.line_width"), "Enter"); await until(pg, "JSON.parse(window.MZDRAW.style()).style.line_width === 2");
    eq(await pg.inputValue("#d2-style-line_width"), "2");
    // the group Display is reset to its defaults: the first golden again, and the line width of the group Style is left alone
    await pg.click('#d2-fly-prefs [data-reset="display"]'); await frames(pg);
    assert((await pfSvg()).includes('stroke-width="2"'), "the other groups are left alone");
    eq(await pg.inputValue(pfSel("style.colour")), "element");
    await pg.click('#d2-fly-prefs [data-reset="style"]'); await frames(pg);
    await pfSame(pfGold[0].out.svg, "all groups reset: the first golden again");
    await pg.keyboard.press("Escape"); await pfShown(false);
  });
  await step("preferences: the theme, the default download and the adducts are settings too; they are kept in the browser, saved in the settings file and come back on the next visit", async () => {
    await pg.click('[data-testid="d2-prefs"]'); await pfShown(true);
    await pg.selectOption(pfSel("ui.theme"), "dark"); await until(pg, "document.documentElement.dataset.theme === 'dark'");
    await pg.selectOption(pfSel("export.default"), "png"); await pg.selectOption(pfSel("export.background"), "none");
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.export_settings()")).default, "png");
    await pg.selectOption(pfSel("display.values"), "formula");
    await pg.locator('#d2-fly-prefs fieldset[data-setting="display.adducts"] input[value="[M+Na]+"]').check(); await frames(pg);
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.style()")).style["display.adducts"], "[M+H]+,[M+Na]+,[M-H]-");
    await shot(pg, "prefs-theme");
    const file = JSON.parse(await pg.evaluate("window.MZDRAW.style()"));
    eq(file.ui, { theme: "dark" }); eq(file.export, { background: "none", default: "png" });
    // a file of a newer version keeps its unknown keys of `ui` and the theme goes with the file
    await pg.evaluate("window.MZDRAW.set_style(JSON.stringify({ format: 'mzdraw-settings/1', style: {}, ui: { theme: 'auto', density: 'tight' } }))");
    await pg.evaluate("window.MZDRAW.set('ui.theme=auto')");
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.style()")).ui, { density: "tight", theme: "auto" });
    await pg.selectOption(pfSel("ui.theme"), "dark");
    const kept = await pg.evaluate("Number(document.documentElement.dataset.d2Style || 0)");
    await until(pg, `Number(document.documentElement.dataset.d2Style || 0) > ${kept}`);
    await pg.reload(); await until(pg, "document.documentElement.dataset.d2Ready === '1'"); await frames(pg);
    eq(await pg.evaluate("document.documentElement.dataset.theme"), "dark", "the theme is kept");
    eq(await pg.evaluate("window.MZDRAW.get('ui.theme')"), "dark");
    await pg.click('[data-testid="d2-prefs"]'); await pfShown(true);
    eq(await pg.inputValue(pfSel("ui.theme")), "dark"); eq(await pg.inputValue(pfSel("export.default")), "svg");     // the settings opened again are those of the file the module wrote last
    await pg.click('#d2-fly-prefs [data-reset="appearance"]'); await until(pg, "document.documentElement.dataset.theme === 'light'");       // the default of the theme is light
    await pg.keyboard.press("Escape");
  });
  await step("preferences by touch: tap the gear, switch the colours and reset the group Display with a finger; the page equals the goldens", async () => {
    await pg.evaluate("window.MZDRAW.set_style('mzlab')"); await pfOpenDoc();
    await pfSame(pfGold[0].out.svg, "picture");
    await pg.touchscreen.tap(...await center(pg, '[data-testid="d2-prefs"]')); await pfShown(true);
    await pg.selectOption(pfSel("style.colour"), "mono"); await frames(pg);
    await pfSame(pfGold[1].out.svg, "one colour");
    await shot(pg, "prefs-touch");
    await pg.touchscreen.tap(...await pfAt('#d2-fly-prefs [data-reset="display"]')); await frames(pg);
    await pfSame(pfGold[0].out.svg, "reset by a tap");
    await pg.touchscreen.tap(...await pfAt("#d2-prefs-close")); await pfShown(false);
    eq(await pg.evaluate("document.activeElement.dataset.testid"), "d2-prefs", "Close gives the focus back to the gear");
  });
  await step("preferences by pen: a pen tap on the gear, on the colours and on the reset of the group Display; the page equals the goldens", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const tap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    await pg.evaluate("window.MZDRAW.set_style('mzlab')"); await pfOpenDoc();
    await tap(...await center(pg, '[data-testid="d2-prefs"]')); await pfShown(true);
    await pg.selectOption(pfSel("style.colour"), "mono"); await frames(pg);
    await pfSame(pfGold[1].out.svg, "one colour");
    await tap(...await pfAt('#d2-fly-prefs [data-reset="display"]')); await frames(pg);
    await pfSame(pfGold[0].out.svg, "reset by a pen tap");
    await shot(pg, "prefs-pen");
    await tap(...await pfAt("#d2-prefs-close")); await pfShown(false);
    eq(await pg.evaluate("document.activeElement.dataset.testid"), "d2-prefs", "Close gives the focus back to the gear");
  });
  await step("display ids (rdkit-compare 4): the Preferences draw the atom and bond ids by keyboard, by touch and by pen; the page equals the golden of display-ids.json and Reset hides them", async () => {
    const idGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/display-ids.json"), "utf8")).cases[0];
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    await pg.evaluate("window.MZDRAW.set_style('mzlab')");
    await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: text, out: "mzdraw" }))); }, idGold.request.import);
    await tool(pg, "fit"); await tool(pg, "select"); await frames(pg);
    // the row is the schema's, with its words in their order and the page's texts
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await pfShown(true);
    eq(await pg.locator(pfSel("display.ids") + " option").allInnerTexts(), await pg.evaluate("['off', 'atoms', 'bonds', 'both'].map(w => I18N.t('draw2.prefs.display.ids.' + w))"));
    eq(await pg.inputValue(pfSel("display.ids")), "off");
    // the keyboard: three steps down from off is both
    await pg.focus(pfSel("display.ids")); for (let i = 0; i < 3; i++) await pg.keyboard.press("ArrowDown"); await frames(pg);
    eq(await pg.inputValue(pfSel("display.ids")), "both"); eq(await pg.evaluate("window.MZDRAW.get('display.ids')"), "both");
    await pfSame(idGold.out.svg, "ids by keyboard");
    await shot(pg, "rdkit-compare-4-display-ids-prefs");
    await pg.keyboard.press("Escape"); await pfShown(false); await shot(pg, "rdkit-compare-4-display-ids-canvas");
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await pfShown(true);
    // a finger: Reset of the group Display hides them, a tap on the row and a choice draws them again
    await pg.touchscreen.tap(...await pfAt('#d2-fly-prefs [data-reset="display"]')); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('display.ids')"), "off");
    await pg.touchscreen.tap(...await pfAt(pfSel("display.ids"))); await pg.selectOption(pfSel("display.ids"), "both"); await frames(pg);
    await pfSame(idGold.out.svg, "ids by touch");
    // a pen: the reset by a pen tap
    await penTap(...await pfAt('#d2-fly-prefs [data-reset="display"]')); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('display.ids')"), "off");
    assert(!(await pfSvg()).includes('fill="#5c5850"'), "no id is drawn once they are off");
    await pg.keyboard.press("Escape"); await pfShown(false);
  });
  await step("display titles (rdkit-compare 5): the Preferences draw each structure's title under it by keyboard, by touch and by pen; the page equals the golden of display-titles.json and Reset hides them", async () => {
    const tGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/display-titles.json"), "utf8")).cases[0];
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    await pg.evaluate("window.MZDRAW.set_style('mzlab')");
    await pg.evaluate(req => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: req.import, log: req.log, out: "mzdraw" }))); }, tGold.request);
    await tool(pg, "fit"); await tool(pg, "select"); await frames(pg);
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await pfShown(true);
    eq(await pg.locator(pfSel("display.titles") + " option").allInnerTexts(), await pg.evaluate("['off', 'on'].map(w => I18N.t('draw2.prefs.display.titles.' + w))"));
    eq(await pg.inputValue(pfSel("display.titles")), "off");
    // the keyboard: one step down from off is on
    await pg.focus(pfSel("display.titles")); await pg.keyboard.press("ArrowDown"); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('display.titles')"), "on");
    await pfSame(tGold.out.svg, "titles by keyboard");
    await shot(pg, "rdkit-compare-5-display-titles-prefs");
    await pg.keyboard.press("Escape"); await pfShown(false); await shot(pg, "rdkit-compare-5-display-titles-canvas");
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await pfShown(true);
    // a finger: Reset of the group Display hides them, a tap on the row and a choice draws them again
    await pg.touchscreen.tap(...await pfAt('#d2-fly-prefs [data-reset="display"]')); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('display.titles')"), "off");
    assert(!(await pfSvg()).includes(">compound 1<"), "no title once they are off");
    await pg.touchscreen.tap(...await pfAt(pfSel("display.titles"))); await pg.selectOption(pfSel("display.titles"), "on"); await frames(pg);
    await pfSame(tGold.out.svg, "titles by touch");
    // a pen: the reset by a pen tap
    await penTap(...await pfAt('#d2-fly-prefs [data-reset="display"]')); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('display.titles')"), "off");
    await pg.keyboard.press("Escape"); await pfShown(false);
  });

  await step("stereo words (arch-std-12): the Preferences say an enhanced-stereo group in words under its structure (the default), as group labels or not at all, by keyboard, by touch and by pen; the page equals the goldens of stereo-words.json and Reset gives the words back", async () => {
    const wGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/stereo-words.json"), "utf8")).cases;
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const SL = "display.stereo_labels";
    await pg.evaluate("window.MZDRAW.set_style('mzlab')");
    await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: text, out: "mzdraw" }))); }, wGold[0].request.import);
    await tool(pg, "fit"); await tool(pg, "select"); await frames(pg);
    // the default: the words under the structure, no label at the centre
    eq(await pg.evaluate(`window.MZDRAW.get('${SL}')`), "words");
    await pfSame(wGold[0].out.svg, "words by default");
    assert((await pfSvg()).includes(">and enantiomer<"), "the words are drawn");
    await shot(pg, "arch-std-12-stereo-words");
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await pfShown(true);
    eq(await pg.locator(pfSel(SL) + " option").allInnerTexts(), await pg.evaluate("['words', 'groups', 'off'].map(w => I18N.t('draw2.prefs.display.stereo_labels.' + w))"));
    eq(await pg.inputValue(pfSel(SL)), "words");
    // the keyboard: one step down from words is groups
    await pg.focus(pfSel(SL)); await pg.keyboard.press("ArrowDown"); await frames(pg);
    eq(await pg.evaluate(`window.MZDRAW.get('${SL}')`), "groups");
    await pfSame(wGold[1].out.svg, "groups by keyboard");
    await shot(pg, "arch-std-12-stereo-words-prefs");
    // a finger: a tap on the row and the choice off draws nothing; the group is still in the SMILES
    await pg.touchscreen.tap(...await pfAt(pfSel(SL))); await pg.selectOption(pfSel(SL), "off"); await frames(pg);
    await pfSame(wGold[2].out.svg, "off by touch");
    eq(await pg.evaluate("window.MZDRAW.save('smiles')"), wGold[2].out.smiles);
    assert(wGold[2].out.smiles.includes("&1:1"), "the group is written whatever the style");
    // a pen: Reset of the group Display gives the words back
    await penTap(...await pfAt('#d2-fly-prefs [data-reset="display"]')); await frames(pg);
    eq(await pg.evaluate(`window.MZDRAW.get('${SL}')`), "words");
    await pfSame(wGold[0].out.svg, "words after the reset by pen");
    await pg.keyboard.press("Escape"); await pfShown(false);
  });

  await step("display cip (rdkit-compare 6): the Preferences draw the CIP labels of the engine cip by keyboard, by touch and by pen; the page equals the golden of cip.json (the glue door) and Reset hides them", async () => {
    const cGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/cip.json"), "utf8")).values[0];
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    await pg.evaluate("window.MZDRAW.set_style('mzlab')");
    await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: text, out: "mzdraw" }))); }, cGold.request.import);
    await tool(pg, "fit"); await tool(pg, "select"); await frames(pg);
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await pfShown(true);
    eq(await pg.locator(pfSel("display.cip") + " option").allInnerTexts(), await pg.evaluate("['off', 'on'].map(w => I18N.t('draw2.prefs.display.cip.' + w))"));
    eq(await pg.inputValue(pfSel("display.cip")), "off");
    // the keyboard: one step down from off is on; the page has the engine, so its picture is the glue door's
    await pg.focus(pfSel("display.cip")); await pg.keyboard.press("ArrowDown"); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('display.cip')"), "on");
    await pfSame(cGold.out, "labels by keyboard");
    await shot(pg, "rdkit-compare-6-display-cip-prefs");
    await pg.keyboard.press("Escape"); await pfShown(false); await shot(pg, "rdkit-compare-6-display-cip-canvas");
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await pfShown(true);
    // a finger: Reset of the group Display hides them, a tap on the row and a choice draws them again
    await pg.touchscreen.tap(...await pfAt('#d2-fly-prefs [data-reset="display"]')); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('display.cip')"), "off");
    assert(!(await pfSvg()).includes(">(S)<"), "no label once they are off");
    await pg.touchscreen.tap(...await pfAt(pfSel("display.cip"))); await pg.selectOption(pfSel("display.cip"), "on"); await frames(pg);
    await pfSame(cGold.out, "labels by touch");
    // a pen: the reset by a pen tap
    await penTap(...await pfAt('#d2-fly-prefs [data-reset="display"]')); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('display.cip')"), "off");
    await pg.keyboard.press("Escape"); await pfShown(false);
  });

  await step("cip refused (pin-bump-4): a structure past the work limit of the engine cip gets no label, and the live line says so once display.cip is on (keyboard); off again, the note is gone", async () => {
    // eight joined copies of an amide with two drawn centres and two drawn double bonds: refused by the engine at its stage `sites`
    const chain = "CC(C)/C=C/C(=O)N[C@H]1CC[C@H](CC1)/C=C/C".repeat(8);
    await pg.evaluate("window.MZDRAW.set_style('mzlab')");
    await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: text, out: "mzdraw" }))); }, chain);
    await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: 136 });
    eq(await pg.evaluate("window.MZDRAW.cip_notes()"), "[]");                 // off: nothing is asked, nothing is said
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter"); await pfShown(true);
    await pg.focus(pfSel("display.cip")); await pg.keyboard.press("ArrowDown"); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('display.cip')"), "on");
    const note = await pg.evaluate("I18N.t('draw2.export.cipTooComplex', { n: 1 })");
    await until(pg, `document.getElementById("d2-live").textContent === ${JSON.stringify(note)}`);
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.cip_notes()")), [["draw2.export.cipTooComplex", 1]]);
    assert(!/>\((R|S|E|Z)\)</.test(await pfSvg()), "a refused structure has no label");
    // off again by the keyboard: no note is left
    await pg.focus(pfSel("display.cip")); await pg.keyboard.press("ArrowUp"); await frames(pg);
    eq(await pg.evaluate("window.MZDRAW.get('display.cip')"), "off");
    eq(await pg.evaluate("window.MZDRAW.cip_notes()"), "[]");
    await pg.keyboard.press("Escape"); await pfShown(false);
  });

  await step("structure grid (rdkit-compare 8): five named structures are put in a grid with their legends by the button, with the keyboard, by touch and by pen; one undo step, the drawing equals the golden of grid.json, a second press says it is done", async () => {
    const gGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/grid.json"), "utf8")).cases.find(c => c.name.startsWith("the page's button"));
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const save = () => pg.evaluate("window.MZDRAW.save('mzdraw')");
    const BT = '[data-testid="d2-structure-grid"]';
    await pg.evaluate("window.MZDRAW.set_style('mzlab')"); await pg.evaluate("window.MZDRAW.set('display.titles=on')");
    // the drawing the CLI imports, opened as a document (with the same ids)
    await pg.evaluate(text => { const m = /** @type {any} */ (window).MZDRAW; m.open(m.replay(JSON.stringify({ import: text, out: "mzdraw" }))); }, gGold.request.import);
    await tool(pg, "fit"); await tool(pg, "select"); await frames(pg);
    const start = await save();
    // the keyboard: select all, the button reached by its focus, Enter
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await frames(pg);
    await reveal(pg, BT); await pg.focus(BT); await pg.keyboard.press("Enter"); await frames(pg);
    eq(await save(), gGold.out.mzdraw);
    eq(await pg.evaluate("window.MZDRAW.save('svg')"), gGold.out.svg);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.grid')"));
    await tool(pg, "fit"); await frames(pg); await shot(pg, "rdkit-compare-8-grid-canvas");
    await tool(pg, "undo"); eq(await save(), start, "one undo step");
    // a finger: nothing selected, the button tapped
    await tool(pg, "select"); await pg.keyboard.press("Escape"); await frames(pg);
    await reveal(pg, BT); await pg.touchscreen.tap(...await pfAt(BT)); await frames(pg);
    eq(await save(), gGold.out.mzdraw);
    await shot(pg, "rdkit-compare-8-grid-touch");
    // a pen: a second press changes nothing and says so (no new undo step)
    await reveal(pg, BT); await penTap(...await pfAt(BT)); await frames(pg);
    eq(await save(), gGold.out.mzdraw);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.gridDone')"));
    await tool(pg, "undo"); eq(await save(), start);
    await pg.evaluate("window.MZDRAW.set('display.titles=off')");
  });

  await step("structure grid, the free objects (rdkit-compare 8 follow-ups): the page says the free texts the grid leaves, one in the singular and two in the plural, when the structures move and when nothing moves, by keyboard, by touch and by pen; the drawing equals the golden of grid.json", async () => {
    const cases = JSON.parse(readFileSync(path.join(root, "tests/data/log/grid.json"), "utf8")).cases;
    const g = name => cases.find(c => c.name === name);
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const BT = '[data-testid="d2-structure-grid"]';
    const open = async c => { await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), c.request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); };
    const said = (key, n) => pg.evaluate(([k, n]) => /** @type {any} */ (window).I18N.t(k, { n }), [key, n]);
    const check = async (c, key, n) => {
      eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), c.out.mzdraw);
      eq(await pg.innerText("#d2-live"), await said(key, n));
    };
    // the keyboard: the grid laid out, one free text by it: nothing moves, one is said
    let c = g("the page line: one free text by the laid-out grid, nothing moves");
    await open(c); await reveal(pg, BT); await pg.focus(BT); await pg.keyboard.press("Enter"); await frames(pg);
    await check(c, "draw2.say.gridDoneLeft", 1);
    // a finger: two free texts, nothing moves, the plural
    c = g("the page line: two free texts by the laid-out grid, nothing moves");
    await open(c); await reveal(pg, BT); await pg.touchscreen.tap(...await pfAt(BT)); await frames(pg);
    await check(c, "draw2.say.gridDoneLeft", 2);
    // a pen: the structures move, one free text stays and is said
    c = g("the page line: one free text by a structure that moves");
    await open(c); await reveal(pg, BT); await penTap(...await pfAt(BT)); await frames(pg);
    await check(c, "draw2.say.gridLeft", 1);
    await shot(pg, "rdkit-compare-8-grid-left");
    // the keyboard again: two free texts stay, the plural
    c = g("the page line: two free texts by a structure that moves");
    await open(c); await reveal(pg, BT); await pg.focus(BT); await pg.keyboard.press("Enter"); await frames(pg);
    await check(c, "draw2.say.gridLeft", 2);
  });

  await step("reaction and dative SMILES (rdkit-compare 7): a reaction SMILES typed in Add a structure is drawn with its arrow, plus signs and agent, by keyboard, by touch and by pen; a dative SMILES gives dative bonds", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    const kinds = d => (d.objects || []).map(o => o.t).sort();
    const reaction = "CC(=O)O.OCC>[H+]>CC(=O)OCC.O";
    const fresh = async () => { await tool(pg, "clear"); await want(pg, { atoms: 0, objects: 0 }); };
    // the keyboard: the text typed, the Add button reached by its focus, Enter
    await fresh();
    await reveal(pg, "#d2-text"); await pg.focus("#d2-text"); await pg.keyboard.type(reaction);
    await pg.focus("#d2-add"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 15 });
    eq(kinds(await doc()), ["arrow", "plus", "plus"]);
    await tool(pg, "fit"); await frames(pg); await shot(pg, "rdkit-compare-7-reaction-smiles");
    // a finger: a dative SMILES, the Add button tapped
    await fresh();
    await pg.fill("#d2-text", "[NH3]->[Pd](Cl)(Cl)<-[NH3]");
    await pg.touchscreen.tap(...await pfAt("#d2-add")); await want(pg, { atoms: 5 });
    eq((await doc()).bonds.filter(b => b.k === "dative").length, 2);
    await tool(pg, "fit"); await frames(pg); await shot(pg, "rdkit-compare-7-dative-smiles");
    // a pen: a dative bond inside a reaction
    await fresh();
    await pg.fill("#d2-text", "[Cu+2].N>>N->[Cu+2]");
    await penTap(...await pfAt("#d2-add")); await want(pg, { atoms: 4 });
    const d = await doc();
    eq([kinds(d).filter(k => k === "arrow").length, d.bonds.filter(b => b.k === "dative").length], [1, 1]);
    // a reaction line with a CXSMILES tail: drawn, and the note says the tail was not read
    await fresh();
    await pg.fill("#d2-text", "C[C@H](O)F>>CC |&1:1|"); await pg.click("#d2-add"); await want(pg, { atoms: 6 });
    const tail = await pg.evaluate(() => globalThis.I18N.t("draw2.import.reactionTail", { n: 1 }));
    assert((await pg.innerText("#d2-note")).includes(tail), "the note of the tail");
    // a line that is neither is refused with its key and draws nothing
    await fresh();
    await pg.fill("#d2-text", "CC>CO"); await pg.click("#d2-add"); await frames(pg);
    eq((await doc()).atoms || [], []);
    await fresh();
  });

  await step("enhanced-stereo groups (rdkit-compare 3 part 2): a CXSMILES with groups typed in Add a structure is drawn with its group labels, by keyboard, by touch and by pen; all absolute draws none; the SMILES with its groups equals the golden of stereo-groups.json", async () => {
    const cases = JSON.parse(readFileSync(path.join(root, "tests/data/log/stereo-groups.json"), "utf8")).cases;
    const g = name => cases.find(c => c.name.startsWith(name));
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const svg = () => pg.evaluate("window.MZDRAW.save('svg')");
    const fresh = async () => { await tool(pg, "clear"); await want(pg, { atoms: 0, objects: 0 }); };
    // the keyboard: the text typed, the Add button reached by its focus, Enter
    let c = g("an and and an or group");
    await fresh(); await reveal(pg, "#d2-text"); await pg.fill("#d2-text", ""); await pg.focus("#d2-text"); await pg.keyboard.type(c.request.import);
    await pg.focus("#d2-add"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 6 });
    eq(await pg.evaluate("window.MZDRAW.save('smiles')"), c.out.smiles);   // the groups, in the CXSMILES tail (the page numbers its ids from its own counter)
    let s = await svg(); eq([s.includes(">and1<"), s.includes(">or1<")], [true, true]);
    await tool(pg, "fit"); await frames(pg); await shot(pg, "rdkit-compare-3-stereo-groups");
    // a finger: abs beside an and group, both drawn
    c = g("abs beside an and group");
    await fresh(); await pg.fill("#d2-text", c.request.import); await pg.touchscreen.tap(...await pfAt("#d2-add")); await want(pg, { atoms: 6 });
    eq(await pg.evaluate("window.MZDRAW.save('smiles')"), c.out.smiles);   // the groups, in the CXSMILES tail (the page numbers its ids from its own counter)
    s = await svg(); eq([s.includes(">abs<"), s.includes(">and1<")], [true, true]);
    // a pen: all absolute, no label
    c = g("all absolute");
    await fresh(); await pg.fill("#d2-text", c.request.import); await penTap(...await pfAt("#d2-add")); await want(pg, { atoms: 6 });
    eq(await pg.evaluate("window.MZDRAW.save('smiles')"), c.out.smiles);   // the groups, in the CXSMILES tail (the page numbers its ids from its own counter)
    s = await svg(); eq([s.includes(">abs<"), s.includes(">and1<")], [false, false]);
    await fresh();
  });

  await step("KET stereo labels (arch-std-19): a KET file whose atom has stereoLabel is added by keyboard, by touch and by pen; the group is kept and written back (KET, SMILES), a number is compacted, no group is assumed without a label, and a label on an atom that is no centre is said in the import note", async () => {
    const file = JSON.parse(readFileSync(path.join(root, "tests/data/log/ket-stereo.json"), "utf8"));
    const g = name => file.cases.find(c => c.name.startsWith(name));
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const fresh = async () => { await tool(pg, "clear"); await want(pg, { atoms: 0, objects: 0 }); };
    const labels = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('ket')")).mol0.atoms.map(a => a.stereoLabel || "");
    const groups = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).atoms.map(a => a.stg || "");
    // the keyboard: the file in the field, the Add button reached by its focus, Enter
    let c = g("a KET atom with stereoLabel &1");
    await fresh(); await reveal(pg, "#d2-text"); await pg.fill("#d2-text", c.request.import);
    await pg.focus("#d2-add"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 5 });
    eq(await groups(), ["and1", "", "", "", ""]); eq(await labels(), ["&1", "", "", "", ""]);
    eq(await pg.evaluate("window.MZDRAW.save('smiles')"), c.out.smiles);
    await tool(pg, "fit"); await frames(pg); await shot(pg, "arch-std-19-ket-stereo");
    // a finger: or7 is read as or1 (the numbers are compacted)
    c = g("stereoLabel or7");
    await fresh(); await pg.fill("#d2-text", c.request.import); await pg.touchscreen.tap(...await pfAt("#d2-add")); await want(pg, { atoms: 5 });
    eq(await groups(), ["or1", "", "", "", ""]); eq(await labels(), ["or1", "", "", "", ""]);
    // a pen: a wedged centre without a label gets no group
    c = g("a wedged centre without stereoLabel");
    await fresh(); await pg.fill("#d2-text", c.request.import); await penTap(...await pfAt("#d2-add")); await want(pg, { atoms: 5 });
    eq(await groups(), ["", "", "", "", ""]); eq(await labels(), ["", "", "", "", ""]);
    // a label on an atom that is no stereocentre: not kept, and the note under the field says so
    const lost = file.results[0].request.import;
    await fresh(); await pg.fill("#d2-text", lost); await pg.focus("#d2-add"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 5 });
    eq(await groups(), ["", "", "", "", ""]);
    const note = await pg.evaluate("I18N.t('draw2.import.stereoGroups', { n: 1 })");
    assert((await pg.innerText("#d2-note")).includes(note), await pg.innerText("#d2-note"));
    await fresh();
  });

  await step("chiral flag (arch-std-19): a V2000 molfile with wedged centres is added by keyboard, by touch and by pen; the note under the field says what its chiral flag means and that no group is assumed; an absolute drawing is written with the flag on", async () => {
    const file = JSON.parse(readFileSync(path.join(root, "tests/data/log/chiral-flag.json"), "utf8"));
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const penTap = async (x, y) => { await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
    const fresh = async () => { await tool(pg, "clear"); await want(pg, { atoms: 0, objects: 0 }); };
    const groups = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')")).atoms.map(a => a.stg || "");
    const flag = async () => (await pg.evaluate("window.MZDRAW.save('molfile')")).split("\n")[3].slice(12, 15);
    const say = (key, n) => pg.evaluate(([k, c]) => /** @type {any} */ (window).I18N.t(k, { n: c }), [key, n]);
    // the keyboard: a file whose flag is on and that has two wedged centres
    const on = file.results[0].request.import;
    await fresh(); await reveal(pg, "#d2-text"); await pg.fill("#d2-text", on);
    await pg.focus("#d2-add"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 7 });
    eq(await groups(), ["", "", "", "", "", "", ""]);                       // no group is assumed from the flag
    assert((await pg.innerText("#d2-note")).includes(await say("draw2.import.chiralFlagOn", 2)), await pg.innerText("#d2-note"));
    eq(await flag(), "  0");                                                // and none is written back
    await tool(pg, "fit"); await frames(pg); await shot(pg, "arch-std-19-chiral-flag");
    // a finger: a file whose flag is off
    const off = file.results[1].request.import;
    await fresh(); await pg.fill("#d2-text", off); await pg.touchscreen.tap(...await pfAt("#d2-add")); await want(pg, { atoms: 6 });
    eq(await groups(), ["", "", "", "", "", ""]);
    assert((await pg.innerText("#d2-note")).includes(await say("draw2.import.chiralFlagOff", 1)), await pg.innerText("#d2-note"));
    // a pen: a drawing whose centres are all absolute is written with the flag on, as the golden of the command
    const abs = file.cases[0];
    await fresh(); await pg.fill("#d2-text", abs.request.import); await penTap(...await pfAt("#d2-add")); await want(pg, { atoms: 7 });
    eq(await groups(), ["", "abs", "", "abs", "", "", ""]); eq(await flag(), "  1");
    await fresh();
  });
  await ctx.close();

  await step("preferences: a stored dark theme is on the page before the first paint and before the module loads; a corrupt stored theme drops only itself with a note; without storage the page still starts", async () => {
    // the stored word is on the root when the body appears, before the module is ready
    let c = await context(browser, { viewport: { width: 1280, height: 800 }, colorScheme: "light" }, () => {
      localStorage.setItem("d2-theme", "dark");
      new MutationObserver((_, o) => { if (document.body) { /** @type {any} */ (window).__atBody = [document.documentElement.dataset.theme || "", document.documentElement.dataset.d2Ready || ""]; o.disconnect(); } }).observe(document, { childList: true, subtree: true });
    });
    eq(await c.pg.evaluate("window.__atBody"), ["dark", ""], "the first paint has the stored theme, the module is not ready yet");
    eq(await c.pg.evaluate("document.documentElement.dataset.theme"), "light", "the module's settings say light (the default): its word replaces the stored one once it is ready");
    await c.ctx.close();
    // a corrupt stored theme: the file's style and layout are kept, the note says what was dropped
    c = await context(browser, { viewport: { width: 1280, height: 800 } });
    await c.pg.evaluate(async name => { const w = await (await (await navigator.storage.getDirectory()).getFileHandle(name, { create: true })).createWritable(); await w.write(JSON.stringify({ format: "mzdraw-settings/1", style: { colour: "mono" }, layout: { preset: "tablet" }, ui: { theme: "sepia" } })); await w.close(); }, "mzdraw-settings.json");
    await c.pg.reload(); await until(c.pg, "document.documentElement.dataset.d2Ready === '1'");
    eq(JSON.parse(await c.pg.evaluate("window.MZDRAW.style()")).style.colour, "mono");
    eq(await c.pg.evaluate("window.MZDRAW.get('ui.theme')"), "light");
    eq(await c.pg.innerText("#d2-style-note"), await c.pg.evaluate("I18N.t('error.draw2.ui')"));
    eq(await c.pg.evaluate("document.documentElement.dataset.theme"), "light");
    await c.pg.evaluate(() => localStorage.setItem("d2-theme", "dark")); await c.pg.reload(); await until(c.pg, "document.documentElement.dataset.d2Ready === '1'");
    await c.pg.evaluate(async name => { const w = await (await (await navigator.storage.getDirectory()).getFileHandle(name, { create: true })).createWritable(); await w.write(JSON.stringify({ format: "mzdraw-settings/1", style: {} })); await w.close(); }, "mzdraw-settings.json");
    await c.pg.evaluate(() => localStorage.setItem("d2-theme", "dark")); await c.pg.reload(); await until(c.pg, "document.documentElement.dataset.d2Ready === '1'");
    eq(await c.pg.evaluate("document.documentElement.dataset.theme"), "light", "a stored dark theme the module's settings do not have is replaced by the module's word");
    await c.ctx.close();
    // storage that throws: the page starts, in the theme of the system
    c = await context(browser, { viewport: { width: 1280, height: 800 } }, () => {
      const boom = () => { throw new Error("no storage"); };
      Object.defineProperty(window, "localStorage", { get: boom });
      Object.defineProperty(navigator, "storage", { get: () => ({ getDirectory: boom }) });
    });
    eq(await c.pg.evaluate("document.documentElement.dataset.d2Ready"), "1");
    await c.pg.click('[data-testid="d2-prefs"]'); await c.pg.selectOption('#d2-fly-prefs [data-setting="ui.theme"]', "dark");
    await until(c.pg, "document.documentElement.dataset.theme === 'dark'");
    await c.ctx.close();
  });

  // ui-declutter-1: the first visit opens the light theme whatever the system prefers; a stored choice wins; the change of theme is soft
  const PAPER = { light: "rgb(254, 254, 252)", dark: "rgb(27, 27, 25)" };
  const bodyBg = pg => pg.evaluate("getComputedStyle(document.body).backgroundColor");
  await step("theme default: a first visit opens light even when the system prefers dark, before the first paint and without a fade; a stored dark or auto choice wins and is kept", async () => {
    let c = await context(browser, { viewport: { width: 1280, height: 800 }, colorScheme: "dark" }, () => {
      new MutationObserver((_, o) => { if (document.body) { /** @type {any} */ (window).__atBody = document.documentElement.dataset.theme || ""; o.disconnect(); } }).observe(document, { childList: true, subtree: true });
    });
    eq(await c.pg.evaluate("window.__atBody"), "light", "nothing stored: the page is light before the module is there");
    eq(await bodyBg(c.pg), PAPER.light, "white canvas on a dark system");
    eq(await c.pg.evaluate("document.documentElement.dataset.theme"), "light");
    eq(await c.pg.evaluate("[document.documentElement.classList.contains('d2-fading'), !!document.querySelector('.d2-ghost'), getComputedStyle(document.body).transitionDuration]"), [false, false, "0s"], "no fade on the first paint");
    await c.ctx.close();
    // a stored word the module does not know (a corrupt or foreign value) is the default, before the first paint
    for (const bad of ["sepia", "Dark", "<b>", "none", ""]) {
      c = await context(browser, { viewport: { width: 1280, height: 800 }, colorScheme: "dark" }, b => {
        localStorage.setItem("d2-theme", b);
        new MutationObserver((_, o) => { if (document.body) { /** @type {any} */ (window).__atBody = document.documentElement.dataset.theme || ""; o.disconnect(); } }).observe(document, { childList: true, subtree: true });
      }, bad);
      eq(await c.pg.evaluate("window.__atBody"), "light", `a stored "${bad}" is the default`);
      eq(await bodyBg(c.pg), PAPER.light);
      await c.ctx.close();
    }
    c = await context(browser, { viewport: { width: 1280, height: 800 }, colorScheme: "dark" });
    // the choice of dark is kept: the next visit opens dark, a stored word wins over the default
    const styleSaves = async () => Number(await c.pg.evaluate("document.documentElement.dataset.d2Style || 0"));
    const choose = async word => {
      const n = await styleSaves();
      await c.pg.click('[data-testid="d2-prefs"]'); await c.pg.selectOption('#d2-fly-prefs [data-setting="ui.theme"]', word);
      await until(c.pg, `Number(document.documentElement.dataset.d2Style || 0) > ${n}`);       // the settings file is written: a reload now reads it
      await frames(c.pg);
    };
    await choose("dark");
    eq(await bodyBg(c.pg), PAPER.dark);
    await c.pg.reload(); await until(c.pg, "document.documentElement.dataset.d2Ready === '1'");
    eq([await c.pg.evaluate("document.documentElement.dataset.theme"), await bodyBg(c.pg), await c.pg.evaluate("localStorage.getItem('d2-theme')")], ["dark", PAPER.dark, "dark"]);
    // `auto` is a choice too: it follows the system (here dark), and a reload keeps following it
    await choose("auto");
    eq([await c.pg.evaluate("document.documentElement.dataset.theme"), await bodyBg(c.pg)], [undefined, PAPER.dark], "auto on a dark system is dark");
    await c.pg.reload(); await until(c.pg, "document.documentElement.dataset.d2Ready === '1'");
    eq([await c.pg.evaluate("document.documentElement.dataset.theme"), await bodyBg(c.pg), await c.pg.evaluate("localStorage.getItem('d2-theme')")], [undefined, PAPER.dark, "auto"]);
    await c.pg.emulateMedia({ colorScheme: "light" }); await frames(c.pg);
    eq(await bodyBg(c.pg), PAPER.light, "auto follows the system when it changes");
    // the reset of the group Appearance is light again
    await c.pg.click('[data-testid="d2-prefs"]'); await c.pg.click('#d2-fly-prefs [data-reset="appearance"]'); await until(c.pg, "document.documentElement.dataset.theme === 'light'");
    await c.ctx.close();
  });
  /** switches the theme with `how` and samples the page every frame from the change: the colours of the body and of a palette, and the old canvas that fades out */
  const fadeRun = async (pg, how, to) => {
    await pg.evaluate(() => {
      const w = /** @type {any} */ (window), el = document.querySelector(".pal"), s = w.__fade = { t0: 0, rows: [], ghosts: 0, done: false };
      new MutationObserver(() => { if (!s.t0) { s.t0 = performance.now(); const tick = () => { const t = performance.now() - s.t0, g = document.querySelector(".d2-ghost"); if (g && !s.ghost) { const px = /** @type {HTMLCanvasElement} */ (g).getContext("2d").getImageData(0, 0, /** @type {HTMLCanvasElement} */ (g).width, /** @type {HTMLCanvasElement} */ (g).height).data, seen = new Set(); for (let i = 0; i < px.length; i += 4) if (px[i + 3] === 255) seen.add(px[i] + "," + px[i + 1] + "," + px[i + 2]); s.ghost = { bg: getComputedStyle(g).backgroundColor, opaque: [...seen].slice(0, 400) }; } s.rows.push([Math.round(t), getComputedStyle(document.body).backgroundColor, getComputedStyle(/** @type {Element} */ (el)).backgroundColor, g ? Number(getComputedStyle(g).opacity) : null]); if (t < 900) requestAnimationFrame(tick); else s.done = true; }; tick(); } }).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
      new MutationObserver(m => { for (const r of m) for (const n of r.addedNodes) if (/** @type {any} */ (n).className === "d2-ghost") s.ghosts++; }).observe(document.getElementById("d2-stage"), { childList: true });
    });
    await how();
    await until(pg, "window.__fade.done", 5000);
    return pg.evaluate("window.__fade");
  };
  const fadeOf = async (name, ctxOpts, how, from, to) => {
    const c = await context(browser, { viewport: { width: 1280, height: 800 }, ...ctxOpts });
    try {
      await c.pg.evaluate(t => { document.documentElement.dataset.theme = t; }, from); await frames(c.pg);
      await c.pg.fill("#d2-text", "NC(=O)C"); await c.pg.click("#d2-add"); await want(c.pg, { atoms: 4, bonds: 3 });
      const old = await bodyBg(c.pg);
      eq(old, PAPER[from], name + ": the start");
      const f = await fadeRun(c.pg, () => how(c.pg, to), to);
      return { f, old, c };
    } catch (e) { await c.ctx.close(); throw e; }
  };
  const viaMenu = async (pg, to) => { await pg.click('[data-testid="d2-prefs"]'); await pg.selectOption('#d2-fly-prefs [data-setting="ui.theme"]', to); };
  const viaKeys = async (pg, to) => {
    await pg.focus('[data-testid="d2-prefs"]'); await pg.keyboard.press("Enter");
    await until(pg, "document.activeElement && document.activeElement.closest('#d2-fly-prefs')");
    await pg.focus('#d2-fly-prefs [data-setting="ui.theme"]'); await pg.keyboard.press(to === "dark" ? "ArrowDown" : "ArrowUp");
  };
  const viaTouch = async (pg, to) => { await pg.touchscreen.tap(...await center(pg, '[data-testid="d2-prefs"]')); await until(pg, "!document.getElementById('d2-fly-prefs').hidden"); await pg.selectOption('#d2-fly-prefs [data-setting="ui.theme"]', to); };
  // one function, three steps written out (the end of this file counts the steps it declares)
  const fadeStep = async (how, opts, way, from, to) => {
      const { f, old, c } = await fadeOf(how, opts, way, from, to);
      try {
        const rows = f.rows, last = rows[rows.length - 1];
        eq([last[1], last[3]], [PAPER[to], null], "it ends on the new theme, the old canvas gone");
        const near = rows.find(r => r[0] >= 90);
        assert(near && near[1] !== old && near[1] !== PAPER[to], "about 100 ms in, the paper is neither the old colour nor the new one: " + JSON.stringify(near));
        assert(rows.some(r => r[2] !== rows[0][2] && r[2] !== last[2]), "a palette passes through a value of its own too");
        // between the two: every channel of a sample lies between the old and the new value
        const ch = x => x.match(/\d+/g).map(Number), [a, b] = [ch(old), ch(PAPER[to])];
        assert(rows.filter(r => r[0] > 0 && r[0] < 250).every(r => ch(r[1]).every((v, i) => v >= Math.min(a[i], b[i]) - 1 && v <= Math.max(a[i], b[i]) + 1)), "the paper stays between the two themes");
        eq(f.ghosts, 1, "the old canvas is kept once and fades");
        // the copy was taken before the new theme went on: it has the old paper and the old ink, none of the new ink
        const INK = { light: "42,41,37", dark: "226,223,216" };
        eq(f.ghost.bg, PAPER[from], "the copy lies on the old paper");
        assert(f.ghost.opaque.includes(INK[from]) && !f.ghost.opaque.includes(INK[to]), "the copy shows the old picture (old ink, not the new): " + JSON.stringify(f.ghost.opaque.slice(0, 6)));
        assert(rows.some(r => r[3] !== null && r[3] > 0.05 && r[3] < 0.95), "the old canvas is half there at some frame");
        eq(await c.pg.evaluate("[document.documentElement.classList.contains('d2-fading'), getComputedStyle(document.body).transitionDuration]"), [false, "0s"], "the fade is over: no transition stays on the page");
        await shot(c.pg, "theme-fade-" + how);
      } finally { await c.ctx.close(); }
  };
  const FADE = "the colours of the page and the canvas pass through values between the old and the new theme, then settle on the new one";
  await step(`theme fade by mouse: ${FADE}`, () => fadeStep("mouse", {}, viaMenu, "light", "dark"));
  await step(`theme fade by keyboard: ${FADE}`, () => fadeStep("keyboard", {}, viaKeys, "light", "dark"));
  await step(`theme fade by touch: ${FADE}`, () => fadeStep("touch", { hasTouch: true }, viaTouch, "dark", "light"));
  await step("theme fade with reduced motion: the switch is instant, with no copy of the canvas and no transition", async () => {
    const { f, old, c } = await fadeOf("reduced", { reducedMotion: "reduce" }, viaMenu, "light", "dark");
    try {
      eq(f.rows[0][1], PAPER.dark, "the very first frame is the new theme");
      assert(f.rows.every(r => r[1] === PAPER.dark && r[3] === null), "no frame in between");
      eq(f.ghosts, 0, "no old canvas is kept");
      assert(old !== PAPER.dark);
    } finally { await c.ctx.close(); }
  });

  // ui-declutter-1, items 2 to 5: no counts painted on the canvas, About and Report in the Preferences, the panels never overlap, the title row moves a panel
  await step("status: the counts of atoms and bonds are not painted on the canvas; they stay in a visually hidden live region and in the list of what is drawn", async () => {
    const c = await context(browser, { viewport: { width: 1280, height: 800 } });
    try {
      await c.pg.fill("#d2-text", "NC(=O)C"); await c.pg.click("#d2-add"); await want(c.pg, { atoms: 4, bonds: 3 });
      const expect = await c.pg.evaluate("I18N.t('draw2.count', { atoms: 4, bonds: 3, objects: 0 })");
      eq(await c.pg.innerText("#d2-status"), expect);
      eq(await c.pg.evaluate("(e => [e.closest('[role=status]')?.id, e.offsetWidth, e.offsetHeight, getComputedStyle(e).clipPath, e.textContent])(document.getElementById('d2-counts'))"), ["d2-status", 1, 1, "inset(50%)", expect], "a 1 px clipped live region: assistive technology reads it, nothing is painted");
      eq(await c.pg.evaluate("document.getElementById('d2-status').getBoundingClientRect().height <= 1 || getComputedStyle(document.getElementById('d2-status')).visibility"), true, "nothing visible takes the bottom-left corner");
      // the list of what is drawn in the Check panel says it too
      assert((await c.pg.innerText("#d2-outline")).length > 0, "what is drawn is listed in the Check panel");
    } finally { await c.ctx.close(); }
  });
  await step("panels: no two visible panels or palettes overlap at 390x844, 768x1024, 1280x800 and 2000x1130, every side panel open or every one collapsed, and each stays inside the page", async () => {
    for (const [w, h] of [[390, 844], [768, 1024], [1280, 800], [2000, 1130]]) {
      for (const collapsed of [false, true]) {
        const c = await context(browser, { viewport: { width: w, height: h }, hasTouch: w < 800 });
        try {
          await c.pg.click('[data-testid="d2-palettes"]');
          for (const id of ["structure", "style", "data", "annotation", "check", "keys"]) {
            const shown = `[data-testid="d2-menu-hidden-${id}"]`, fold = `[data-testid="d2-menu-collapsed-${id}"]`;
            if (!(await c.pg.isChecked(shown))) await c.pg.check(shown);
            if ((await c.pg.isChecked(fold)) !== collapsed) await c.pg.setChecked(fold, collapsed);
          }
          await c.pg.keyboard.press("Escape"); await frames(c.pg);
          const boxes = await c.pg.evaluate("[...document.querySelectorAll('.pal')].filter(e => !e.hidden).map(e => { const r = e.getBoundingClientRect(); return [e.dataset.pal, r.left, r.top, r.right, r.bottom]; })");
          eq(boxes.filter(b => b[0].length === 0), []);
          eq(boxes.length, await c.pg.evaluate("document.querySelectorAll('.pal').length"), `${w}x${h}: every palette is in view`);
          const over = [];
          for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) {
            const [a, b] = [boxes[i], boxes[j]];
            if (a[1] < b[3] - 0.5 && b[1] < a[3] - 0.5 && a[2] < b[4] - 0.5 && b[2] < a[4] - 0.5) over.push(`${a[0]} x ${b[0]}`);
          }
          eq(over, [], `${w}x${h} collapsed=${collapsed}: panels overlap`);
          eq(boxes.filter(b => b[1] < -0.5 || b[2] < -0.5 || b[3] > w + 0.5 || b[4] > h + 0.5).map(b => b[0]), [], `${w}x${h}: a panel leaves the page`);
          // a panel that was cut still scrolls inside itself: its content is reachable
          // (the cap is on the palette, the scroll on its disclosure: the disclosure keeps a height of its own and scrolls, the palette itself does not overflow)
          eq(await c.pg.evaluate("[...document.querySelectorAll('.pal.side:not([hidden])')].filter(e => e.style.maxHeight).filter(e => { const d = e.querySelector(':scope > details'); return !(getComputedStyle(d).overflowY === 'auto' && d.clientHeight >= 20 && e.scrollHeight <= e.clientHeight + 1 && e.getBoundingClientRect().height <= parseFloat(e.style.maxHeight) + 0.5); }).map(e => e.dataset.pal)"), [], `${w}x${h}: a cut panel keeps a usable scroll inside`);
          if (!collapsed) await shot(c.pg, `panels-${w}x${h}`);
        } finally { await c.ctx.close(); }
      }
    }
  });
  // short pages (a phone in landscape): the general tools palette takes fewer places along its column and more columns, so it stays under the top bar
  await step("a phone turned from its side upright and back (863x360, 360x863): a ring drawn by a finger at the right of the page is still wholly in view after the turn, at the same zoom, and nothing is edited", async () => {
    const t = await context(browser, { viewport: { width: 863, height: 360 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    const { pg, cy } = t;
    try {
      // the lines of the drawing in pixels of the canvas (the display list): their box, the size of the canvas and the length of the first line
      const seen = () => pg.evaluate(() => {
        const d = Array.from(/** @type {any} */ (window).MZDRAW.scene()), cv = /** @type {HTMLElement} */ (document.querySelector("#d2-canvas")), xs = [], ys = [];
        let len = 0;
        for (let i = 0; i < d.length;) {
          const op = d[i];
          if (op === 1) { xs.push(d[i + 1], d[i + 3]); ys.push(d[i + 2], d[i + 4]); len ||= Math.hypot(d[i + 3] - d[i + 1], d[i + 4] - d[i + 2]); i += 7; }
          else i += op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5;
        }
        return { box: [Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys)], w: cv.clientWidth, h: cv.clientHeight, len: Math.round(len * 100) / 100 };
      });
      const inView = v => v.box[0] >= 0 && v.box[1] >= 0 && v.box[2] <= v.w && v.box[3] <= v.h;
      const b = await pg.locator("#d2-canvas").boundingBox();
      await tool(pg, "ring:6"); await want(pg, { tool: "ring:6" });
      await pg.touchscreen.tap(b.x + b.width - 70, cy); await want(pg, { atoms: 6, bonds: 6 });
      const doc = await pg.evaluate("window.MZDRAW.save('mzdraw')"), side = await seen();
      assert(inView(side) && side.box[0] > 400, "the ring is wholly in view at the right of the page: " + JSON.stringify(side));
      // upright: the page is 360 px wide, the ring was beyond that
      await pg.setViewportSize({ width: 360, height: 863 });
      await until(pg, "document.querySelector('#d2-canvas').clientWidth <= 360");
      await frames(pg);
      const up = await seen();
      assert(inView(up), "the ring is wholly in view after the turn: " + JSON.stringify(up));
      eq(up.len, side.len);                                                               // the zoom is kept
      eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), doc);                          // a turn never edits
      await shot(pg, "view-follows-rotation");
      // a finger with the eraser on the ring where it is seen takes a part of it: the page and the module agree on where the drawing is
      await tool(pg, "erase"); await want(pg, { tool: "erase" });
      const c = await pg.locator("#d2-canvas").boundingBox();
      await pg.touchscreen.tap(c.x + up.box[0], c.y + (up.box[1] + up.box[3]) / 2);
      await until(pg, `(s => s.atoms + s.bonds < 12)(${STATE})`);
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 6, bonds: 6 });
      // and back on its side: still in view
      await pg.setViewportSize({ width: 863, height: 360 });
      await until(pg, "document.querySelector('#d2-canvas').clientWidth > 360");
      await frames(pg);
      const back = await seen();
      assert(inView(back), "the ring is wholly in view after the turn back: " + JSON.stringify(back));
      eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), doc);
    } finally { await t.ctx.close(); }
  });
  await step("panels on a short page: at 844x390, 700x320 and 568x320 (finger and mouse), in the band 900x400, 900x430, 900x440 and at 650x320 the tools palette has the rows the module answers, no two panels or palettes overlap and each stays inside the page; Tab reaches the palette and the arrows its last place; a tool is picked by a tap, a click, the keyboard and a pen, and a bond is drawn on the canvas left; 1280x800 keeps eight rows", async () => {
    // a tall page keeps the two columns of eight
    {
      const c = await context(browser, { viewport: { width: 1280, height: 800 } });
      try {
        eq(JSON.parse(await c.pg.evaluate("window.MZDRAW.palettes(innerWidth, innerHeight, '')")).rows, 8);
        eq(await c.pg.evaluate("getComputedStyle(document.querySelector('.items.general')).getPropertyValue('--rows').trim()"), "8");
        const tall = await c.pg.evaluate("[...document.querySelectorAll('.items.general > button')].map(b => { const r = b.getBoundingClientRect(); return r.top >= 0 && r.bottom <= innerHeight && r.left >= 0 && r.right <= innerWidth; })");
        eq([tall.length, tall.every(Boolean)], [16, true], "1280x800: the sixteen places are in view");
      } finally { await c.ctx.close(); }
    }
    // each page with the rows the module must answer: the three short pages with a finger and with a mouse; the band where the column
    // of eight stops fitting (on a finger the top row is 62 px, so eight places need a page of 434 px: 400 and 430 get 6, 440 gets 8);
    // a page just wider than the 600 px under which the palette lies along the top (650 wide: it stands, 4 rows)
    for (const [w, h, touch, expect] of [[844, 390, true, 6], [844, 390, false, 6], [700, 320, true, 4], [700, 320, false, 4], [568, 320, true, 8], [568, 320, false, 8],
      [900, 400, true, 6], [900, 430, true, 6], [900, 440, true, 8], [650, 320, true, 4]]) {
      for (const collapsed of [false, true]) {
        const c = await context(browser, { viewport: { width: w, height: h }, deviceScaleFactor: 2, hasTouch: touch });
        try {
          const { pg } = c;
          await pg.click('[data-testid="d2-palettes"]');
          for (const id of ["structure", "style", "data", "annotation", "check", "keys"]) {
            const shown = `[data-testid="d2-menu-hidden-${id}"]`, fold = `[data-testid="d2-menu-collapsed-${id}"]`;
            if (!(await pg.isChecked(shown))) await pg.check(shown);
            if ((await pg.isChecked(fold)) !== collapsed) await pg.setChecked(fold, collapsed);
          }
          await pg.keyboard.press("Escape"); await frames(pg);
          const boxes = await pg.evaluate("[...document.querySelectorAll('.pal')].filter(e => !e.hidden).map(e => { const r = e.getBoundingClientRect(); return [e.dataset.pal, r.left, r.top, r.right, r.bottom]; })");
          eq(boxes.length, await pg.evaluate("document.querySelectorAll('.pal').length"), `${w}x${h}: every palette is in view`);
          const over = [];
          for (let i = 0; i < boxes.length; i++) for (let j = i + 1; j < boxes.length; j++) {
            const [a, b] = [boxes[i], boxes[j]];
            if (a[1] < b[3] - 0.5 && b[1] < a[3] - 0.5 && a[2] < b[4] - 0.5 && b[2] < a[4] - 0.5) over.push(`${a[0]} x ${b[0]}`);
          }
          eq(over, [], `${w}x${h} touch=${touch} collapsed=${collapsed}: panels overlap`);
          eq(boxes.filter(b => b[1] < -0.5 || b[2] < -0.5 || b[3] > w + 0.5 || b[4] > h + 0.5).map(b => b[0]), [], `${w}x${h}: a panel leaves the page`);
          // the rows are the module's: fewer than the eight of a tall page, every place still a 44 px target, all sixteen in view
          const arranged = JSON.parse(await pg.evaluate("window.MZDRAW.palettes(innerWidth, innerHeight, '')")), rows = arranged.rows;
          // (on a page too narrow for the side column the module lays the palette along the top: there the places follow the width,
          // so 568x320 keeps 8 along and two lines; a drawer or one scrolling strip for such pages is a row of docs/plan/queue.md, not built)
          const lies = arranged.palettes.find(p => p.id === "tools").horizontal;
          eq(rows, expect, `${w}x${h} touch=${touch}: rows`);
          eq(lies, w < 600, `${w}x${h}: the palette lies only on the narrow page`);
          eq(await pg.evaluate("getComputedStyle(document.querySelector('.items.general')).getPropertyValue('--rows').trim()"), String(rows));
          const places = await pg.evaluate("[...document.querySelectorAll('.items.general > button')].map(b => { const r = b.getBoundingClientRect(); return [Math.round(r.width), Math.round(r.height), r.top >= 0 && r.bottom <= innerHeight && r.left >= 0 && r.right <= innerWidth]; })");
          eq(places.length, 16); eq(places.filter(p => p[0] < 44 || p[1] < 44 || !p[2]), [], `${w}x${h}: a place is small or out of view`);
          // the keyboard walks the palette to its last place (the arrow the module names for this palette), which takes the focus in view
          // (a palette is one tab stop: Tab goes from the top of the page to the palette, then the arrows walk its places)
          {
            const next = await pg.evaluate("document.querySelector('.pal[data-pal=tools]').dataset.next");
            await pg.evaluate("document.activeElement && document.activeElement.blur()");
            let tabs = 0;
            for (; tabs < 80 && !(await pg.evaluate("!!document.activeElement.closest('.items.general')")); tabs++) await pg.keyboard.press("Tab");
            assert(tabs > 0 && tabs < 80, `${w}x${h}: Tab reaches the tools palette (${tabs} presses)`);
            const from = await pg.evaluate("[...document.querySelectorAll('.items.general > button')].indexOf(document.activeElement)");
            for (let i = from; i < 15; i++) await pg.keyboard.press(next);
            eq(await pg.evaluate("(() => { const all = [...document.querySelectorAll('.items.general > button')], a = document.activeElement, r = a.getBoundingClientRect(); return [all.indexOf(a), a.getAttribute('tabindex'), r.top >= 0 && r.left >= 0 && r.bottom <= innerHeight && r.right <= innerWidth]; })()"), [15, "0", true], `${w}x${h}: the last place has the focus, in view`);
          }
          if (collapsed) {
            // the last place of the palette (the text group is before it; plus is a tool on its own) is picked, then a bond tool by the keyboard, and a bond is drawn
            const last = '.items.general > button[data-testid="d2-plus"]', box = await pg.locator(last).boundingBox();
            if (touch) await pg.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2); else await pg.click(last);
            await want(pg, { tool: "plus" });
            await pg.focus('.items.general > button[data-testid="d2-bond:2"]'); await pg.keyboard.press("Enter"); await want(pg, { tool: "bond:2" });
            // the canvas is the area the module leaves free
            const cv = await pg.locator("#d2-canvas").boundingBox(), area = JSON.parse(await pg.evaluate("window.MZDRAW.palettes(innerWidth, innerHeight, '')")).area;
            eq([cv.x, cv.y, cv.width, cv.height].map(Math.round), area.map(Math.round));
            assert(area[2] >= 100 && area[3] >= 100, `${w}x${h}: the canvas keeps room (${area})`);
            const [x, y] = [cv.x + cv.width / 2, cv.y + cv.height / 2];
            if (touch) await pg.touchscreen.tap(x, y); else await pg.mouse.click(x, y);
            await want(pg, { atoms: 2, bonds: 1 });
            // a pen picks a tool of the palette as a finger does (after the tap on the canvas: a finger right after a pen is a palm)
            if (touch) {
              const cdp = await c.ctx.newCDPSession(pg), eb = await pg.locator('.items.general > button[data-testid="d2-erase"]').boundingBox(), [px, py] = [eb.x + eb.width / 2, eb.y + eb.height / 2];
              const pen = (type, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x: px, y: py, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
              await pen("mouseMoved", 0); await pen("mousePressed", 1); await pen("mouseReleased", 0);
              await want(pg, { tool: "erase" });
            }
          } else if (touch && h < 400 && w !== 650) await shot(pg, `panels-short-${w}x${h}`);
        } finally { await c.ctx.close(); }
      }
    }
  });
  await step("panels: a panel is moved by its title row, by the empty margin of a palette and by the keyboard (Alt+arrows), with a mouse, a finger and a pen; a click on the title still opens it", async () => {
    const c = await context(browser, { viewport: { width: 1280, height: 800 }, hasTouch: true });
    try {
      const { pg } = c;
      const where = id => pg.evaluate(i => { const r = document.querySelector(`.pal[data-pal=${i}]`).getBoundingClientRect(); return [Math.round(r.left), Math.round(r.top)]; }, id);
      eq(await pg.evaluate("document.querySelectorAll('.grip').length > 0 && [...document.querySelectorAll('.grip')].every(g => getComputedStyle(g).backgroundImage === 'none' && g.getBoundingClientRect().height > 40)"), true, "the handle is the frame: no row of dots, no strip of its own");
      // the title says how to move the panel from the keyboard
      eq(await pg.evaluate("document.querySelector('[data-testid=d2-title-structure]').getAttribute('aria-description')"), await pg.evaluate("I18N.t('draw2.pal.title.keys')"));
      eq(await pg.evaluate("document.querySelector('[data-testid=d2-grip-structure]').getAttribute('aria-label')"), await pg.evaluate("I18N.t('draw2.pal.grip.name', { name: I18N.t('draw2.pal.structure') })"));
      // a click on the title opens and closes the panel; nothing moves
      const open0 = await pg.evaluate("document.querySelector('.pal[data-pal=structure] > details').open"), at0 = await where("structure");
      await pg.click('[data-testid="d2-title-structure"]'); await frames(pg);
      eq(await pg.evaluate("document.querySelector('.pal[data-pal=structure] > details').open"), !open0);
      await pg.click('[data-testid="d2-title-structure"]'); await frames(pg);
      eq([await pg.evaluate("document.querySelector('.pal[data-pal=structure] > details').open"), await where("structure")], [open0, at0]);
      // the mouse drags the title: the panel floats where it is dropped, and the drag does not toggle it
      let [x, y] = await center(pg, '[data-testid="d2-title-structure"]');
      await pg.mouse.move(x, y); await pg.mouse.down(); await pg.mouse.move(x - 300, y + 120, { steps: 8 }); await pg.mouse.up(); await frames(pg);
      const moved = await where("structure");
      assert(Math.abs(moved[0] - (at0[0] - 300)) <= 12 && Math.abs(moved[1] - (at0[1] + 120)) <= 12, "the title row moved the panel: " + JSON.stringify([at0, moved]));
      eq(await pg.evaluate("document.querySelector('.pal[data-pal=structure] > details').open"), open0, "a drag does not open or close it");
      eq(await pg.evaluate("document.querySelector('.pal[data-pal=structure]').dataset.dock"), "float");
      // the keyboard: Alt+arrow from the title moves it, Shift takes a larger step; Alt+Escape puts it back
      await pg.focus('[data-testid="d2-title-structure"]');
      // Alt+Left and Alt+Right are Back and Forward in some browsers: the page takes the key when the module moves the palette, and is not navigated
      await pg.evaluate(() => { const w = /** @type {any} */ (window); w.__hist = [history.length, location.href]; });
      await pg.keyboard.press("Alt+ArrowLeft"); await frames(pg);
      eq(await where("structure"), [moved[0] - 8, moved[1]]);
      await pg.keyboard.press("Alt+ArrowRight"); await frames(pg);
      // the key event is cancelled (the browser's own Back / Forward would not run) and the page is where it was; a key the module does not take is left alone
      eq(await pg.evaluate(() => { const t = document.activeElement, ev = k => { const e = new KeyboardEvent("keydown", { key: k, altKey: true, bubbles: true, cancelable: true }); /** @type {Element} */ (t).dispatchEvent(e); return e.defaultPrevented; }; return [ev("ArrowLeft"), ev("ArrowRight"), ev("x"), history.length === /** @type {any} */ (window).__hist[0] && location.href === /** @type {any} */ (window).__hist[1]]; }), [true, true, false, true], "Alt+Left and Alt+Right are taken by the palette, Alt+x is not, and the page did not navigate");
      await pg.evaluate("1"); await frames(pg);
      await pg.keyboard.press("Alt+ArrowRight"); await frames(pg);
      eq(await where("structure"), [moved[0] + 8, moved[1]]);
      await pg.keyboard.press("Alt+Shift+ArrowDown"); await frames(pg);
      eq(await where("structure"), [moved[0] + 8, moved[1] + 32]);
      eq(await pg.evaluate("document.activeElement.tagName"), "SUMMARY", "the focus stays on the title");
      await pg.keyboard.press("Alt+Escape"); await frames(pg);
      eq(await where("structure"), [moved[0], moved[1]].map((v, i) => v), "Alt+Escape puts the palette back where the last move began");
      // a palette of buttons: Alt+arrow from a button moves it, a plain arrow still walks along its buttons
      // first the palette of tools is put on the empty canvas with the mouse (by its margin), where nothing lies over it
      { const [mx0, my0] = await margin(pg, '[data-testid="d2-grip-tools"]'); await pg.mouse.move(mx0, my0); await pg.mouse.down(); await pg.mouse.move(700, 300, { steps: 8 }); await pg.mouse.up(); await frames(pg); }
      eq(await pg.evaluate("document.querySelector('.pal[data-pal=tools]').dataset.dock"), "float");
      const t0 = await where("tools");
      await pg.focus('[data-testid="d2-select"]'); await pg.keyboard.press("Alt+ArrowDown"); await frames(pg);
      eq(await where("tools"), [t0[0], t0[1] + 8]);
      // the empty margin of a palette: a finger and a pen drag it
      const cdp = await c.ctx.newCDPSession(pg);
      const [mx, my] = await margin(pg, '[data-testid="d2-grip-tools"]'), t1 = await where("tools");
      await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ id: 1, x: mx, y: my }] });
      for (let i = 1; i <= 6; i++) await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ id: 1, x: mx - 200 * i / 6, y: my + 20 * i / 6 }] });
      await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] }); await frames(pg);
      const t2 = await where("tools");
      assert(Math.abs(t2[0] - t1[0] + 200) <= 12 && Math.abs(t2[1] - t1[1] - 20) <= 12, "a finger on the margin moved the palette " + JSON.stringify([t1, t2]));
      const [px, py] = await margin(pg, '[data-testid="d2-grip-tools"]'), send = (type, X, Y, buttons) => cdp.send("Input.dispatchMouseEvent", { type, x: X, y: Y, pointerType: "pen", button: "left", buttons, clickCount: 1 });
      await send("mouseMoved", px, py, 0); await send("mousePressed", px, py, 1);
      for (let i = 1; i <= 6; i++) await send("mouseMoved", px - 30 * i / 6, py + 20 * i / 6, 1);
      await send("mouseReleased", px - 30, py + 20, 0); await frames(pg);
      const t3 = await where("tools");
      assert(Math.abs(t3[0] - t2[0] + 30) <= 12 && Math.abs(t3[1] - t2[1] - 20) <= 12, "a pen on the margin moved the palette " + JSON.stringify([t2, t3]));
      // a finger and a pen on the title of a side panel
      const [sx, sy] = await titlePoint(pg, '[data-testid="d2-title-style"]'), s0 = await where("style");
      // to a place of the canvas where nothing else lies (a palette let go over another is put beside it)
      const [fx, fy] = [350 - s0[0], 450 - s0[1]];
      await cdp.send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [{ id: 1, x: sx, y: sy }] });
      for (let i = 1; i <= 6; i++) await cdp.send("Input.dispatchTouchEvent", { type: "touchMove", touchPoints: [{ id: 1, x: sx + fx * i / 6, y: sy + fy * i / 6 }] });
      await cdp.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] }); await frames(pg);
      const s1 = await where("style");
      assert(Math.abs(s1[0] - 350) <= 12 && Math.abs(s1[1] - 450) <= 12, "a finger on the title moved the panel " + JSON.stringify([s0, s1]));
      const [qx, qy] = await titlePoint(pg, '[data-testid="d2-title-style"]');
      await send("mouseMoved", qx, qy, 0); await send("mousePressed", qx, qy, 1);
      for (let i = 1; i <= 6; i++) await send("mouseMoved", qx - 60 * i / 6, qy + 60 * i / 6, 1);
      await send("mouseReleased", qx - 60, qy + 60, 0); await frames(pg);
      const s2 = await where("style");
      assert(Math.abs(s2[0] - s1[0] + 60) <= 12 && Math.abs(s2[1] - s1[1] - 60) <= 12, "a pen on the title moved the panel " + JSON.stringify([s1, s2]));
      // the title row of every side panel is a target of 44 px for a finger
      eq(await pg.evaluate("[...document.querySelectorAll('.pal.side:not([hidden]) > details > summary')].filter(s => s.getBoundingClientRect().height < 43).map(s => s.textContent)"), []);
      await shot(pg, "panels-title-moved");
    } finally { await c.ctx.close(); }
  });

  // tp-04: the diff lens (display.lens: off, tint, tint+ghost) on the products of anchored arrows, from the keyboard (Shift+L), the
  // Style panel, the canvas menu by touch and by pen; the page equals the goldens of tests/data/log/tp-lens.json after each way
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  const lensGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/tp-lens.json"), "utf8")).cases.slice(0, 3);
  const lensSvg = () => pg.evaluate("window.MZDRAW.save('svg')"), lensDoc = () => pg.evaluate("window.MZDRAW.save('mzdraw')");
  const lensState = () => pg.evaluate("JSON.parse(window.MZDRAW.state())");
  const lensOpen = async () => { await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), lensGold[0].out.mzdraw); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg); await want(pg, { atoms: JSON.parse(lensGold[0].out.mzdraw).atoms.length, objects: 3 }); return lensDoc(); };
  /** the colours the display list paints: lines of the accent token (11) and of the muted ink (12) */
  const lensInk = () => pg.evaluate(() => { const d = window.MZDRAW.scene(); let accent = 0, muted = 0; for (let i = 0; i < d.length;) { const op = d[i]; if (op === 1) { if (d[i + 6] === 11) accent++; if (d[i + 6] === 12) muted++; } i += op === 1 || op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5; } return { accent, muted }; });
  const lensAt = async (mode, what) => {
    const i = ["off", "tint", "tint+ghost"].indexOf(mode);
    eq(await lensSvg(), lensGold[i].out.svg, what + ": picture " + mode);
    eq((await lensState()).lens, mode, what + ": state");
    const ink = await lensInk();
    eq([ink.accent > 0, ink.muted > 0], [mode !== "off", mode === "tint+ghost"], what + ": colours of the display list " + JSON.stringify(ink));
  };
  await step("diff lens from the keyboard: Shift+L goes off, tint, tint+ghost, off; the page equals the golden of each mode, the document and the undo history are never touched", async () => {
    const before = await lensOpen(); await lensAt("off", "start"); await shot(pg, "tp04-off");
    eq((await lensState()).undo, false);
    await pg.focus("#d2-canvas");
    await pg.keyboard.press("Shift+L"); await frames(pg); await lensAt("tint", "key"); await shot(pg, "tp04-tint");
    await pg.keyboard.press("Shift+L"); await frames(pg); await lensAt("tint+ghost", "key"); await shot(pg, "tp04-ghost");
    assert((await pg.innerText("#d2-live")).includes(await pg.evaluate("I18N.t('draw2.say.lens', { what: 'tint+ghost' })")), "the live line says the mode");
    eq(await lensDoc(), before, "the document is the same");
    eq((await lensState()).undo, false, "no undo step");
    await pg.keyboard.press("Shift+L"); await frames(pg); await lensAt("off", "key again");
    // the plain key still asks for a label
    await pg.keyboard.press("l"); await frames(pg); await pg.keyboard.press("Escape");
    eq((await lensState()).lens, "off");
  });
  await step("diff lens in words: with the lens on, each product has a line in the outline, from its parent's formula to the delta; the Style panel sets the mode and follows the key", async () => {
    await lensOpen();
    eq((await lensState()).outline.every(o => o.lens === null), true, "no lens words while the lens is off");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Shift+L"); await frames(pg);
    const st = await lensState();
    eq(st.outline.map(o => o.lens === null), [true, false, false, false, false, false].slice(0, st.outline.length).map((x, i) => i === 0 ? true : x));
    const lines = await pg.locator("#d2-outline li").allInnerTexts();
    for (const [i, o] of st.outline.entries()) if (o.lens) {
      const text = await pg.evaluate(([k, v]) => I18N.t(k, v), [o.lens.delta ? "draw2.outline.lens" : "draw2.outline.lens.same", o.lens]);
      assert(lines[i].includes(text), `outline line ${i}: ${lines[i]} should hold ${text}`);
    }
    assert(lines.some(l => l.includes("+O")) && lines.some(l => l.includes("-CH2")) && lines.some(l => l.includes("1 bond cleaved")), lines.join(" | "));
    // the Style panel: a choice among the words of the module; the key moves it too
    const sel = pg.locator('[id="d2-style-display.lens"]');
    await setOpen(pg, "#d2-style-more", true);
    eq(await sel.inputValue(), "tint");
    eq(await pg.innerText("#d2-lens-note"), "", "nothing is skipped in a fully mapped drawing");
    await sel.selectOption("tint+ghost"); await frames(pg); await lensAt("tint+ghost", "panel");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Shift+L"); await frames(pg); await lensAt("off", "key after the panel");
    eq(await sel.inputValue(), "off", "the panel follows the key");
    // a drawing without maps: the lens is skipped for each arrow and the page says so in words, never nothing
    const plain = JSON.parse(lensGold[0].out.mzdraw); for (const x of plain.atoms) delete x.map;
    await pg.evaluate(text => /** @type {any} */ (window).MZDRAW.open(text), JSON.stringify(plain)); await frames(pg);
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Shift+L"); await frames(pg);
    eq((await lensState()).lens, "tint");
    eq(await pg.innerText("#d2-lens-note"), await pg.evaluate("I18N.t('draw2.notice.lensSkipped', { n: 3 })"));
    eq((await lensInk()).accent, 0, "nothing is tinted without maps");
  });
  await step("diff lens by touch (long press on the canvas, tap on the item) and by pen (barrel button, then the item): the page equals the golden of each mode", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([x, y]) => ({ id: 1, x, y })) });
    await lensOpen(); await pg.evaluate("window.MZDRAW.set('display.lens=off')");
    // a point of the canvas with nothing of the drawing and none of the palettes near it
    const spot = await pg.evaluate(() => {
      const d = window.MZDRAW.scene(), c = document.getElementById("d2-canvas"), r = c.getBoundingClientRect(), pts = [];
      for (let i = 0; i < d.length;) { const op = d[i]; if (op === 1) pts.push([d[i + 1], d[i + 2]], [d[i + 3], d[i + 4]]); else if (op === 2 || op === 4 || op === 5) pts.push([d[i + 1], d[i + 2]]); i += op === 1 || op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5; }
      for (let y = r.height - 30; y > 30; y -= 20) for (let x = r.width / 2; x > 30 && x < r.width - 30; x += 20 * (x > r.width / 2 ? 1 : -1) * 1) {
        const e = document.elementFromPoint(r.x + x, r.y + y);
        if (e === c && pts.every(([px, py]) => Math.hypot(px - x, py - y) > 60)) return [r.x + x, r.y + y];
      }
      return null;
    });
    assert(spot, "an empty spot of the canvas");
    const menu = () => pg.evaluate(`(() => { const m = document.getElementById("d2-menu"); return m.hidden ? null : { target: m.dataset.target, kind: m.dataset.kind, ids: [...m.querySelectorAll("button[data-id]")].map(b => b.dataset.id) }; })()`);
    const shown = (on = true) => until(pg, `document.getElementById("d2-menu").hidden === ${!on}`);
    for (const mode of ["tint", "tint+ghost", "off"]) {
      await touch("touchStart", [spot]); await hold(pg); await touch("touchEnd", []);
      await shown(); eq((await menu()).kind, "touch"); eq((await menu()).target, "canvas");
      assert((await menu()).ids.includes("canvas.lens"), "the lens item is in the menu of a canvas that has an anchored arrow");
      const [bx, by] = await center(pg, '[data-testid="d2-ctx-canvas.lens"]');
      await pg.touchscreen.tap(bx, by); await shown(false); await frames(pg); await lensAt(mode, "touch");
    }
    const barrel = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "right", buttons: type === "mousePressed" ? 2 : 0, clickCount: 1 });
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    await barrel("mouseMoved", ...spot); await barrel("mousePressed", ...spot); await shown(); eq((await menu()).kind, "pen"); await barrel("mouseReleased", ...spot);
    const [px, py] = await center(pg, '[data-testid="d2-ctx-canvas.lens"]');
    await pen("mouseMoved", px, py); await pen("mousePressed", px, py); await pen("mouseReleased", px, py);
    await shown(false); await frames(pg); await lensAt("tint", "pen");
    eq(await lensDoc(), lensGold[0].out.mzdraw, "the document is as it was");
  });
  await ctx.close();

  // tp-08: a list of transformation products (CSV) pasted in the Add field (keyboard) or opened by the file button (touch) becomes the
  // pathway of tests/data/log/tp-import.json in one undo step; a list with errors adds nothing and says so
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  const tp8 = JSON.parse(readFileSync(path.join(root, "tests/data/log/tp-import.json"), "utf8")), tp8Csv = readFileSync(path.join(root, "tests/data/tp/tp12.csv"), "utf8");
  const tp8Gold = tp8.cases[0], tp8Bad = tp8.results[0].request.commands[0].args.csv;
  const tp8Doc = () => pg.evaluate("window.MZDRAW.save('mzdraw')"), tp8Svg = () => pg.evaluate("window.MZDRAW.save('svg')");
  const tp8Same = async what => { eq(await tp8Doc(), tp8Gold.out.mzdraw, what + ": document"); eq(await tp8Svg(), tp8Gold.out.svg, what + ": picture"); };
  await step("tp:import by keyboard: the CSV is put in the Add field and the button is pressed with Enter; the page equals the golden (document and picture), the names and levels are drawn, one undo step", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", tp8Csv); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await until(pg, `${STATE}.atoms > 0`); await tool(pg, "fit"); await frames(pg);
    await tp8Same("keyboard");
    const svg = await tp8Svg(); assert(svg.includes("M2 \u00b7 L2b") && svg.includes("TP1 \u00b7 L"), "the name and the level are drawn under the structure");
    await shot(pg, "tp08-pathway");
    await tool(pg, "undo"); await want(pg, { atoms: 0, objects: 0 });                 // one import is one undo step
    await tool(pg, "redo"); await tp8Same("redo");
  });
  await step("tp:import by touch (a tablet): Open a file is tapped and the CSV chosen; the page equals the golden; one undo step", async () => {
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true }));   // a tablet page of its own: the ids start at 1 as in the golden
    await want(pg, { atoms: 0 });
    const ob = await pg.locator('[data-testid="d2-open"]').boundingBox();
    const [chooser] = await Promise.all([pg.waitForEvent("filechooser"), pg.touchscreen.tap(ob.x + ob.width / 2, ob.y + ob.height / 2)]);      // Open a file, by a tap
    await chooser.setFiles({ name: "tps.csv", mimeType: "text/csv", buffer: Buffer.from(tp8Csv) });
        await until(pg, `${STATE}.atoms > 0`); await tool(pg, "fit"); await frames(pg);
    await tp8Same("touch");
    await tool(pg, "undo"); await want(pg, { atoms: 0, objects: 0 });
  });
  await step("tp:import refuses a list with a bad SMILES, an unknown parent and a cycle in words, adds nothing, and the drawing before it stays", async () => {
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));   // the Add field is on the page of a desktop
    await pg.fill("#d2-text", "CCO"); await pg.click("#d2-add"); await want(pg, { atoms: 3 });
    const before = await tp8Doc();
    await pg.fill("#d2-text", tp8Bad); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await until(pg, "document.querySelector('#d2-note').textContent.length > 0");
    eq(await pg.innerText("#d2-note"), await pg.evaluate("I18N.t('error.draw2.tpRows')"));
    eq(await tp8Doc(), before);                                                       // nothing was added
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.state()")).notice.what, "3, 4, 5, 6", "the lines of the failing rows");
  });
  // tp-import-equal: a list of eight equal molecules (a parent and seven equal products) is imported at once, by mouse, by keyboard and by touch:
  // the page finishes within the wait of the step and holds the golden of tests/data/log/tp-import.json (the last case), one undo step
  const tpe = tp8.cases[tp8.cases.length - 1], tpeCsv = tpe.request.commands[0].args.csv;
  const tpeSame = async what => { eq(await tp8Doc(), tpe.out.mzdraw, what + ": document"); eq(await tp8Svg(), tpe.out.svg, what + ": picture"); };
  await step("tp:import of eight equal molecules by mouse (the Add button clicked) and by keyboard (Enter): the page answers and equals the golden, one undo step", async () => {
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));   // ids start at 1 as in the golden
    await pg.fill("#d2-text", tpeCsv); await pg.click("#d2-add");                     // mouse
    await want(pg, { atoms: 48 }); await tool(pg, "fit"); await frames(pg);
    await tpeSame("mouse");
    await tool(pg, "undo"); await want(pg, { atoms: 0, objects: 0 });
    await tool(pg, "clear"); await tool(pg, "redo"); await want(pg, { atoms: 48 });
    await tool(pg, "undo"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", tpeCsv); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");     // keyboard
    await want(pg, { atoms: 48 }); await tool(pg, "fit"); await frames(pg);
    await tpeSame("keyboard");
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); await until(pg, `${STATE}.selected >= 48`);                           // the page still answers: select all, then the live check
    await tool(pg, "undo"); await want(pg, { atoms: 0 });
  });
  await step("tp:import of eight equal molecules by touch (a tablet): Open a file is tapped and the CSV chosen; the page equals the golden", async () => {
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true }));
    const ob = await pg.locator('[data-testid="d2-open"]').boundingBox();
    const [chooser] = await Promise.all([pg.waitForEvent("filechooser"), pg.touchscreen.tap(ob.x + ob.width / 2, ob.y + ob.height / 2)]);
    await chooser.setFiles({ name: "equal.csv", mimeType: "text/csv", buffer: Buffer.from(tpeCsv) });
    await want(pg, { atoms: 48 }); await tool(pg, "fit"); await frames(pg);
    await tpeSame("touch");
    await shot(pg, "tp-import-equal");
  });
  await ctx.close();

  // tp-09: the TP table of the pathway, written by the Save list (JSON and CSV): the download is the bytes of `save` and of the golden of
  // tests/data/log/tp-table.json (the masses come from the engine of the bridge), by keyboard, by touch and by a pen; what a table could not fill is said in words
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  const tp9 = JSON.parse(readFileSync(path.join(root, "tests/data/log/tp-table.json"), "utf8")).values;
  const tp9Gold = { "tptable-csv": tp9[0].out, tptable: tp9[1].out }, tp9File = { "tptable-csv": "drawing.tptable.csv", tptable: "drawing.tptable.json" };
  const tp9Bad = tp9[4].request.commands[0].args.csv;
  await step("TP table by keyboard: the list is put in the Add field, the two table entries of the Save list are focused and pressed with Enter; each download is the bytes of save() and of the golden", async () => {
    await pg.fill("#d2-text", tp8Csv); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await until(pg, `${STATE}.atoms > 0`); await tool(pg, "fit"); await frames(pg);
    await reveal(pg, "#d2-ex-tptable-csv"); await shotEl(pg, "#d2-fly-saveas", "tp09-save-list");           // the Save list with the two table entries (deviceScaleFactor 2)
    for (const kind of ["tptable-csv", "tptable"]) {
      await reveal(pg, `#d2-ex-${kind}`); await pg.focus(`#d2-ex-${kind}`);
      const [dl] = await Promise.all([pg.waitForEvent("download"), pg.keyboard.press("Enter")]);
      eq(dl.suggestedFilename(), tp9File[kind]);
      const file = readFileSync(await dl.path(), "utf8");
      eq(file, await pg.evaluate(`window.MZDRAW.save(${JSON.stringify(kind)})`), kind + ": the download is save()");
      eq(file, tp9Gold[kind], kind + ": the golden");
      eq(await pg.innerText("#d2-ex-note"), "", "nothing was left empty: no note");
    }
    const rows = tp9Gold["tptable-csv"].trim().split("\n"); eq([rows.length, rows[0].split(",").length], [14, 16]);
  });
  await step("TP table as JSON is read back: the file saved from the Save list by the mouse is opened again with the file button, put in the Add field by keyboard and opened by a tap; each time the table is the golden again and the page says a table was read", async () => {
    const table = async how => {
      await until(pg, `${STATE}.atoms > 0`);
      eq(await pg.evaluate("window.MZDRAW.save('tptable')"), tp9Gold.tptable, how + ": the JSON of the table is the golden again");
      eq(await pg.evaluate("window.MZDRAW.save('tptable-csv')"), tp9Gold["tptable-csv"], how + ": and so is the CSV");
      assert((await pg.innerText("#d2-note")).includes(await pg.evaluate("I18N.t('draw2.import.tpTableIgnored', { n: 7 })")), how + ": the page says the computed columns were not read: " + await pg.innerText("#d2-note"));
    };
    // mouse: the JSON entry of the Save list, then the file button with that file
    await reveal(pg, "#d2-ex-tptable");
    const [dl] = await Promise.all([pg.waitForEvent("download"), pg.click("#d2-ex-tptable")]);
    const file = readFileSync(await dl.path(), "utf8"); eq(file, tp9Gold.tptable);
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await reveal(pg, '[data-testid="d2-open"]');
    let [chooser] = await Promise.all([pg.waitForEvent("filechooser"), pg.click('[data-testid="d2-open"]')]);
    await chooser.setFiles({ name: dl.suggestedFilename(), mimeType: "application/json", buffer: Buffer.from(file) });
    await table("mouse");
    await tool(pg, "undo"); await want(pg, { atoms: 0 });  // one undo step
    await tool(pg, "redo"); await until(pg, `${STATE}.atoms > 0`);
    // keyboard: the text of the file in the Add field, Enter on Add
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", file); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await table("keyboard");
    // touch: the file button tapped
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await reveal(pg, '[data-testid="d2-open"]');
    const ob = await pg.locator('[data-testid="d2-open"]').boundingBox();
    [chooser] = await Promise.all([pg.waitForEvent("filechooser"), pg.touchscreen.tap(ob.x + ob.width / 2, ob.y + ob.height / 2)]);
    await chooser.setFiles({ name: "drawing.tptable.json", mimeType: "application/json", buffer: Buffer.from(file) });
    await table("touch");
    // a table that names a column it does not have is refused in words and adds nothing
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", JSON.stringify({ format: "tptable/1", columns: ["tp_id", "smiles", "colour"], rows: [] })); await pg.click("#d2-add");
    await until(pg, "document.querySelector('#d2-note').textContent.length > 0");
    eq(await pg.innerText("#d2-note"), await pg.evaluate("I18N.t('error.draw2.tpHeader')")); eq((await state(pg)).atoms, 0);
  });
  // tp-reaction-type: the reaction of an edge of a model stands before the label of its arrow and is the last column of the TP table; the downloads are the
  // goldens of tests/data/log/tp-reaction.json (masses of the engine of the bridge), by keyboard, by touch and by a pen
  await step("reaction type: a model whose edges name their reaction is added by keyboard, the arrows say it; the TP table (CSV by keyboard and by a tap, JSON by a pen) has it as its last column and is the golden; the check reads it", async () => {
    const rx = JSON.parse(readFileSync(path.join(root, "tests/data/log/tp-reaction.json"), "utf8")).values;
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", JSON.stringify(rx[0].request.commands[0].args.model)); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await want(pg, { atoms: 31 }); await tool(pg, "fit"); await frames(pg);
    const svg = await pg.evaluate("window.MZDRAW.save('svg')");
    assert(svg.includes(">hydroxylation +O</text>") && svg.includes(">alcohol oxidation -2H</text>"), "the reaction stands before the label of each arrow");
    await shot(pg, "tp-reaction-type");                                                                        // deviceScaleFactor 2
    const c = JSON.parse(await pg.evaluate("window.MZDRAW.save('pathway-check')"));
    eq([c.ok, c.engine, c.edges.map(e => e.reaction).sort()], [true, true, ["alcohol oxidation", "hydroxylation", "hydroxylation"]]);
    // by keyboard: the CSV entry of the Save list focused and pressed with Enter
    await reveal(pg, "#d2-ex-tptable-csv"); await pg.focus("#d2-ex-tptable-csv");
    let [dl] = await Promise.all([pg.waitForEvent("download"), pg.keyboard.press("Enter")]);
    const csv = readFileSync(await dl.path(), "utf8");
    eq(csv, rx[0].out, "keyboard: the CSV is the golden");
    const lines = csv.trim().split("\n"); assert(lines[0].endsWith(",identifier,reaction") && lines.filter(l => l.endsWith(",hydroxylation")).length === 2 && lines.some(l => l.endsWith(",alcohol oxidation")), "the last column is the reaction");
    // by touch: the same entry tapped
    await reveal(pg, "#d2-ex-tptable-csv");
    let b = await pg.locator("#d2-ex-tptable-csv").boundingBox();
    [dl] = await Promise.all([pg.waitForEvent("download"), pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2)]);
    eq(readFileSync(await dl.path(), "utf8"), rx[0].out, "tap: the CSV is the golden");
    // by a pen: the JSON entry
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, "#d2-ex-tptable");
    b = await pg.locator("#d2-ex-tptable").boundingBox();
    const px = b.x + b.width / 2, py = b.y + b.height / 2;
    [dl] = await Promise.all([pg.waitForEvent("download"), (async () => { for (const [type, buttons] of [["mouseMoved", 0], ["mousePressed", 1], ["mouseReleased", 0]]) await cdp.send("Input.dispatchMouseEvent", { type, x: px, y: py, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 }); })()]);
    eq(readFileSync(await dl.path(), "utf8"), rx[1].out, "pen: the JSON is the golden");
    // a reaction that cannot stand before a label: nothing is added, the line of the edge is named
    const bad = JSON.parse(JSON.stringify(rx[0].request.commands[0].args.model)); bad.edges[0].reaction = "O-Dealkylation";
    const before = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await pg.fill("#d2-text", JSON.stringify(bad)); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await until(pg, "document.querySelector('#d2-note').textContent.length > 0");
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), before, "nothing was added");
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.state()")).notice.what, "5", "the line of the failing edge");
  });
  // tp-arrow-text-along: the text of a sloped arrow is set along its shaft. The display list carries the turn (op 8 ... op 9, the angle from Rust), the canvas
  // paints it, the SVG is the golden of tests/data/log/arrow-text.json; by keyboard, by touch and by a pen
  await step("arrow text along the shaft: a pathway with reaction words is added by keyboard, by touch (Open a file) and by a pen; the SVG is the golden, the display list turns the text of the sloped arrows only, and the ink the canvas painted for it lies along the shaft", async () => {
    const at = JSON.parse(readFileSync(path.join(root, "tests/data/log/arrow-text.json"), "utf8")).cases[5];
    const model = JSON.stringify(at.request.commands[0].args.model);
    // the turns of the display list, each with the font size and the text it turns (walked as the painter walks it)
    const turns = () => pg.evaluate(`(() => { const d = Array.from(window.MZDRAW.scene()), s = window.MZDRAW.strings ? window.MZDRAW.strings() : null, out = []; let open = null;
      for (let i = 0; i < d.length;) { const op = d[i];
        if (op === 8) { open = { x: d[i + 1], y: d[i + 2], a: d[i + 3], n: 0 }; out.push(open); i += 4; }
        else if (op === 9) { open = null; i += 1; }
        else if (op === 2) { if (open) { open.n++; open.size = d[i + 3]; } i += 7; }
        else if (op === 7) { if (open) { open.n++; open.size = d[i + 3]; } i += 13; }
        else i += op === 1 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5; }
      return out; })()`);
    // the direction of the ink the canvas holds around a turned text, away from the shaft (the principal axis of the dark pixels), in degrees
    const inkAngle = t => pg.evaluate(t => { const cv = /** @type {HTMLCanvasElement} */ (document.querySelector("#d2-canvas")), dpr = devicePixelRatio || 1, g = cv.getContext("2d");
      const R = Math.round(4.2 * t.size * dpr), cx = Math.round(t.x * dpr), cy = Math.round(t.y * dpr), im = g.getImageData(cx - R, cy - R, 2 * R + 1, 2 * R + 1).data;
      const a = t.a * Math.PI / 180, nx = -Math.sin(a), ny = Math.cos(a); let n = 0, sx = 0, sy = 0, sxx = 0, syy = 0, sxy = 0;
      for (let y = -R; y <= R; y++) for (let x = -R; x <= R; x++) { if (x * x + y * y > R * R) continue; const k = 4 * ((y + R) * (2 * R + 1) + x + R);
        if (im[k + 3] < 128 || im[k] + im[k + 1] + im[k + 2] > 380) continue;
        if (Math.abs(x * nx + y * ny) > 0.62 * t.size * dpr) continue;                                       // the shaft and what lies beyond it are not the text
        n++; sx += x; sy += y; sxx += x * x; syy += y * y; sxy += x * y; }
      const mx = sx / n, my = sy / n; return [n, 0.5 * Math.atan2(2 * (sxy / n - mx * my), (sxx / n - mx * mx) - (syy / n - my * my)) * 180 / Math.PI]; }, t);
    const same = async what => {
      eq(await pg.evaluate("window.MZDRAW.save('svg')"), at.out.svg, what + ": the SVG is the golden");
      const t = await turns();
      // two arrows of the four are sloped: each has its own text turned alone; the two level ones (the middle one of the fan is level within the last decimal of the document) have none
      eq([t.length, t.every(x => x.n === 1)], [2, true], what + ": the texts of the two sloped arrows are turned, each alone; the level ones are not");
      const steep = t.filter(x => Math.abs(x.a) > 10);
      eq([steep.length, steep.map(x => Math.sign(x.a)).sort()], [2, [-1, 1]], what + ": one rises, one falls");
      for (const x of steep) { const [n, ink] = await inkAngle(x); assert(n > 40 && Math.abs(ink - x.a) < 8, `${what}: the ink of the text lies along the shaft (${ink.toFixed(1)} for ${x.a.toFixed(1)}, ${n} pixels)`); }
    };
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
    await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", model); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await want(pg, { atoms: 39 }); await tool(pg, "fit"); await frames(pg);
    await same("keyboard"); await shot(pg, "tp-arrow-text-along");                                           // deviceScaleFactor 2
    // by touch, on a tablet: Open a file is tapped and the model chosen
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true }));
    await want(pg, { atoms: 0 });
    const ob = await pg.locator('[data-testid="d2-open"]').boundingBox();
    const [chooser] = await Promise.all([pg.waitForEvent("filechooser"), pg.touchscreen.tap(ob.x + ob.width / 2, ob.y + ob.height / 2)]);
    await chooser.setFiles({ name: "pathway.json", mimeType: "application/json", buffer: Buffer.from(model) });
    await want(pg, { atoms: 39 }); await tool(pg, "fit"); await frames(pg);
    await same("touch"); await shot(pg, "tp-arrow-text-along-tablet");
    // by a pen: the Add button pressed with a pen
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
    await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", model);
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, "#d2-add"); await pg.focus("#d2-add"); await frames(pg);
    const bb = await pg.locator("#d2-add").boundingBox(), px = bb.x + bb.width / 2, py = bb.y + bb.height / 2;
    for (const [type, buttons] of [["mouseMoved", 0], ["mousePressed", 1], ["mouseReleased", 0]]) await cdp.send("Input.dispatchMouseEvent", { type, x: px, y: py, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
    await want(pg, { atoms: 39 }); await tool(pg, "fit"); await frames(pg);
    await same("pen");
  });
  // tp-dir-down: the direction "down" of the pathway layout goes DOWN the page (it went up: the document's y is up and the frame was only transposed);
  // the binary tree of tests/data/log/pathway-page.json, by keyboard, by touch and by a pen
  await step("pathway direction down: the direction is chosen by keyboard, Arrange pathway is pressed by keyboard, tapped and pressed with a pen; the drawing is the golden, every arrow points down the page on the canvas and each press is one undo step", async () => {
    const g = JSON.parse(readFileSync(path.join(root, "tests/data/log/pathway-page.json"), "utf8")).cases[1];
    const PT = '[data-testid="d2-pathway-tree"]', DIR = '[id="d2-style-pathway.dir"]';
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
    await want(pg, { atoms: 0 });
    const saved = what => pg.evaluate(`window.MZDRAW.save(${JSON.stringify(what)})`);
    await pg.evaluate(t => /** @type {any} */ (window).MZDRAW.open(t), g.request.import); await tool(pg, "fit"); await tool(pg, "select"); await frames(pg);
    const messy = await saved("mzdraw");
    // by keyboard: the select of the direction reached with the focus, End picks the last choice, "down"
    if (!(await pg.evaluate("document.querySelector('#d2-style-more').open"))) await pg.click("#d2-style-more summary");
    await pg.focus(DIR); await pg.keyboard.press("End"); eq(await pg.inputValue(DIR), "down");
    await until(pg, "JSON.parse(window.MZDRAW.style()).style['pathway.dir'] === 'down'");
    // the shafts the canvas paints for the anchored arrows (the display list, pixels with y down): the head below the tail
    const down = async what => {
      eq(await saved("mzdraw"), g.out.mzdraw, what + ": the document is the golden"); eq(await saved("svg"), g.out.svg, what + ": the SVG is the golden");
      const doc = JSON.parse(await saved("mzdraw")), arrows = doc.objects.filter(o => o.t === "arrow" && o.from && o.to);
      assert(arrows.length === 14 && arrows.every(o => o.y2 < o.y - 0.5), what + ": every arrow of the document points to a smaller y (y is up)");
      const heads = await pg.evaluate("(() => { const d = Array.from(window.MZDRAW.scene()), out = []; let last = null; for (let i = 0; i < d.length;) { const op = d[i]; if (op === 1) { last = [d[i + 2], d[i + 4]]; i += 7; } else if (op === 6) { if (last) out.push([last[0], d[i + 2]]); last = null; i += 8; } else { last = null; i += op === 2 ? 7 : op === 7 ? 13 : op === 3 ? 6 : op === 8 ? 4 : op === 9 ? 1 : 5; } } return out; })()");
      assert(heads.length === 14 && heads.every(([tail, head]) => head > tail + 5), what + ": on the canvas the head of every arrow is below its tail");
    };
    await reveal(pg, PT); await pg.focus(PT); await pg.keyboard.press("Enter"); await frames(pg);
    await down("keyboard"); await tool(pg, "fit"); await shot(pg, "tp-dir-down");                           // deviceScaleFactor 2
    await tool(pg, "undo"); eq(await saved("mzdraw"), messy, "one undo step");
    // by touch
    await reveal(pg, PT); await pg.tap(PT); await frames(pg); await down("tap");
    await tool(pg, "undo"); eq(await saved("mzdraw"), messy);
    // by a pen
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, PT);
    const b = await pg.locator(PT).boundingBox(), px = b.x + b.width / 2, py = b.y + b.height / 2;
    for (const [type, buttons] of [["mouseMoved", 0], ["mousePressed", 1], ["mouseReleased", 0]]) await cdp.send("Input.dispatchMouseEvent", { type, x: px, y: py, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
    await frames(pg); await down("pen");
    await pg.selectOption(DIR, "right");
  });
  // tp-table-canvas: the button TP table turns the pathway into a table on the canvas (the command `tp:table` with the headers in the words of the page); the
  // drawing is the replay of the golden request of tests/data/log/tp-table-canvas.json, by mouse, by touch and by a pen; the keyboard undoes it
  await step("TP table on the canvas: a model is added by keyboard, the button TP table is clicked, tapped and pressed with a pen; each time the drawing and the SVG are the replay of the golden request, Ctrl+Z brings the scheme back; a second press is refused in words", async () => {
    const tc = JSON.parse(readFileSync(path.join(root, "tests/data/log/tp-table-canvas.json"), "utf8")).values;
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
    await want(pg, { atoms: 0 });
    const TT = '[data-testid="d2-tp-table"]';
    const saved = what => pg.evaluate(`window.MZDRAW.save(${JSON.stringify(what)})`);
    const words = await pg.evaluate("({ tentative: I18N.t('draw2.status.tentative'), not_detected: I18N.t('draw2.status.notDetected') })");
    const replayed = out => { const r = JSON.parse(JSON.stringify(tc[1].request)); r.commands[0].args.words = words; r.out = out; return pg.evaluate(q => window.MZDRAW.replay_glue(JSON.stringify(q)), r); };
    await pg.fill("#d2-text", JSON.stringify(tc[1].request.commands[0].args.model)); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await want(pg, { atoms: 32 }); await tool(pg, "fit"); await frames(pg);
    const scheme = await saved("mzdraw");
    const table = await replayed("mzdraw"), svg = await replayed("svg");
    const isTable = async what => {
      eq(await saved("mzdraw"), table, what + ": the document is the replay of the golden request");
      eq(await saved("svg"), svg, what + ": the SVG is the replay of the golden request");
      eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.tpTable')"), what + ": the line says it");
    };
    const back = async () => { await pg.locator("#d2-canvas").focus(); await pg.keyboard.press("Control+z"); eq(await saved("mzdraw"), scheme, "Ctrl+Z brings the scheme back"); };
    // by mouse
    await tool(pg, "tp-table"); await frames(pg); await isTable("mouse");
    assert(svg.includes(">Monoisotopic mass</tspan>") || svg.includes(">Monoisotopic mass</text>"), "the header in the words of the page");
    assert(svg.includes(">92.0626</text>") && svg.includes(">+15.9949</text>") && svg.includes(">hydroxylation</text>"), "the masses of the engine and the reaction are cells");
    await tool(pg, "fit"); await shot(pg, "tp-table-canvas");                                               // deviceScaleFactor 2
    await back();
    // by touch
    await reveal(pg, TT); await pg.tap(TT); await frames(pg); await isTable("tap");
    await back();
    // by a pen
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, TT);
    const b = await pg.locator(TT).boundingBox(), px = b.x + b.width / 2, py = b.y + b.height / 2;
    for (const [type, buttons] of [["mouseMoved", 0], ["mousePressed", 1], ["mouseReleased", 0]]) await cdp.send("Input.dispatchMouseEvent", { type, x: px, y: py, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
    await frames(pg); await isTable("pen");
    // a second press: a table has no pathway, the refusal in words, nothing changes
    await tool(pg, "tp-table"); await frames(pg);
    eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('error.draw2.schemeEmpty')"));
    eq(await saved("mzdraw"), table, "nothing changed");
  });
  await step("TP table says what it left empty: a salt, a charged structure and an adduct the engine lacks are three notes in words, and the file is still written", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", tp9Bad); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await until(pg, `${STATE}.atoms > 0`);
    await reveal(pg, "#d2-ex-tptable-csv"); await pg.focus("#d2-ex-tptable-csv");
    const [dl] = await Promise.all([pg.waitForEvent("download"), pg.keyboard.press("Enter")]);
    const file = readFileSync(await dl.path(), "utf8"); eq(file, await pg.evaluate("window.MZDRAW.save('tptable-csv')"));
    const words = await pg.evaluate("['tpMass', 'tpCharged', 'tpAdduct'].map(k => I18N.t('draw2.export.' + k, { n: 1 })).join(' ')");
    eq(await pg.innerText("#d2-ex-note"), words); eq(await pg.innerText("#d2-live"), words);
    assert(words.includes("mass engine refused") && words.includes("Charged structures") && words.includes("adduct is not one of"), "the three notes have words");
    await shotEl(pg, "#d2-fly-saveas", "tp09-save-notes");
  });
  await step("TP table by touch (a tablet) and by a pen: the table entry is tapped, then pressed with a pen; both downloads are the bytes of the golden", async () => {
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true }));
    await want(pg, { atoms: 0 });
    const ob = await pg.locator('[data-testid="d2-open"]').boundingBox();
    const [chooser] = await Promise.all([pg.waitForEvent("filechooser"), pg.touchscreen.tap(ob.x + ob.width / 2, ob.y + ob.height / 2)]);
    await chooser.setFiles({ name: "tps.csv", mimeType: "text/csv", buffer: Buffer.from(tp8Csv) });
    await until(pg, `${STATE}.atoms > 0`); await tool(pg, "fit"); await frames(pg);
    await reveal(pg, "#d2-ex-tptable-csv");
    const b = await pg.locator("#d2-ex-tptable-csv").boundingBox();
    const [dl] = await Promise.all([pg.waitForEvent("download"), pg.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2)]);
    eq(readFileSync(await dl.path(), "utf8"), tp9Gold["tptable-csv"]);
    await reveal(pg, "#d2-ex-tptable-csv"); await shotEl(pg, "#d2-fly-saveas", "tp09-save-list-tablet");
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, "#d2-ex-tptable");
    const bb = await pg.locator("#d2-ex-tptable").boundingBox(), pen = { x: bb.x + bb.width / 2, y: bb.y + bb.height / 2, button: "left", clickCount: 1, pointerType: "pen" };
    const [dl2] = await Promise.all([pg.waitForEvent("download"), (async () => { await cdp.send("Input.dispatchMouseEvent", { type: "mousePressed", ...pen }); await cdp.send("Input.dispatchMouseEvent", { type: "mouseReleased", ...pen }); })()]);
    eq(readFileSync(await dl2.path(), "utf8"), tp9Gold.tptable);
  });
  await ctx.close();

  // pathway-draw: the declarative model `pathway/1` taken by the Add field and the file button (the command `pathway:build`), by keyboard, by touch and by a
  // pen; the page equals the golden of tests/data/log/pathway-draw.json (the SVG, and the checks with the engine of the bridge); a refused model changes nothing
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  const pdModel = readFileSync(path.join(root, "tests/data/pathway-draw/oxidation.json"), "utf8");
  const pdGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/pathway-draw.json"), "utf8")).values;
  const pdSame = async what => {
    // the page gives the editor the words of its language for the status (data STATUS_TEXT): the SVG is the replay of the same request with those words
    const words = await pg.evaluate("({ tentative: I18N.t('draw2.status.tentative'), not_detected: I18N.t('draw2.status.notDetected') })");
    const withWords = JSON.parse(JSON.stringify(pdGold[4].request)); withWords.commands[0].args.words = words;
    eq(await pg.evaluate("window.MZDRAW.save('svg')"), await pg.evaluate(r => window.MZDRAW.replay(JSON.stringify(r)), withWords), what + ": the SVG is the replay of the request with the page's words");
    assert((await pg.evaluate("window.MZDRAW.save('svg')")).includes("Benzoic acid (" + words.tentative + ")"), what + ": the status in the words of the page");
    eq(await pg.evaluate("window.MZDRAW.save('pathway-check')"), pdGold[0].out, what + ": the checks are the golden (masses and ions of the engine)");
    eq(await pg.evaluate("window.MZDRAW.save('ket')"), pdGold[6].out, what + ": the KET is the golden");
  };
  await step("pathway model by keyboard: the model is put in the Add field and Enter pressed; the drawing, the checks and the vector outputs are the goldens; one undo and one redo; a refused model changes nothing and says its lines", async () => {
    await pg.fill("#d2-text", pdModel); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await want(pg, { atoms: 32 }); await tool(pg, "fit"); await frames(pg);
    await pdSame("keyboard");
    const c = JSON.parse(await pg.evaluate("window.MZDRAW.save('pathway-check')"));
    eq([c.ok, c.engine, c.counts.nodes, c.counts.edges, c.counts.arrow_box_crossings], [true, true, 4, 3, 0]);
    await shot(pg, "pathway-draw");                                                                            // deviceScaleFactor 2
    await tool(pg, "undo"); await want(pg, { atoms: 0 }); await tool(pg, "redo"); await want(pg, { atoms: 32 });
    await pdSame("redo");
    // a model with two errors: nothing is added, the live line names the lines, the error has its words
    const bad = JSON.parse(pdModel); bad.nodes[1].status = "maybe"; bad.edges[0].to = "nowhere";
    const before = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    await pg.fill("#d2-text", JSON.stringify(bad)); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await until(pg, "document.querySelector('#d2-note').textContent.length > 0");
    const words = await pg.evaluate("I18N.t('error.draw2.pathRows')");
    eq(await pg.innerText("#d2-note"), words); assert(words.includes("none of it was drawn"), words);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), before, "nothing was added");
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.state()")).notice.what, "2, 5", "the lines of the failing nodes and edges");
    // the check of the drawing, asked from the page for another polarity, is the same document with the negative ions only
    const neg = JSON.parse(await pg.evaluate(`window.MZDRAW.replay(JSON.stringify({ import: window.MZDRAW.save('mzdraw'), out: 'pathway-check', args: { polarity: 'negative' } }))`));
    assert(neg.nodes.every(n => n.ions.every(i => i.adduct.endsWith("-"))), "negative ions only");
  });
  await step("pathway model by touch (a tablet): Open a file is tapped and the model chosen; the page equals the goldens", async () => {
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true }));
    await want(pg, { atoms: 0 });
    const ob = await pg.locator('[data-testid="d2-open"]').boundingBox();
    const [chooser] = await Promise.all([pg.waitForEvent("filechooser"), pg.touchscreen.tap(ob.x + ob.width / 2, ob.y + ob.height / 2)]);
    await chooser.setFiles({ name: "pathway.json", mimeType: "application/json", buffer: Buffer.from(pdModel) });
    await want(pg, { atoms: 32 }); await tool(pg, "fit"); await frames(pg);
    await pdSame("touch");
    await shot(pg, "pathway-draw-tablet");
  });
  await step("pathway model by a pen: the Add button is pressed with a pen; the page equals the goldens", async () => {
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));   // the Add field is on the page of a desktop
    await want(pg, { atoms: 0 });
    await pg.fill("#d2-text", pdModel);
    const cdp = await pg.context().newCDPSession(pg);
    await reveal(pg, "#d2-add"); await pg.focus("#d2-add"); await frames(pg);                                // the panel settles when the text field loses the focus
    const bb = await pg.locator("#d2-add").boundingBox(), px = bb.x + bb.width / 2, py = bb.y + bb.height / 2;
    for (const [type, buttons] of [["mouseMoved", 0], ["mousePressed", 1], ["mouseReleased", 0]]) await cdp.send("Input.dispatchMouseEvent", { type, x: px, y: py, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
    await want(pg, { atoms: 32 }); await frames(pg);
    await pdSame("pen");
  });
  // tp-scheme-captions: the lines under a structure (its name, the m/z lines) take room in the pathway layout and the arrows are clipped at them; the page
  // equals the replay of the golden requests of tests/data/log/pathway-captions.json (with the page's words for the status), by keyboard, by touch and by a pen
  await step("pathway captions: with the m/z lines shown, the model added by keyboard is laid out with every caption clear; the page equals the replay of the golden; Arrange pathway down the page by a tap and by a pen equals the replay of the command, one undo step; the check counts no line on anything", async () => {
    const capGold = JSON.parse(readFileSync(path.join(root, "tests/data/log/pathway-captions.json"), "utf8")).cases;
    const PT = '[data-testid="d2-pathway-tree"]', SEL = '[id="d2-style-display.values"]';
    const saved = what => pg.evaluate(`window.MZDRAW.save(${JSON.stringify(what)})`);
    const words = await pg.evaluate("({ tentative: I18N.t('draw2.status.tentative'), not_detected: I18N.t('draw2.status.notDetected') })");
    const replayed = (gold, out) => { const r = JSON.parse(JSON.stringify(gold.request)); r.commands[0].args.words = words; r.out = out; return pg.evaluate(q => window.MZDRAW.replay_glue(JSON.stringify(q)), r); };
    const clear = async what => { const c = JSON.parse(await saved("pathway-check")); eq([c.engine, c.counts.under_box_overlaps, c.counts.arrow_box_crossings], [true, 0, 0], what + ": no line under a structure on anything"); };
    // a new page: the ids of the drawing start at 1, as in the replay of the golden request
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
    await want(pg, { atoms: 0 });
    // by keyboard: the select of the calculated values reached with the focus, then the model in the Add field and Enter
    if (!(await pg.evaluate("document.querySelector('#d2-style-more').open"))) await pg.click("#d2-style-more summary");
    await pg.focus(SEL); await pg.keyboard.press("End"); eq(await pg.inputValue(SEL), "mz");
    await pg.fill("#d2-text", pdModel); await pg.focus("#d2-add"); await pg.keyboard.press("Enter");
    await want(pg, { atoms: 32 }); await tool(pg, "fit"); await frames(pg);
    const built = await saved("mzdraw"), svg = await saved("svg");
    eq(built, await replayed(capGold[0], "mzdraw"), "keyboard: the document is the replay of the golden request");
    eq(svg, await replayed(capGold[0], "svg"), "keyboard: the SVG is the replay of the golden request");
    assert(svg.includes(">[M+H]+ 93.0699</text>") && svg.includes(">[M-H]- 121.0295</text>"), "the m/z lines of the engine are under the structures");
    await clear("as built"); await shot(pg, "tp-scheme-captions");                                          // deviceScaleFactor 2
    // by touch: the pathway is already laid out with its captions, so a tap on Arrange pathway changes nothing
    await reveal(pg, PT); await pg.tap(PT); await frames(pg);
    eq(await saved("mzdraw"), built, "tap: already laid out");
    // down the page, by touch: the layout the same command gives natively for the same drawing, the arrows clipped at the captions
    await pg.selectOption('[id="d2-style-pathway.dir"]', "down"); await until(pg, "JSON.parse(window.MZDRAW.style()).style['pathway.dir'] === 'down'");
    const down = out => pg.evaluate(q => window.MZDRAW.replay_glue(JSON.stringify(q)), { import: built, set: ["pathway.dir=down", "display.values=mz"], commands: [{ command: "pathway:tree" }], out });
    await reveal(pg, PT); await pg.tap(PT); await frames(pg);
    const turned = await saved("mzdraw");
    assert(turned !== built, "the layout moved the structures");
    eq(turned, await down("mzdraw"), "tap: the document is the replay of the command"); eq(await saved("svg"), await down("svg"), "tap: the SVG is the replay of the command");
    await clear("tap, down"); await tool(pg, "fit"); await shot(pg, "tp-scheme-captions-down");
    await tool(pg, "undo"); eq(await saved("mzdraw"), built, "one undo step");
    // by a pen: the same button, the same drawing; a second press changes nothing
    const cdp = await pg.context().newCDPSession(pg);
    const press = async () => {
      await reveal(pg, PT);
      const b = await pg.locator(PT).boundingBox(), px = b.x + b.width / 2, py = b.y + b.height / 2;
      for (const [type, buttons] of [["mouseMoved", 0], ["mousePressed", 1], ["mouseReleased", 0]]) await cdp.send("Input.dispatchMouseEvent", { type, x: px, y: py, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons, clickCount: 1 });
      await frames(pg);
    };
    await press(); eq(await saved("mzdraw"), turned, "pen: the same layout"); await clear("pen");
    await press(); eq(await saved("mzdraw"), turned, "a second layout changes nothing");
    await pg.selectOption('[id="d2-style-pathway.dir"]', "right"); await pg.selectOption(SEL, "off");
  });
  await ctx.close();

  // plan-16: an agent's proposal shown as a layer, accepted or rejected hunk by hunk
  const SMI = "CCO.CC(=O)N.CCCl.c1ccccc1";
  const EDIT = [{ op: "atom.set", id: 3, el: "S" }, { op: "atom.add", id: 30, el: "C", x: 5.2321, y: 1.866 }, { op: "bond.add", id: 31, a: 7, b: 30, o: 1 },
    { op: "remove", atoms: [10], bonds: [23] }, { op: "move", atoms: [11, 12, 13, 14, 15, 16], dx: 0.0, dy: -2.0 }];
  const R = (pg, r) => pg.evaluate(r => window.MZDRAW.replay(JSON.stringify(r)), r);
  /** the drawing of four structures, and the patch that `diff` writes for the edit above: its four hunks */
  const proposalSetup = async pg => {
    await tool(pg, "clear");
    await pg.setInputFiles("#d2-file", { name: "four.smi", mimeType: "text/plain", buffer: Buffer.from(SMI) }); await want(pg, { atoms: 16 });
    await tool(pg, "fit");
    const a = await R(pg, { import: SMI, out: "mzdraw" });
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), a);
    const b = await R(pg, { import: SMI, log: EDIT, out: "mzdraw" });
    return { a, patch: JSON.parse(await R(pg, { diff: { a: JSON.parse(a), b: JSON.parse(b) } })) };
  };
  const proposing = pg => pg.evaluate("JSON.parse(window.MZDRAW.state()).proposal");
  /** the pixel of the number of a hunk on the page, read from the display list (a TEXT in the accent colour, 11, with that number) */
  const numberAt = (pg, n) => pg.evaluate(n => {
    const d = window.MZDRAW.scene(), s = window.MZDRAW.strings(), r = document.getElementById("d2-canvas").getBoundingClientRect();
    for (let i = 0; i < d.length;) {
      const op = d[i];
      if (op === 2 && d[i + 4] === 11 && s[d[i + 5]] === String(n)) return [r.x + d[i + 1], r.y + d[i + 2]];
      i += op === 1 || op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5;
    }
    return null;
  }, n);
  /** the patch is given through the field of the structure palette (on a tablet that palette is shown by its menu and tapped) */
  const propose = async (pg, patch, touch = false) => {
    if (touch) await tapPalette(pg, "structure", true);
    if (!await pg.evaluate("document.getElementById('d2-patch-more').open")) await setOpen(pg, "#d2-patch-more", true);
    await pg.fill("#d2-patch", JSON.stringify(patch.ops));
    if (touch) await pg.locator("#d2-propose").tap(); else await pg.click("#d2-propose");
    await until(pg, "!document.getElementById('d2-proposal').hidden");
    if (touch) await tapPalette(pg, "structure", false);
  };
  const accentMarks = pg => pg.evaluate(() => { const d = window.MZDRAW.scene(); let n = 0; for (let i = 0; i < d.length;) { const op = d[i]; const c = op === 1 ? d[i + 6] : op === 2 ? d[i + 4] : op === 3 ? d[i + 5] : op === 6 ? d[i + 7] : d[i + 4]; if (c === 11) n++; i += op === 1 || op === 2 ? 7 : op === 3 ? 6 : op === 6 ? 8 : 5; } return n; });
  const hunkOps = (patch, ns) => ns.flatMap(n => patch.hunks[n - 1].ops);
  const logTail = async (pg, k) => JSON.parse(await pg.evaluate("window.MZDRAW.save('log')")).slice(-k);

  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }));
  await step("proposal, mouse and keyboard: a patch is shown over the drawing and changes nothing; keys walk, accept and reject hunks, each accept one undo step; the page equals the replay of its log", async () => {
    const { a, patch } = await proposalSetup(pg);
    eq(patch.hunks.length, 4);
    const steps0 = JSON.parse(await pg.evaluate("window.MZDRAW.save('log')")).length;
    assert(await accentMarks(pg) === 0, "no mark before the proposal");
    await propose(pg, patch);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), a);                                  // held apart: the drawing is the same
    eq((await proposing(pg)).hunks.map(h => h.n), [1, 2, 3, 4]);
    assert(await accentMarks(pg) >= 4, "the hunks are marked in the accent colour, numbered");
    eq(await pg.locator("#d2-proposal-list li").count(), 4);
    assert((await pg.innerText("#d2-live")).includes(await pg.evaluate("I18N.t('draw2.proposal.at', { n: 1, of: 4 })")), "the live line says where the hunk is and what it does");
    await shot(pg, "plan16-proposal-desktop");
    // the keyboard: ] walks to hunk 2, Enter accepts it (one undo step), [ wraps, Delete rejects the one the keyboard is on
    await pg.focus("#d2-canvas");
    await pg.keyboard.press("]");
    eq((await proposing(pg)).cur, 2);
    assert((await pg.innerText("#d2-live")).includes(await pg.evaluate("I18N.t('draw2.hunk.atomsAdded', { what: '30' })")), "hunk 2 says it adds atom 30: " + await pg.innerText("#d2-live"));
    await pg.keyboard.press("Enter");
    eq((await proposing(pg)).hunks.map(h => h.n), [1, 3, 4]);
    eq(await logTail(pg, patch.hunks[1].ops.length), patch.hunks[1].ops);
    await pg.keyboard.press("[");
    eq((await proposing(pg)).cur, 1);                                                           // hunk 1 is the one before 3 in the ring
    await pg.keyboard.press("Delete");                                                          // rejects hunk 1: nothing in the log
    eq((await proposing(pg)).hunks.map(h => h.n), [3, 4]);
    // a mouse click on the number of hunk 4 gives it the keyboard; a click on Accept in the panel accepts it
    const [x, y] = await numberAt(pg, 4);
    assert(await pg.evaluate(([x, y]) => document.elementFromPoint(x, y)?.id === "d2-canvas", [x, y]), "the number is not covered by the panel");
    await pg.mouse.click(x, y);
    eq((await proposing(pg)).cur, 4);
    await pg.click('#d2-proposal-list button[data-act="accept:4"]');
    eq((await proposing(pg)).hunks.map(h => h.n), [3]);
    await pg.keyboard.press("Control+Enter");                                                   // the last one
    eq(await proposing(pg), null);
    assert(!await pg.isVisible("#d2-proposal"), "the panel is gone with the proposal");
    // the page equals the replay of the request: propose, accept 2, 4, 3 (hunk 1 was rejected)
    const want0 = await R(pg, { import: SMI, propose: patch.ops, accept: [2, 4, 3], out: "mzdraw" });
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), want0);
    eq(await replayEq(pg), { mzdraw: true, svg: true });
    eq(JSON.parse(await pg.evaluate("window.MZDRAW.save('log')")).length - steps0, hunkOps(patch, [2, 4, 3]).length);
    // each accept was one undo step; Ctrl+Z three times brings the drawing back
    for (let i = 0; i < 3; i++) await pg.keyboard.press("Control+z");
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), a);
    // reject all leaves the drawing and the log as they were
    await propose(pg, patch);
    await pg.click("#d2-reject-all");
    eq(await proposing(pg), null); eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), a);
    // a text that is not a patch, and a patch that does not apply, are refused in words
    await pg.fill("#d2-patch", "[1,2]"); await pg.click("#d2-propose");
    eq(await pg.innerText("#d2-patch-note"), await pg.evaluate("I18N.t('error.draw2.proposalPatch')"));
    await pg.fill("#d2-patch", '[{"op":"atom.set","id":99,"el":"N"}]'); await pg.click("#d2-propose");
    assert((await pg.innerText("#d2-patch-note")).length > 0 && await proposing(pg) === null, "refused");
  });
  // a fresh page: Clear leaves the id counter where it was, and the patch is written against the ids of a fresh import
  await ctx.close();
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }));
  await step("proposal keys: Enter, Delete and Alt+[ act on the DRAWING until a hunk has the keyboard (and end the proposal, said at once); Ctrl+Delete rejects all; Escape ends the review", async () => {
    const { a, patch } = await proposalSetup(pg);
    const stale = await pg.evaluate("I18N.t('draw2.say.proposalStale')"), live = async () => (await pg.innerText("#d2-status")).trim().replace(/^.*?(The proposal)/s, "$1");
    const doc = () => pg.evaluate("window.MZDRAW.save('mzdraw')");
    // Enter grows a bond from the focused atom: the drawing, not the proposal
    await propose(pg, patch); await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await pg.keyboard.press("Enter");
    await want(pg, { atoms: 17 });
    eq(await proposing(pg), null); eq(await live(), stale); assert(!await pg.isVisible("#d2-proposal"), "no panel");
    // (each edit is one undo step: Ctrl+Z gives the drawing back, with the ids the patch was written against)
    await pg.keyboard.press("Control+z"); eq(await doc(), a);
    // Delete removes the focused atom
    await propose(pg, patch); await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await pg.keyboard.press("Delete");
    await want(pg, { atoms: 15 });
    eq(await proposing(pg), null); eq(await live(), stale);
    await pg.keyboard.press("Control+z"); eq(await doc(), a);
    // Alt+[ still turns the selection while a proposal is open
    await propose(pg, patch); await pg.focus("#d2-canvas");
    await pg.keyboard.press("Control+a"); eq((await proposing(pg)).hunks.length, 4);
    await pg.keyboard.press("Alt+["); await until(pg, `${STATE}.selected > 0`);
    assert(await doc() !== a, "the selection was turned");
    eq(await proposing(pg), null); eq(await live(), stale);
    await pg.keyboard.press("Control+z"); eq(await doc(), a);
    // Ctrl+Delete rejects all at any time, with no hunk having the keyboard: the drawing is as it was
    await propose(pg, patch); await pg.focus("#d2-canvas");
    await pg.keyboard.press("Control+Delete");
    eq(await proposing(pg), null); eq(await doc(), a);
    // with a hunk on the keyboard Enter is the proposal's, even with an atom focused; Escape ends that review and gives Enter back
    await propose(pg, patch); await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await pg.keyboard.press("]");
    eq((await proposing(pg)).cur, 2);
    await pg.keyboard.press("Escape"); await pg.keyboard.press("Home"); await pg.keyboard.press("Enter");
    await want(pg, { atoms: 17 });
    eq(await proposing(pg), null);
  });
  await ctx.close();

  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true }));
  await step("proposal by touch and by pen: a tap on a hunk number gives it the keyboard and says what it does, a tap on Accept or Reject acts, each accept is one undo step", async () => {
    const cdp = await ctx.newCDPSession(pg);
    const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
    const { a, patch } = await proposalSetup(pg);
    await propose(pg, patch, true);
    const [x, y] = await numberAt(pg, 3);
    assert(await pg.evaluate(([x, y]) => document.elementFromPoint(x, y)?.id === "d2-canvas", [x, y]), "the number is not covered by the panel " + [x, y] + await pg.evaluate(([x, y]) => document.elementFromPoint(x, y)?.outerHTML.slice(0, 80), [x, y]));
    await pg.touchscreen.tap(x, y);
    eq((await proposing(pg)).cur, 3);
    assert((await pg.innerText("#d2-live")).includes(await pg.evaluate("I18N.t('draw2.hunk.atomsChanged', { what: '3' })")), "the live line says what hunk 3 does: " + await pg.innerText("#d2-live"));
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), a);                                  // a tap on a number draws nothing
    await shot(pg, "plan16-proposal-tablet");
    const box = await pg.locator('#d2-proposal-list button[data-act="accept:3"]').boundingBox();
    assert(box.height >= 32 && box.width >= 32, "a finger can hit it: " + JSON.stringify(box));
    await pg.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2);
    eq((await proposing(pg)).hunks.map(h => h.n), [1, 2, 4]);
    eq(await logTail(pg, patch.hunks[2].ops.length), patch.hunks[2].ops);
    // a pen presses the number of hunk 4, then Reject
    const [px, py] = await numberAt(pg, 4);
    await pen("mouseMoved", px, py); await pen("mousePressed", px, py); await pen("mouseReleased", px, py);
    eq((await proposing(pg)).cur, 4);
    const rb = await pg.locator('#d2-proposal-list button[data-act="reject:4"]').boundingBox();
    await pen("mouseMoved", rb.x + rb.width / 2, rb.y + rb.height / 2); await pen("mousePressed", rb.x + rb.width / 2, rb.y + rb.height / 2); await pen("mouseReleased", rb.x + rb.width / 2, rb.y + rb.height / 2);
    eq((await proposing(pg)).hunks.map(h => h.n), [1, 2]);
    await pg.touchscreen.tap(...await pg.evaluate(() => { const r = document.getElementById("d2-accept-all").getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; }));
    eq(await proposing(pg), null);
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), await R(pg, { import: SMI, propose: patch.ops, accept: [3, 1, 2], out: "mzdraw" }));
    eq(await replayEq(pg), { mzdraw: true, svg: true });
    await tool(pg, "undo"); await tool(pg, "undo");                                            // the accept-all (hunks 1 and 2) and the accept of hunk 3
    eq(await pg.evaluate("window.MZDRAW.save('mzdraw')"), a);
  });
  // ---- arch-web-17: calculated values (formula, masses, m/z of adducts); the numbers are the engine's, hand-summed in the tests of the crates ----
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 }));
  const addSmiles = (pg, smiles) => pg.setInputFiles("#d2-file", { name: "values.smi", mimeType: "text/plain", buffer: Buffer.from(smiles) });
  const VT = (key, p) => pg.evaluate(([k, q]) => I18N.t(k, q), [key, p]);
  const sentence = async (mass, average, rest) => `${await VT("draw2.values.mono", { mass })}; ${await VT("draw2.values.average", { mass: average })}; ${rest}.`;
  const valueRows = pg => pg.evaluate("[...document.querySelectorAll('#d2-values li')].map(li => li.textContent)");
  await step("calculated values by mouse and keyboard: the panel gives the masses and the m/z of each structure, one atom selected by keyboard gives its own (cut bond closed with hydrogen), select all gives the whole, Escape clears it; no number is made in JS", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    eq(await valueRows(pg), []);
    await addSmiles(pg, "Cn1cnc2c1c(=O)n(C)c(=O)n2C.CCO"); await want(pg, { atoms: 17 });
    // caffeine C8H10N4O2 194.0804 (8 * 12 + 10 * 1.00782503 + 4 * 14.00307400 + 2 * 15.99491462), ethanol C2H6O 46.0419
    eq(await valueRows(pg), [
      `${await VT("draw2.values.piece", { n: 1 })} ${await sentence("194.0804", "194.1940", "[M+H]+ 195.0877; [M-H]- 193.0731")}`,
      `${await VT("draw2.values.piece", { n: 2 })} ${await sentence("46.0419", "46.0690", "[M+H]+ 47.0491; [M-H]- 45.0346")}`]);
    eq(await pg.innerText("#d2-values-sel"), "");
    await shotEl(pg, "#d2-values", "values-panel");
    // the keyboard: Home focuses the first atom (the methyl of caffeine), Space selects it: CH4 with its bond to the nitrogen closed with hydrogen
    await pg.focus("#d2-canvas"); await pg.keyboard.press("Home"); await pg.keyboard.press(" "); await want(pg, { selected: 1 });
    await until(pg, "document.querySelector('#d2-values-sel').textContent !== ''");
    eq(await pg.innerText("#d2-values-sel"), `${await VT("draw2.values.selection", { formula: "CH4", atoms: 1 })} ${await sentence("16.0313", "16.0430", "[M+H]+ 17.0386; [M-H]- 15.0240")}`);
    await pg.keyboard.press("Control+a"); await want(pg, { selected: 17 + 17 });
    eq(await pg.innerText("#d2-values-sel"), `${await VT("draw2.values.selection", { formula: "C10H16N4O3", atoms: 17 })} ${await sentence("240.1222", "240.2630", "[M+H]+ 241.1295; [M-H]- 239.1150")}`);
    await shot(pg, "values-selection");
    await pg.keyboard.press("Escape"); await want(pg, { selected: 0 });
    await until(pg, "document.querySelector('#d2-values-sel').textContent === ''");
    // what the engine cannot read shows its words, never the key: a metal ion, an explicit hydrogen atom, a structure of 201 atoms
    for (const [smiles, key] of [["CC(=O)[O-].[Na+]", "error.grafo.element"], ["[2H]C([2H])([2H])O", "error.grafo.element"], ["C".repeat(201), "error.grafo.tooBig"]]) {
      await tool(pg, "clear"); await want(pg, { atoms: 0 });
      await addSmiles(pg, smiles); await until(pg, "document.querySelectorAll('#d2-values li').length > 0");
      const rows = await valueRows(pg), text = await VT(key, {});
      assert(text !== key && !text.startsWith("error."), "the catalog has a text for " + key);
      assert(rows.some(r => r.includes(text)) && rows.every(r => !r.includes("error.")), `${smiles.slice(0, 20)}: the panel says it in words: ${JSON.stringify(rows)}`);
    }
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await addSmiles(pg, "Cn1cnc2c1c(=O)n(C)c(=O)n2C.CCO"); await want(pg, { atoms: 17 });
    // the document is untouched by all of it, and the same numbers come from the command line door (replay_glue, the example of the parity)
    const doc = await pg.evaluate("window.MZDRAW.save('mzdraw')");
    const v = JSON.parse(await pg.evaluate(d => window.MZDRAW.replay_glue(JSON.stringify({ import: d, values: true })), doc));
    eq(v.structures.map(s => s.mass), ["194.0804", "46.0419"]);
  });

  await step("calculated values under each structure: the style panel chooses what is drawn and the adducts by keyboard; the page SVG equals the replay of its log through the glue door", async () => {
    await tool(pg, "clear"); await want(pg, { atoms: 0 });
    await addSmiles(pg, "CCO.CC(=O)O"); await want(pg, { atoms: 7 });
    const plain = await pg.evaluate("window.MZDRAW.save('svg')");
    if (!(await pg.evaluate("document.querySelector('#d2-style-more').open"))) await pg.click("#d2-style-more summary");
    const SEL = '[id="d2-style-display.values"]';
    eq(await pg.locator(`${SEL} option`).evaluateAll(o => o.map(x => x.value)), ["off", "formula", "mass", "mz"]);
    eq(await pg.inputValue(SEL), "off");
    // by keyboard: the select reached with the focus, a letter picks "Formula and mass"
    await pg.focus(SEL); await pg.keyboard.press("ArrowDown"); await want(pg, { atoms: 7 });
    eq(await pg.inputValue(SEL), "formula");
    assert((await pg.evaluate("window.MZDRAW.save('svg')")).includes(">C2H6O</text>"), "the formula is drawn under the structure");
    await pg.selectOption(SEL, "mass");
    const page = await pg.evaluate("window.MZDRAW.save('svg')");
    assert(page.includes(">C2H6O  46.0419</text>") && page.includes(">C2H4O2  60.0211</text>"), "the mass is drawn under each structure");
    // the page equals the replay of its log through the glue door (the command line twin, same engine and same bytes)
    eq(await pg.evaluate("window.MZDRAW.replay_glue(JSON.stringify({ log: JSON.parse(window.MZDRAW.save('log')), set: ['display.values=mass'], out: 'svg' }))"), page);
    // the display list the canvas paints has the same text
    assert(await pg.evaluate("window.MZDRAW.scene() && window.MZDRAW.strings().includes('C2H6O  46.0419')"), "the canvas paints it");
    await shot(pg, "values-under-structures");
    // the adducts: a checkbox each, the module holds the list; the m/z mode draws one line per adduct
    await pg.selectOption(SEL, "mz");
    const boxes = await pg.locator("#d2-style-adducts input").evaluateAll(b => b.map(x => [x.value, x.checked]));
    eq(boxes.filter(b => b[1]).map(b => b[0]), ["[M+H]+", "[M-H]-"]);
    await pg.focus('#d2-style-adducts input[value="[M+Na]+"]'); await pg.keyboard.press(" ");
    await until(pg, "JSON.parse(window.MZDRAW.state()).values.adducts.includes('[M+Na]+')");
    eq(await pg.evaluate("JSON.parse(window.MZDRAW.state()).values.adducts"), ["[M+H]+", "[M+Na]+", "[M-H]-"]);          // the order of the schema
    const mz = await pg.evaluate("window.MZDRAW.save('svg')");
    assert(mz.includes(">[M+H]+ 47.0491</text>") && mz.includes(">[M+Na]+ 69.0311</text>") && mz.includes(">[M-H]- 45.0346</text>"), "a line per adduct: " + mz.slice(-600));
    eq(await pg.evaluate("window.MZDRAW.replay_glue(JSON.stringify({ log: JSON.parse(window.MZDRAW.save('log')), set: ['display.values=mz', 'display.adducts=[M+H]+,[M+Na]+,[M-H]-'], out: 'svg' }))"), mz);
    await pg.selectOption(SEL, "mass");
    // the settings file keeps the words, and Rust gives the page back what it saved
    const file = await pg.evaluate("window.MZDRAW.style()");
    assert(file.includes('"display.values":"mass"') && file.includes('"display.adducts":"[M+H]+,[M+Na]+,[M-H]-"'), "kept in the settings file");
    // off draws nothing
    await pg.selectOption(SEL, "off");
    eq(await pg.evaluate("window.MZDRAW.save('svg')"), plain);
    eq(await pg.evaluate("JSON.parse(window.MZDRAW.save('mzdraw')).atoms.length"), 7);       // a style is no edit
  });


  await step("a phone (412x839, finger): the page, the menu a finger opens and the list of a tool group are cut to the height in view (dvh), and stand inside it", async () => {
    const t = await context(browser, { viewport: { width: 412, height: 839 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    const { pg, cx, cy } = t;
    try {
      const cdp = await t.ctx.newCDPSession(pg);
      const touch = (type, points) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: points.map(([id, x, y]) => ({ id, x, y })) });
      assert(await pg.evaluate("CSS.supports('height', '100dvh')"), "this browser knows dvh");
      // what the stylesheet says the height of a rule is (the last declaration wins): the height in view, not the largest the page can have
      const said = (sel, prop) => pg.evaluate(([sel, prop]) => {
        let v = "";
        const walk = rules => { for (const r of rules) { if (r.cssRules && !r.selectorText) walk(r.cssRules); else if (r.selectorText === sel && r.style[prop]) v = r.style[prop]; } };
        for (const sheet of document.styleSheets) walk(sheet.cssRules);
        return v;
      }, [sel, prop]);
      eq(await said("#d2-stage", "height"), "100dvh");
      for (const sel of [".ctx", "#d2-flys .fly", ".pal.side"]) { const v = await said(sel, "maxHeight"); assert(/\ddvh/.test(v) && !/\dvh/.test(v), `${sel} is cut to the height in view: ${v}`); }
      // the stage (the module's layout places it between the palettes) ends inside the window in view
      eq(await pg.evaluate("(r => r.top >= 0 && r.bottom <= innerHeight)(document.getElementById('d2-stage').getBoundingClientRect())"), true);
      // the menu a finger opens on an atom, with its longest group unfolded, ends inside the window
      await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
      await touch("touchStart", [[1, cx, cy]]); await hold(pg, 700); await touch("touchEnd", []);
      await until(pg, "!document.getElementById('d2-menu').hidden");
      await pg.locator('[data-testid="d2-ctx-hot.add"]').scrollIntoViewIfNeeded(); await pg.tap('[data-testid="d2-ctx-hot.add"]');
      await until(pg, "document.querySelector('[data-testid=\"d2-ctx-hot.add\"]').getAttribute('aria-expanded') === 'true'");
      eq(await pg.evaluate("(r => r.top >= 0 && r.bottom <= innerHeight)(document.querySelector('#d2-menu .ctx').getBoundingClientRect())"), true);
      await pg.keyboard.press("Escape"); await until(pg, "document.getElementById('d2-menu').hidden");
    } finally { await t.ctx.close(); }
  });
  await step("calculated values by touch and by pen: on a tablet a tap on an atom with the select tool gives the values of the selection, a pen press on a style checkbox changes the adducts, and the panel follows", async () => {
    const t = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true });
    try {
      const p = t.pg, cdp = await t.ctx.newCDPSession(p);
      await addSmiles(p, "CCO"); await want(p, { atoms: 3 });
      await tool(p, "fit"); await tool(p, "select");
      // a tap on the first atom of the ethanol: the selection is the methyl with its bond closed with hydrogen
      // the atom is found from the display list: the first text or line end nearest the document point of the atom
      const at = await p.evaluate(() => { const c = document.querySelector("#d2-canvas").getBoundingClientRect(), s = window.MZDRAW.scene(); const pts = []; for (let i = 0; i < s.length;) { const k = s[i]; if (k === 1) { pts.push([s[i + 1], s[i + 2]], [s[i + 3], s[i + 4]]); i += 7; } else if (k === 2) i += 7; else if (k === 3) i += 6; else if (k === 6) i += 8; else i += 5; } pts.sort((u, v) => u[0] - v[0]); return [c.x + pts[0][0], c.y + pts[0][1]]; });
      await p.touchscreen.tap(at[0], at[1]); await want(p, { selected: 1 });
      await until(p, "document.querySelector('#d2-values-sel').textContent !== ''");
      eq(await p.innerText("#d2-values-sel"), `${await p.evaluate(() => I18N.t("draw2.values.selection", { formula: "CH4", atoms: 1 }))} ${await p.evaluate(() => `${I18N.t("draw2.values.mono", { mass: "16.0313" })}; ${I18N.t("draw2.values.average", { mass: "16.0430" })}; [M+H]+ 17.0386; [M-H]- 15.0240.`)}`);
      await shot(p, "values-tablet");
      // a pen press on a checkbox of the style panel adds the adduct to the list
      await tapPalette(p, "style", true);
      if (!(await p.evaluate("document.querySelector('#d2-style-more').open"))) await p.locator("#d2-style-more summary").tap();
      const cb = '#d2-style-adducts input[value="[M+K]+"]';
      await p.locator(cb).scrollIntoViewIfNeeded();
      const b = await p.locator(cb).boundingBox(), x = b.x + b.width / 2, y = b.y + b.height / 2;
      const pen = (type) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
      await pen("mouseMoved"); await pen("mousePressed"); await pen("mouseReleased");
      await until(p, "JSON.parse(window.MZDRAW.state()).values.adducts.includes('[M+K]+')");
      assert((await p.innerText("#d2-values-sel")).includes("[M+K]+ 54.9945"), "the selection has the new adduct: " + await p.innerText("#d2-values-sel"));
      // a tap on a checkbox takes it away again
      await p.locator(cb).scrollIntoViewIfNeeded();
      const b2 = await p.locator(cb).boundingBox(); await p.touchscreen.tap(b2.x + b2.width / 2, b2.y + b2.height / 2);
      await until(p, "!JSON.parse(window.MZDRAW.state()).values.adducts.includes('[M+K]+')");
      // the select that chooses what is drawn is reached by a tap too
      assert(await p.locator('[id="d2-style-display.values"]').evaluate(el => el.getBoundingClientRect().height >= 24), "a finger can hit the select");
    } finally { await t.ctx.close(); }
  });

  // feedback-about: the About box and the report box. The report is a prefilled new issue of the repository opened in a NEW TAB by a link; the URL is
  // made in Rust (`feedback`), nothing is sent by the page itself, and the command log is off unless the box is ticked. Keyboard, touch and pen.
  {
    const { ctx: fb, pg: fp } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true });
    await fb.grantPermissions(["clipboard-read", "clipboard-write"], { origin: new URL(base).origin });
    // the new tab is intercepted: nothing reaches GitHub, and the page itself must never ask for it
    await fb.route(/^https:\/\/github\.com\//, r => r.fulfill({ status: 200, contentType: "text/html", body: "<title>issue</title>" }));
    const ghReq = [];
    fp.on("request", r => { if (/github\.com/.test(r.url())) ghReq.push(r.url()); });
    const opened = async act => { const [pop] = await Promise.all([fb.waitForEvent("page"), act()]); await pop.waitForURL(/github\.com/); const u = new URL(pop.url()); await pop.close(); return u; };
    const shown = (id, on = true) => until(fp, `document.getElementById("${id}").hidden === ${!on}`);
    const about = async () => JSON.parse(await fp.evaluate("window.MZDRAW.about()"));
    const log = () => fp.evaluate("window.MZDRAW.save('log')");
    const UA = await fp.evaluate("navigator.userAgent");
    /** what an opened issue must say: the repository, the form, the title, the page version, the user agent and the language */
    const readIssue = async (u, template, hasLog) => {
      eq(u.origin + u.pathname, (await about()).repository + "/issues/new");
      eq(u.searchParams.get("template"), template);
      eq(u.searchParams.get("title"), template === "bug.yml" ? "Bug:" : "Improvement:");
      const page = u.searchParams.get("page");
      assert(page.includes("Version: " + (await about()).version) && page.includes("Browser: " + UA.slice(0, 300)) && /Language: \S+/.test(page), page);
      eq(u.searchParams.has("log"), hasLog);
      if (hasLog) eq(u.searchParams.get("log"), await log());
      assert(u.href.length <= 6000, "the URL stays under the limit");
    };
    await step("feedback by keyboard: the report button opens a popover (no modal), Bug / Improvement by the arrows, the log box is off by default; Enter opens the prefilled issue of the right form in a new tab; Escape closes and gives the focus back", async () => {
      await tool(fp, "clear"); await want(fp, { atoms: 0 });
      await fp.focus("#d2-canvas"); await fp.keyboard.press("Enter"); await want(fp, { atoms: 1 });           // one operation in the log
      assert((await log()).length > 4, "the log has an operation");
      await reveal(fp, "#d2-report-open"); await fp.focus("#d2-report-open"); await fp.keyboard.press("Enter"); await shown("d2-report");
      eq(await fp.getAttribute("#d2-report-open", "aria-expanded"), "true");
      eq(await fp.evaluate("document.querySelector('dialog[open]') === null && document.getElementById('d2-report').getAttribute('role')"), "group");
      eq(await fp.evaluate("document.activeElement.value"), "bug");
      eq(await fp.isChecked("#d2-report-log"), false, "the log is off by default");
      assert((await fp.innerText("#d2-report")).includes("visible publicly on GitHub"), "the box says the log is public");
      await shot(fp, "feedback-report");
      await fp.keyboard.press("ArrowRight"); eq(await fp.evaluate("document.activeElement.value"), "improvement");
      await fp.keyboard.press("Tab"); await fp.keyboard.press("Tab");                                         // the log box, then the button
      eq(await fp.evaluate("document.activeElement.id"), "d2-report-go");
      await readIssue(await opened(() => fp.keyboard.press("Enter")), "improvement.yml", false);
      // ticked: the log of the drawing is in the link, as the module wrote it
      await fp.keyboard.press("Shift+Tab"); eq(await fp.evaluate("document.activeElement.id"), "d2-report-log"); await fp.keyboard.press("Space");
      eq(await fp.isChecked("#d2-report-log"), true);
      await fp.keyboard.press("Tab");
      await readIssue(await opened(() => fp.keyboard.press("Enter")), "improvement.yml", true);
      eq(await fp.innerText("#d2-report-note"), "");
      await fp.keyboard.press("Escape"); await shown("d2-report", false);
      eq(await fp.evaluate("document.activeElement.id"), "d2-report-open");
      eq(ghReq, [], "the page asked nothing of GitHub");
    });
    await step("feedback: a log too long for the link is left out with a keyed note and Copy the log; no operation gives the other note; the copied text is the log", async () => {
      await tool(fp, "clear"); await want(fp, { atoms: 0 }); await fillIn(fp, "#d2-text", "C".repeat(90)); await saveAs(fp, "#d2-add"); await want(fp, { atoms: 90 });
      await reveal(fp, "#d2-report-open"); await fp.click("#d2-report-open"); await shown("d2-report");
      await fp.check("input[value=bug]"); await fp.check("#d2-report-log");
      const u = await opened(() => fp.click("#d2-report-go"));
      await readIssue(u, "bug.yml", false);
      eq(await fp.innerText("#d2-report-note"), await fp.evaluate("I18N.t('feedback.logTooLong')"));
      eq(await fp.isVisible("#d2-report-copy"), true);
      await shot(fp, "feedback-report-long");
      await fp.click("#d2-report-copy");
      await until(fp, `document.getElementById("d2-report-note").textContent === I18N.t("draw2.report.copied")`);
      eq(await fp.evaluate("navigator.clipboard.readText()"), await log());
      await fp.click("#d2-report-close"); await shown("d2-report", false);
      await fp.evaluate("window.MZDRAW.open(window.MZDRAW.save('mzdraw'))");                                  // the drawing stays, its history is empty: no operation to log
      await reveal(fp, "#d2-report-open"); await fp.click("#d2-report-open"); await shown("d2-report"); await fp.check("#d2-report-log");
      await readIssue(await opened(() => fp.click("#d2-report-go")), "bug.yml", false);
      eq(await fp.innerText("#d2-report-note"), await fp.evaluate("I18N.t('feedback.noLog')"));
      eq(ghReq, [], "the page asked nothing of GitHub");
      await fp.click("#d2-report-close");
    });
    await step("About by keyboard: the name from the catalog, one line of what it is, the version, the links to the repository and the licence, the privacy sentence and the report button; Escape closes", async () => {
      await reveal(fp, "#d2-about-open"); await fp.focus("#d2-about-open"); await fp.keyboard.press("Enter"); await shown("d2-about");
      const a = await about();
      eq(await fp.innerText("#d2-about-name"), await fp.evaluate("I18N.t('draw2.name')"));
      eq(await fp.innerText("#d2-about-name"), a.name);
      assert((await fp.innerText("#d2-about-version")).includes(a.version), "the version");
      eq(await fp.getAttribute("#d2-about-repo", "href"), a.repository);
      eq(await fp.getAttribute("#d2-about-licence", "href"), a.licence);
      eq(await fp.getAttribute("#d2-about-repo", "rel"), "noopener noreferrer");
      const text = await fp.innerText("#d2-about");
      assert(text.includes("Once the page is loaded it works offline and sends nothing") && text.includes("Report a bug / suggest an improvement"), text);
      await shot(fp, "feedback-about");
      await fp.keyboard.press("Tab"); await fp.keyboard.press("Tab");
      // the report button of the box opens the report box in its place
      await fp.focus("#d2-about-report"); await fp.keyboard.press("Enter"); await shown("d2-report"); await shown("d2-about", false);
      await fp.keyboard.press("Escape"); await shown("d2-report", false);
      await fp.focus("#d2-about-open"); await fp.keyboard.press("Enter"); await shown("d2-about");
      await fp.keyboard.press("Escape"); await shown("d2-about", false);
      eq(await fp.evaluate("document.activeElement.id"), "d2-about-open");
      // Escape closes an open box also when the focus is elsewhere (on the canvas); the focus stays there
      await fp.keyboard.press("Enter"); await shown("d2-about"); await fp.focus("#d2-canvas"); await fp.keyboard.press("Escape"); await shown("d2-about", false);
      eq(await fp.evaluate("document.activeElement.id"), "d2-canvas");
      eq(ghReq, [], "the page asked nothing of GitHub");
    });
    await step("feedback by touch: tap About, tap its report button, tap Improvement, tap Open on GitHub; the targets are 44 px; the issue is the improvement form", async () => {
      const tap = async sel => { const [x, y] = await center(fp, sel); await fp.touchscreen.tap(x, y); };
      await reveal(fp, "#d2-about-open");
      for (const sel of ["#d2-about-open", "#d2-report-open"]) assert((await fp.locator(sel).boundingBox()).height >= 43, sel + " is a target for a finger, in the Preferences");
      await tap("#d2-about-open"); await shown("d2-about");
      await tap("#d2-about-report"); await shown("d2-report"); await shown("d2-about", false);
      for (const sel of ["#d2-report-go", "#d2-report-close"]) assert((await fp.locator(sel).boundingBox()).height >= 43, sel + " is a target for a finger");
      await tap("input[value=improvement]");
      await readIssue(await opened(() => tap("#d2-report-go")), "improvement.yml", false);
      await tap("#d2-report-close"); await shown("d2-report", false);
      eq(ghReq, [], "the page asked nothing of GitHub");
    });
    await step("feedback by pen: a pen tap on the report button, on Bug, on the log box and on Open on GitHub; the issue is the bug form with the log", async () => {
      await tool(fp, "clear"); await fp.focus("#d2-canvas"); await fp.keyboard.press("Enter"); await want(fp, { atoms: 1 });
      const cdp = await fb.newCDPSession(fp);
      const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
      const tap = async sel => { const [x, y] = await center(fp, sel); await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
      await reveal(fp, "#d2-report-open"); await tap("#d2-report-open"); await shown("d2-report");
      await fp.setChecked("#d2-report-log", false);
      await tap("input[value=bug]"); await tap("#d2-report-log"); assert(await fp.isChecked("#d2-report-log"), "a pen tap ticks the log box");
      assert((await log()).length > 4, "pen step: the log has an operation " + await log());
      await readIssue(await opened(() => tap("#d2-report-go")), "bug.yml", true);
      await tap("#d2-report-close"); await shown("d2-report", false);
      eq(ghReq, [], "the page asked nothing of GitHub");
    });
    await fb.close();
  }

  // arch-cd-26: the history panel lists every step newest first with the words of the live line; a click, Enter, a tap or a pen tap on a row
  // leaves the drawing as it was at that step (`jump:<index>` of the module); a new step forgets the steps above
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  {
    const hist = () => pg.evaluate("JSON.parse(window.MZDRAW.history())");
    const row = n => `#d2-history-list li[data-index="${n}"]`;
    const current = () => pg.evaluate("document.querySelector('#d2-history-list li[data-state=current]')?.dataset.index ?? 'none'");
    const five = async (pg, at) => {                                                  // five atoms, one step each, with the tool buttons
      await tool(pg, "clear"); await want(pg, { atoms: 0 });
      for (const [i, el] of ["C", "N", "O", "S", "P"].entries()) { await tool(pg, "atom:" + el); await at(cx - 200 + 90 * i, cy - 100 + 40 * i); await want(pg, { atoms: i + 1 }); }
    };
    await step("history panel by mouse and keyboard: five steps listed newest first with their words, click the second step (two atoms), click the newest (five); arrows and Enter jump; a new step drops the steps above", async () => {
      await five(pg, async (x, y) => { await pg.mouse.click(x, y); });
      await setOpen(pg, "#d2-history", true);
      await until(pg, "document.querySelectorAll('#d2-history-list li').length === 6");   // five steps and the start
      const h = await hist();
      eq(h.steps.map(s => s.index), [5, 4, 3, 2, 1]); eq(h.at, 5);
      eq(h.steps.map(s => [s.say, s.what]), ["P", "S", "O", "N", "C"].map(e => ["draw2.say.atom", e]));
      const texts = await pg.evaluate("[...document.querySelectorAll('#d2-history-list li')].map(l => l.textContent)");
      eq(texts, await pg.evaluate("['P','S','O','N','C'].map(e => I18N.t('draw2.say.atom', { what: e })).concat([I18N.t('draw2.history.start')])"));
      eq(await current(), "5"); eq(await pg.getAttribute(row(5), "aria-selected"), "true");
      await shot(pg, "history-panel");
      await pg.click(row(2)); await want(pg, { atoms: 2 }); eq(await current(), "2");
      eq((await hist()).steps.length, 5, "the steps above stay listed");
      eq(await pg.getAttribute(row(4), "data-state"), "undone");
      await pg.click(row(5)); await want(pg, { atoms: 5 }); eq(await current(), "5");
      // by keyboard: the focus is on the current row; ArrowDown twice walks to step 3 and Enter jumps there; Home goes to the newest, End to the start
      await pg.focus(row(5)); await pg.keyboard.press("ArrowDown"); await pg.keyboard.press("ArrowDown");
      eq(await pg.evaluate("document.activeElement.dataset.index"), "3");
      await pg.keyboard.press("Enter"); await want(pg, { atoms: 3 }); eq(await current(), "3");
      eq(await pg.evaluate("document.activeElement.dataset.index"), "3", "the focus stays on the row");
      await pg.keyboard.press("End"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 0 }); eq(await current(), "0");
      await pg.keyboard.press("Home"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 5 });
      // two steps back and one new step: the steps above are gone
      await pg.click(row(3)); await want(pg, { atoms: 3 });
      await tool(pg, "atom:F"); await pg.mouse.click(cx + 250, cy + 150); await want(pg, { atoms: 4 });
      const h2 = await hist();
      eq(h2.steps.map(s => s.index), [4, 3, 2, 1]); eq(h2.steps[0].what, "F"); assert(h2.steps.every(s => s.state !== "undone"), "no step waits for a redo");
      await until(pg, "document.querySelectorAll('#d2-history-list li').length === 5");
    });
    await step("history panel: a refresh between the press and the release of a click does not lose it (the rows are kept while the history is the same)", async () => {
      await pg.click(row(4)); await want(pg, { atoms: 4 });
      await pg.locator(row(2)).scrollIntoViewIfNeeded(); const [x, y] = await center(pg, row(2));
      await pg.mouse.move(x, y); await pg.mouse.down();
      await pg.evaluate("document.getElementById('d2-history').dispatchEvent(new Event('toggle'))");   // the list is asked to refresh in between
      await frames(pg);
      await pg.mouse.up(); await want(pg, { atoms: 2 }); eq(await current(), "2");
      await pg.click(row(4)); await want(pg, { atoms: 4 });
    });
    await step("history panel: the twin command jump:<n> gives the same document as the click, and a number past the newest step changes nothing", async () => {
      const doc = () => pg.evaluate("window.MZDRAW.save('mzdraw')");
      await pg.click(row(2)); const byClick = await doc(); await pg.click(row(4));
      await pg.evaluate("window.MZDRAW.command('jump:2')"); eq(await doc(), byClick);
      await pg.evaluate("window.MZDRAW.command('jump:9')"); eq(await doc(), byClick); eq(await pg.evaluate("JSON.parse(window.MZDRAW.state()).error"), "error.draw2.request");
      const atoms = () => pg.evaluate("JSON.parse(window.MZDRAW.state()).atoms");
      await pg.evaluate("window.MZDRAW.command('undo:1')"); eq(await atoms(), 1);
      await pg.evaluate("window.MZDRAW.command('redo:3')"); eq(await atoms(), 4);
      await setOpen(pg, "#d2-history", false);
    });
    await ctx.close(); ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 768, height: 1024 }, deviceScaleFactor: 2, hasTouch: true, isMobile: true }));
    await step("history panel by touch: tap the summary, tap the second step, tap the newest; the rows are targets for a finger", async () => {
      await five(pg, async (x, y) => { await pg.touchscreen.tap(x, y); });
      await tapPalette(pg, "check", true);
      const tap = async sel => { await pg.locator(sel).scrollIntoViewIfNeeded(); const [x, y] = await center(pg, sel); await pg.touchscreen.tap(x, y); };
      await tap("#d2-history summary"); await until(pg, "document.querySelector('#d2-history').open === true");
      await until(pg, "document.querySelectorAll('#d2-history-list li').length === 6");
      assert((await pg.locator(row(2)).boundingBox()).height >= 43, "a row is a target for a finger");
      await tap(row(2)); await want(pg, { atoms: 2 }); eq(await current(), "2");
      await shot(pg, "history-panel-touch");
      await tap(row(5)); await want(pg, { atoms: 5 }); eq(await current(), "5");
      await tapPalette(pg, "check", false);
    });
    await step("history panel by pen: a pen tap on a row jumps to that step, another on the newest step comes back", async () => {
      await tapPalette(pg, "check", true);
      const cdp = await ctx.newCDPSession(pg);
      const pen = (type, x, y) => cdp.send("Input.dispatchMouseEvent", { type, x, y, pointerType: "pen", button: type === "mouseMoved" ? "none" : "left", buttons: type === "mousePressed" ? 1 : 0, clickCount: 1 });
      const tap = async sel => { await pg.locator(sel).scrollIntoViewIfNeeded(); const [x, y] = await center(pg, sel); await pen("mouseMoved", x, y); await pen("mousePressed", x, y); await pen("mouseReleased", x, y); };
      await until(pg, "document.querySelector('#d2-history').open === true");        // left open by the touch step
      await tap(row(3)); await want(pg, { atoms: 3 }); eq(await current(), "3");
      await tap(row(5)); await want(pg, { atoms: 5 }); eq(await current(), "5");
      await tapPalette(pg, "check", false);
    });
  }

  // arch-cd-03: hover keys: a key acts on the atom or bond under the pointer (or in keyboard focus) without selecting it first, one undo step each
  ({ ctx, pg, cx, cy } = await context(browser, { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2, hasTouch: true }));
  {
    const doc = async () => JSON.parse(await pg.evaluate("window.MZDRAW.save('mzdraw')"));
    const atomPx = async id => { const d = await doc(), A = d.atoms[0], P = d.atoms.find(x => x.id === id); return [cx + 40 * (P.x - A.x), cy - 40 * (P.y - A.y)]; };   // 40 px to the bond length, y up
    const bondPx = async () => { const d = await doc(), [a, b] = [await atomPx(d.bonds[0].a), await atomPx(d.bonds[0].b)]; return [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]; };
    const draw = async () => { await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "bond:1"); await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1 }); await tool(pg, "select"); };
    await step("hover keys by mouse: over a bond 2, W, W, Shift+W set the order, the wedge, turn it and make it hashed; over an atom M, Alt+3 and Shift+6; one undo step each; the help lists the keys", async () => {
      await draw();
      const first = await doc();
      await pg.mouse.move(...await bondPx(), { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("2"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].o === 2");
      await pg.keyboard.press("w"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].s === 1");
      eq([(await doc()).bonds[0].a, (await doc()).bonds[0].b], [first.bonds[0].a, first.bonds[0].b].map(Number));
      await pg.keyboard.press("w"); await until(pg, `JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].a === ${first.bonds[0].b}`);          // the same key again: turned around
      await pg.keyboard.press("Shift+W"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].s === 2");
      eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.wedge')"));
      await shot(pg, "hover-keys-bond");
      await pg.keyboard.press("Control+z"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].s === 1");                 // one undo step per key
      // over an atom: the pointer is on the end atom of the bond; Shift+6 fuses a ring of six on it, Alt+3 sprouts a chain
      const [x, y] = await atomPx(first.bonds[0].b); await pg.mouse.move(x, y, { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Shift+6"); await want(pg, { atoms: 7, bonds: 7 });
      eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.ring', { what: '6' })"));
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1 });
      await pg.keyboard.press("Alt+3"); await want(pg, { atoms: 5, bonds: 4 });
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1 });
      const [x0, y0] = await atomPx(first.bonds[0].a); await pg.mouse.move(x0, y0, { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("m"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[0].lab === 'Me'");
      await shot(pg, "hover-keys-atom");
      await pg.keyboard.press("Control+z"); await until(pg, "!JSON.parse(window.MZDRAW.save('mzdraw')).atoms[0].lab");
      // over nothing the same keys pick their tools
      await pg.mouse.move(cx + 300, cy + 200, { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("2"); await want(pg, { tool: "bond:2" });
      await pg.keyboard.press("e"); await want(pg, { tool: "erase" });
      eq((await doc()).atoms.length, 2);
      // the help is generated from the table of the module
      const table = JSON.parse(await pg.evaluate("window.MZDRAW.hotkeys()"));
      eq(await pg.locator("#d2-hotkeys tr").count(), table.length);
      assert((await pg.locator("#d2-hotkeys tr").evaluateAll(r => r.map(x => x.textContent))).some(t => t.startsWith("Shift+W")), "Shift+W is in the help");
    });
    await step("the quick find keys of Firefox (' and /) are kept from the browser on the drawing: the module says so and the page cancels them, the drawing does not change; typed in a field they are still text", async () => {
      await draw();
      const before = await doc();
      await pg.evaluate(() => { const w = /** @type {any} */ (window); w.__qf = []; w.__qfOn = e => w.__qf.push([e.key, e.defaultPrevented]); document.addEventListener("keydown", w.__qfOn); });
      await pg.focus("#d2-canvas");
      await pg.keyboard.press("'"); await pg.keyboard.press("/"); await pg.keyboard.press("?");
      eq(await pg.evaluate("window.__qf"), [["'", true], ["/", true], ["?", false]]);       // (? is no find key: the browser keeps it)
      eq(await doc(), before); eq(await pg.evaluate("document.activeElement.id"), "d2-canvas");
      // a field keeps the two characters: they are typed
      await reveal(pg, "#d2-text-tool"); await pg.focus("#d2-text-tool"); await pg.evaluate("window.__qf.length = 0");
      await pg.keyboard.type("a'/");
      eq(await pg.evaluate("window.__qf"), [["a", false], ["'", false], ["/", false]]);
      eq(await pg.inputValue("#d2-text-tool"), "a'/");
      await pg.fill("#d2-text-tool", ""); await pg.keyboard.press("Escape");
      await pg.evaluate(() => { const w = /** @type {any} */ (window); document.removeEventListener("keydown", w.__qfOn); delete w.__qf; delete w.__qfOn; });
      eq(await doc(), before);
    });
    await step("hover keys on other layouts: the page sends the typed key and the physical key, Rust decides; over a bond the AZERTY digit row (& é \") gives 1 2 3, the digit typed with Shift too; over an atom Shift+6 typed ^, Shift+0 typed = (Italian) and Alt+3 typed with a symbol work; the US keys keep working", async () => {
      await draw();
      const first = await doc();
      // a key as a layout types it: the typed key, the physical code and the modifiers, on the canvas
      const press = (key, code, mods = {}) => pg.evaluate(([key, code, mods]) => document.getElementById("d2-canvas").dispatchEvent(new KeyboardEvent("keydown", { key, code, bubbles: true, cancelable: true, ...mods })), [key, code, mods]);
      const bond = () => pg.evaluate("JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].o");
      await pg.mouse.move(...await bondPx(), { steps: 3 }); await pg.focus("#d2-canvas");
      await press("\"", "Digit3"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].o === 3");        // AZERTY: the key of 3 types "
      await press("é", "Digit2"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].o === 2");
      await press("1", "Digit1", { shiftKey: true }); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].o === 1");   // AZERTY: Shift+& types 1
      await press("2", "Digit2"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].o === 2");              // US: unchanged
      eq(await bond(), 2);
      await press("1", "Digit1"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].o === 1");
      const [x, y] = await atomPx(first.bonds[0].b); await pg.mouse.move(x, y, { steps: 3 }); await pg.focus("#d2-canvas");
      await press("^", "Digit6", { shiftKey: true }); await want(pg, { atoms: 7, bonds: 7 });                               // US: Shift+6 types ^
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1 });
      await press("\u00a3", "Digit3", { altKey: true }); await want(pg, { atoms: 5, bonds: 4 });                           // Mac: Alt+3 types a symbol
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1 });
      await press("=", "Digit0", { shiftKey: true }); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms.length === 3");   // Italian: Shift+0 types =
      eq(await pg.evaluate("JSON.parse(window.MZDRAW.save('mzdraw')).atoms.some(a => a.el === 'O')"), true);
    });
    await step("a character typed with AltGr on a digit key is the character, not the digit key: the page sends the AltGr state, Rust decides; over a bond, superscript two on the key of 2 and [ on the key of 8 (German) set no order, with AltGr alone (Firefox, Linux) or with Ctrl and Alt too; the plain 2 still does", async () => {
      await draw();
      const press = (key, code, mods = {}) => pg.evaluate(([key, code, mods]) => document.getElementById("d2-canvas").dispatchEvent(new KeyboardEvent("keydown", { key, code, bubbles: true, cancelable: true, ...mods })), [key, code, mods]);
      const log = () => pg.evaluate("window.MZDRAW.save('log')");
      await pg.mouse.move(...await bondPx(), { steps: 3 }); await pg.focus("#d2-canvas");
      const before = await log();
      await press("\u00b2", "Digit2", { modifierAltGraph: true }); eq(await log(), before);                                  // German: AltGr+2, as Firefox and Linux say it
      await press("[", "Digit8", { modifierAltGraph: true }); eq(await log(), before);
      await press("\u00b3", "Digit3", { modifierAltGraph: true, ctrlKey: true, altKey: true }); eq(await log(), before);     // with the Ctrl and Alt another browser adds
      await press("2", "Digit2"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].o === 2");
    });
    await step("hover keys by keyboard focus: the walked bond takes 2 and W, the focused atom takes Shift+6, Alt+M, Alt+Shift+F; a key that changes nothing or loses something says so; E still picks the erase tool", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "select");
      await pg.mouse.move(5, 5); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Enter"); await pg.keyboard.press("Enter"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 3, bonds: 2, focus: 3 });
      await pg.keyboard.press("w"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[1].s === 1");            // the walked bond, not a tool
      await pg.keyboard.press("Shift+6"); await want(pg, { atoms: 8, bonds: 8 });                                              // a ring sharing the focused atom
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 3, bonds: 2 });
      await pg.keyboard.press("Alt+m"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[2].lab === 'Me'");
      await pg.keyboard.press("Alt+m"); await until(pg, "document.querySelector('#d2-live').textContent === I18N.t('draw2.say.hotNoChange')");   // nothing to change: no step
      await pg.keyboard.press("Alt+Shift+F"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[2].lab === 'CF3'");
      await pg.keyboard.press("Shift+6"); await until(pg, "JSON.parse(window.MZDRAW.state()).error === 'error.draw2.hotValence'"); await want(pg, { atoms: 3 });   // a group takes no ring
      await pg.keyboard.press("e"); await want(pg, { tool: "erase" });
      eq((await doc()).atoms[2].lab, "CF3");
    });
    await step("hover keys by touch: a tap is no hover, so a key does not act on the tapped atom (Rust decides); the focus route and the help are what a keyboard on a tablet has", async () => {
      await draw();
      const [x, y] = await atomPx((await doc()).bonds[0].b);
      await pg.touchscreen.tap(x, y); await pg.focus("#d2-canvas");
      await pg.keyboard.press("m");
      eq((await doc()).atoms.map(a => a.lab || ""), ["", ""]);
      await pg.keyboard.press("Shift+6"); eq((await doc()).atoms.length, 2);
    });
    await step("hover keys by pen: a pen that hovers over an atom is a pointer over it, so M labels it", async () => {
      await draw();
      const cdp = await ctx.newCDPSession(pg), [x, y] = await atomPx((await doc()).bonds[0].b);
      await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y, pointerType: "pen", button: "none", buttons: 0 });
      penAt = await pg.evaluate("performance.now()");      // the last pen event of this step: a finger within half a second of it is a palm
      await pg.focus("#d2-canvas");
      await pg.keyboard.press("m"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[1].lab === 'Me'");
    });
    // speed-01: sprout keys: Alt + an element letter sprouts that element from the atom under the pointer (or in focus), `=` a carbonyl oxygen
    const els = async () => (await doc()).atoms.map(a => a.el).join("");
    const bondOf = async (a, b) => (await doc()).bonds.find(x => (x.a === a && x.b === b) || (x.a === b && x.b === a));
    await step("sprout keys by mouse: what a click draws is under the pointer at once, Alt+O sprouts an oxygen from it; over the other atom = adds a carbonyl oxygen and Alt+O a hydroxyl; a key with no valence left is refused; one undo step each; the help lists the keys", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "bond:1");
      await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1 });
      const first = await doc();
      await pg.keyboard.press("Alt+o"); await want(pg, { atoms: 3, bonds: 2 });                    // no pointer move since the click
      eq(await els(), "CCO");
      assert(await bondOf(first.atoms[0].id, (await doc()).atoms[2].id), "the oxygen is on the atom under the pointer");
      eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.sprout', { what: 'O' })"));
      const [x, y] = await atomPx(first.atoms[1].id); await pg.mouse.move(x, y, { steps: 3 });
      await pg.keyboard.press("="); await want(pg, { atoms: 4, bonds: 3 });
      eq((await bondOf(first.atoms[1].id, (await doc()).atoms[3].id)).o, 2);
      eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.sproutDouble', { what: 'O' })"));
      await pg.keyboard.press("Alt+o"); await want(pg, { atoms: 5, bonds: 4 });
      eq(await els(), "CCOOO");
      await shot(pg, "sprout-keys");
      await pg.keyboard.press("="); await until(pg, "JSON.parse(window.MZDRAW.state()).error === 'error.draw2.hotValence'"); await want(pg, { atoms: 5 });
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 4, bonds: 3 });                 // one undo step per key
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 3, bonds: 2 });
      // with a ring tool active the keys still act (they pick no tool), and the tool stays
      await pg.keyboard.press("Alt+Shift+C"); await want(pg, { atoms: 4, bonds: 3 });
      eq(await els(), "CCOCl");
      await tool(pg, "ring:6"); await pg.mouse.move(x, y, { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Alt+n"); await want(pg, { atoms: 5, bonds: 4, tool: "ring:6" });
      const rows = await pg.locator("#d2-hotkeys tr").evaluateAll(r => r.map(x => x.textContent));
      assert(rows.some(t => t.startsWith("=")) && rows.some(t => t.startsWith("Alt+O")) && rows.some(t => t.startsWith("Alt+Shift+C")), "the sprout keys are in the help");
    });
    await step("sprout keys by keyboard alone: Enter twice draws a bond, Alt+O and = decorate the focused atom and the focus stays on it; ethanol in four keys, acetic acid in five", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "select");
      await pg.mouse.move(5, 5); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Enter"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 2, bonds: 1, focus: 2 });
      await pg.keyboard.press("Alt+o"); await want(pg, { atoms: 3, bonds: 2, focus: 2 });
      eq((await pg.evaluate("window.MZDRAW.save('smiles')")).trim(), "CCO");
      await pg.keyboard.press("="); await want(pg, { atoms: 4, bonds: 3, focus: 2 });
      eq((await pg.evaluate("window.MZDRAW.save('smiles')")).trim(), "CC(O)=O");
      await pg.keyboard.press("Alt+f"); await until(pg, "JSON.parse(window.MZDRAW.state()).error === 'error.draw2.hotValence'"); await want(pg, { atoms: 4 });
    });
    await step("sprout keys by touch and pen: a tap is no hover, so Alt+O after a tap adds nothing; a pen that hovers over an atom is a pointer over it, so = adds the carbonyl oxygen", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "bond:1");
      // the pen of "hover keys by pen" hovered two short steps ago (about half a second on a quick machine): a finger inside the palm
      // window of that pen event is ignored by the module, so the tap waits, on the page's clock, until the window is over
      await palmOver(pg, penAt);
      await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Alt+o"); await pg.keyboard.press("=");
      eq(await els(), "CC");
      const cdp = await ctx.newCDPSession(pg), [x, y] = await atomPx((await doc()).bonds[0].b);
      await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y, pointerType: "pen", button: "none", buttons: 0 });
      penAt = await pg.evaluate("performance.now()");      // for a step after this one that starts with a finger
      await pg.focus("#d2-canvas");
      await pg.keyboard.press("="); await want(pg, { atoms: 3, bonds: 2 });
      eq(await els(), "CCO");
    });
    await step("sprout on a substituted ring atom: three free angles are equally wide and the new atom goes outside the ring, by the key Alt+O over the atom with the mouse and with a pen, and by a tap of a finger with the bond tool; the place of the command, one undo step each", async () => {
      const gold = JSON.parse(readFileSync(path.join(root, "tests/data/log/sprout.json"), "utf8")).cases;
      const want_o = JSON.parse(gold.find(c => c.name === "a tie of free angles on a substituted ring atom: the oxygen goes outside the ring").out.mzdraw).atoms.at(-1);
      const want_c = JSON.parse(gold.find(c => c.name === "a tie of free angles on a substituted ring atom: a carbon by default, outside the ring").out.mzdraw).atoms.at(-1);
      const fresh = async () => { await tool(pg, "clear"); await want(pg, { atoms: 0 }); await reveal(pg, "#d2-text"); await pg.fill("#d2-text", "CC1CCCCC1"); await pg.click("#d2-add"); await want(pg, { atoms: 7 }); await frames(pg); };
      // where an atom is on the screen: the first primitive of the display list is the line of the first bond (two carbons, atoms 1 and 2)
      const px = async k => { const bb = await pg.locator("#d2-canvas").boundingBox(), sc = await pg.evaluate("Array.from(window.MZDRAW.scene()).slice(0, 5)"), a = (await doc()).atoms; eq(sc[0], 1); const unit = Math.hypot(sc[3] - sc[1], sc[4] - sc[2]) / Math.hypot(a[1].x - a[0].x, a[1].y - a[0].y); return [bb.x + sc[1] + unit * (a[k].x - a[0].x), bb.y + sc[2] - unit * (a[k].y - a[0].y)]; };
      // the new atom relative to the atom it sprouts from, as in the golden of the command (the page places the structure where it likes)
      const base = JSON.parse(gold.find(c => c.name.startsWith("a tie of free angles on a substituted ring atom: the oxygen")).out.mzdraw).atoms[1];
      const rel = async () => { const a = (await doc()).atoms, f = a[1], n = a.at(-1); return [n.el, Math.round((n.x - f.x) * 1000) / 1000, Math.round((n.y - f.y) * 1000) / 1000]; };
      const delta = w => [w.el, Math.round((w.x - base.x) * 1000) / 1000, Math.round((w.y - base.y) * 1000) / 1000];
      // mouse: the pointer over the ring atom that carries the methyl, Alt+O
      await fresh(); await tool(pg, "bond:1");
      let [x, y] = await px(1); await pg.mouse.move(x, y, { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Alt+o"); await want(pg, { atoms: 8, bonds: 8 });
      eq(await rel(), delta(want_o));
      await shot(pg, "sprout-tie-outside");
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 7, bonds: 7 });                 // one undo step
      // a pen that hovers over the atom
      await pg.mouse.move(5, 5);
      const cdp = await ctx.newCDPSession(pg);
      await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y, pointerType: "pen", button: "none", buttons: 0 });
      penAt = await pg.evaluate("performance.now()");
      await pg.focus("#d2-canvas"); await pg.keyboard.press("Alt+o"); await want(pg, { atoms: 8, bonds: 8 });
      eq(await rel(), delta(want_o));
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 7, bonds: 7 });
      // a finger: a tap on the atom with the bond tool sprouts a carbon at the same place
      await palmOver(pg, penAt);
      [x, y] = await px(1);
      await pg.touchscreen.tap(x, y); await want(pg, { atoms: 8, bonds: 8 });
      eq(await rel(), delta(want_c));
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 7, bonds: 7 });
    });
    // speed-02: ring keys: R a ring of six, Shift+R benzene, Shift+3..8 a ring of that size, fused on the bond under the pointer or sharing the atom
    await step("ring keys by mouse: over the bond of ethane Shift+R fuses a benzene ring, over a bond of that ring R fuses a ring of six and Shift+5 a ring of five; over an atom R shares it; one undo step each; with a ring tool active the keys act and the tool stays; the help lists them", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "bond:1");
      await pg.mouse.click(cx, cy); await want(pg, { atoms: 2, bonds: 1 }); await tool(pg, "select");
      const mid = async (a, b) => { const [p, q] = [await atomPx(a), await atomPx(b)]; return [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]; };
      const first = await doc();
      await pg.mouse.move(...await mid(first.bonds[0].a, first.bonds[0].b), { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Shift+R"); await want(pg, { atoms: 6, bonds: 6 });
      eq((await doc()).bonds.filter(b => b.o === 2).length, 3);
      eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.ring', { what: '6' })"));
      // a bond of the new ring, between two of its new atoms: a ring of six fused there (naphthalene skeleton, the new ring saturated)
      const ring = await doc(), far = ring.bonds.find(b => b.a > first.next - 1 && b.b > first.next - 1);
      await pg.mouse.move(...await mid(far.a, far.b), { steps: 3 });
      await pg.keyboard.press("r"); await want(pg, { atoms: 10, bonds: 11 });
      await shot(pg, "ring-keys");
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 6, bonds: 6 });                    // one undo step per key
      await tool(pg, "ring:6a"); await pg.mouse.move(...await mid(far.a, far.b), { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Shift+5"); await want(pg, { atoms: 9, bonds: 10, tool: "ring:6a" });  // a ring of five on the bond, the ring tool stays
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 6, bonds: 6 });
      // over an atom: R shares it; benzene has one valence left on a corner, so the key is refused there and says so
      await pg.mouse.move(...await atomPx(far.a), { steps: 3 });
      await pg.keyboard.press("r"); await until(pg, "JSON.parse(window.MZDRAW.state()).error === 'error.draw2.hotValence'"); await want(pg, { atoms: 6 });
      const rows = await pg.locator("#d2-hotkeys tr").evaluateAll(r => r.map(x => x.textContent));
      assert(rows.some(t => t.startsWith("Shift+R")) && rows.some(t => t.startsWith("R")) && rows.filter(t => t.startsWith("Shift+5")).length === 2, "the ring keys are in the help (Shift+5 for an atom and for a bond)");
    });
    await step("ring keys by keyboard alone: on an empty canvas Shift+R places a benzene ring with the focus on it, the same key twice more fuses two rings in a line (anthracene); R after leaving the focus places a ring of six below", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "select");
      await pg.mouse.move(5, 5); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Shift+R"); await want(pg, { atoms: 6, bonds: 6 });
      assert((await state(pg)).focus > 0, "the focus is on the ring");
      await pg.keyboard.press("Shift+R"); await want(pg, { atoms: 10, bonds: 11 });
      await pg.keyboard.press("Shift+R"); await want(pg, { atoms: 14, bonds: 16 });
      const smiles = (await pg.evaluate("window.MZDRAW.save('smiles')")).trim();
      eq([(smiles.match(/=/g) || []).length, (smiles.match(/[0-9]/g) || []).length], [7, 6], "three fused rings, seven double bonds: " + smiles);
      await pg.keyboard.press("Escape"); await want(pg, { focus: 0 });
      await pg.keyboard.press("r"); await want(pg, { atoms: 20, bonds: 22 });
    });
    await step("ring keys by touch and pen: a tap is no hover, so Shift+R after a tap on a bond places a ring of its own instead of fusing; a pen that hovers over the bond is a pointer over it, so Shift+R fuses there", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "bond:1");
      await palmOver(pg, penAt);                            // the pen of a step before
      await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 }); await tool(pg, "select");
      const d = await doc(), [p, q] = [await atomPx(d.bonds[0].a), await atomPx(d.bonds[0].b)], [mx, my] = [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2];
      await pg.touchscreen.tap(mx, my); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Shift+R"); await want(pg, { atoms: 8, bonds: 7 });                    // placed, not fused: 2 + 6 atoms
      await pg.keyboard.press("Control+z"); await want(pg, { atoms: 2, bonds: 1 });
      const cdp = await ctx.newCDPSession(pg);
      await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: mx, y: my, pointerType: "pen", button: "none", buttons: 0 });
      penAt = await pg.evaluate("performance.now()");
      await pg.focus("#d2-canvas");
      await pg.keyboard.press("Shift+R"); await want(pg, { atoms: 6, bonds: 6 });                    // fused on the bond
    });
    // speed-04: + and - set the charge of the atom under the pointer (the focused atom first, as before)
    await step("hover charges by mouse and keyboard: + over an atom and - over another with the select tool, one undo step each; with the ring tool the same key picks the charge tool and changes nothing; the focused atom takes + with any tool", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "chain");
      await pg.mouse.click(cx, cy); await want(pg, { atoms: 3, bonds: 2 }); await tool(pg, "select");
      const first = await doc(), chg = async () => (await doc()).atoms.map(a => a.chg || 0);
      await pg.mouse.move(...await atomPx(first.atoms[0].id), { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("+"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[0].chg === 1");
      eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.charge', { what: '1' })"));
      await pg.mouse.move(...await atomPx(first.atoms[2].id), { steps: 3 });
      await pg.keyboard.press("-"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[2].chg === -1");
      eq(await chg(), [1, 0, -1]);
      await shot(pg, "hover-charges");
      await pg.keyboard.press("Control+z"); eq(await chg(), [1, 0, 0]);                              // one undo step per key
      // a ring tool: the key picks the charge tool, the atom under the pointer is as it was
      await tool(pg, "ring:6"); await pg.mouse.move(...await atomPx(first.atoms[2].id), { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("-"); await want(pg, { tool: "charge:-" });
      eq(await chg(), [1, 0, 0]);
      // the keyboard: the focused atom takes the key with any tool, the pointer elsewhere
      await pg.mouse.move(cx + 300, cy + 200, { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Home"); await want(pg, { focus: 1 });
      await pg.keyboard.press("+"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[0].chg === 2");
      await pg.keyboard.press("Escape");
    });
    await step("hover charges by touch and pen: a tap is no hover, so + after a tap picks the charge tool; a pen that hovers over an atom is a pointer over it, so + charges it", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "bond:1");
      await palmOver(pg, penAt);                            // the pen of a step before
      await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 2, bonds: 1 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("+"); await want(pg, { tool: "charge:+" });
      eq((await doc()).atoms.map(a => a.chg || 0), [0, 0]);
      await tool(pg, "select");
      const cdp = await ctx.newCDPSession(pg), [x, y] = await atomPx((await doc()).bonds[0].b);
      await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x, y, pointerType: "pen", button: "none", buttons: 0 });
      penAt = await pg.evaluate("performance.now()");
      await pg.focus("#d2-canvas");
      await pg.keyboard.press("+"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[1].chg === 1");
    });
    // speed-03: the repeat key G does the last key command again, on the object under the pointer or on the whole selection (one step)
    await step("repeat key by mouse: N over an atom, G over another sets it too; with every atom selected and the pointer over nothing G sets them all in one undo step; 2 over a bond then G over another; the help names the key", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "chain");
      await pg.mouse.click(cx, cy); await want(pg, { atoms: 3, bonds: 2 }); await tool(pg, "select");
      const first = await doc(), at = id => atomPx(id);
      await pg.mouse.move(...await at(first.atoms[0].id), { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("n"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[0].el === 'N'");
      await pg.mouse.move(...await at(first.atoms[2].id), { steps: 3 });
      await pg.keyboard.press("g"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[2].el === 'N'");
      eq(await els(), "NCN");
      eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.element', { what: 'N' })"));
      // the whole selection: an oxygen on one atom, then every atom selected and the pointer away from the drawing
      await pg.mouse.move(...await at(first.atoms[1].id), { steps: 3 }); await pg.keyboard.press("o");
      await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[1].el === 'O'");
      await pg.mouse.move(cx + 300, cy + 200, { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Control+a"); await want(pg, { selected: 5 });
      await pg.keyboard.press("g"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms.every(a => a.el === 'O')");
      eq(await pg.innerText("#d2-live"), await pg.evaluate("I18N.t('draw2.say.repeat', { what: '2' })"));
      await shot(pg, "repeat-key");
      await pg.keyboard.press("Control+z"); eq(await els(), "NON");                                   // one undo step for the two atoms
      await pg.keyboard.press("Escape");
      // a command of bonds: the order 2 over one bond, G over the other
      const mid = async k => { const d = await doc(), b = d.bonds[k], [p, q] = [await at(b.a), await at(b.b)]; return [(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]; };
      await pg.mouse.move(...await mid(0), { steps: 3 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("2"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[0].o === 2");
      await pg.mouse.move(...await mid(1), { steps: 3 });
      await pg.keyboard.press("g"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).bonds[1].o === 2");
      assert((await pg.textContent('[data-i18n="draw2.keys.repeat"]')).startsWith("G:"), "the help names the repeat key");   // (the help may be folded: its text, not what is painted)
    });
    await step("repeat key by keyboard alone: a letter on the focused atom, the focus walked to another, G sets that one; with a selection made by the keyboard G sets every selected atom", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "select");
      await pg.mouse.move(5, 5); await pg.focus("#d2-canvas");
      await pg.keyboard.press("Enter"); await pg.keyboard.press("Enter"); await pg.keyboard.press("Enter"); await want(pg, { atoms: 3, bonds: 2, focus: 3 });
      await pg.keyboard.press("s"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[2].el === 'S'");
      await pg.keyboard.press("Home"); await want(pg, { focus: 1 });
      await pg.keyboard.press("g"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[0].el === 'S'");
      eq(await els(), "SCS");
      await pg.keyboard.press("p"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[0].el === 'P'");
      await pg.keyboard.press("Control+a"); await want(pg, { selected: 5 });
      await pg.keyboard.press("g"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms.every(a => a.el === 'P')");
      await pg.keyboard.press("Control+z"); eq(await els(), "PCS");
    });
    await step("repeat key by touch and pen: a finger has no hover, so its route is the selection: a tap with the select tool selects an atom and G repeats on it; a pen that hovers over an atom is a pointer over it, so G repeats there", async () => {
      await tool(pg, "clear"); await want(pg, { atoms: 0 }); await tool(pg, "chain");
      await palmOver(pg, penAt);                            // the pen of the step "sprout keys by touch and pen" (two short steps ago)
      await pg.touchscreen.tap(cx, cy); await want(pg, { atoms: 3, bonds: 2 }); await pg.focus("#d2-canvas");
      // a command to repeat, made by the keyboard: a nitrogen on the first atom; Escape leaves the focus and picks the select tool
      await pg.keyboard.press("Home"); await pg.keyboard.press("n"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[0].el === 'N'");
      await pg.keyboard.press("Escape"); await want(pg, { focus: 0, tool: "select" });
      const d = await doc(), [x, y] = await atomPx(d.atoms[1].id);
      await pg.touchscreen.tap(x, y); await want(pg, { selected: 1 }); await pg.focus("#d2-canvas");
      await pg.keyboard.press("g"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms[1].el === 'N'");
      eq(await els(), "NNC");
      // nothing selected and no pointer over the drawing: the key says where to go and changes nothing
      await pg.keyboard.press("Escape"); await want(pg, { selected: 0 });
      await pg.keyboard.press("g"); await until(pg, "JSON.parse(window.MZDRAW.state()).error === 'error.draw2.repeatTarget'");
      eq(await els(), "NNC");
      const cdp = await ctx.newCDPSession(pg), [px, py] = await atomPx(d.atoms[2].id);
      await cdp.send("Input.dispatchMouseEvent", { type: "mouseMoved", x: px, y: py, pointerType: "pen", button: "none", buttons: 0 });
      penAt = await pg.evaluate("performance.now()");
      await pg.focus("#d2-canvas");
      await pg.keyboard.press("g"); await until(pg, "JSON.parse(window.MZDRAW.save('mzdraw')).atoms.every(a => a.el === 'N')");
    });
  }

  await ctx.close();
} finally {
  await browser.close();
  if (server) server.close();
}
for (const s of steps) console.log(" ", s[1] === "ok" ? "ok  " : "FAIL", s[0], s[1] === "ok" ? "" : s[1]);
for (const e of errs) console.log("  page:", e.join(" "));
console.log(`e2e ${base}: ${steps.filter(s => s[1] === "ok").length}/${steps.length} steps ok, ${errs.length} page errors`);
// the steps this file declares: one that does not run is a failure, and a PR that adds a step needs no edit here
const declared = (readFileSync(fileURLToPath(import.meta.url), "utf8").match(/await step\(/g) || []).length;
process.exit(steps.length === declared && !errs.length && steps.every(s => s[1] === "ok") ? 0 : 1);

// Scratch probe: which keys the page takes from Firefox (defaultPrevented), real copy and paste by keyboard, the wheel.
import { createRequire } from "node:module";
import http from "node:http";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import path from "node:path";
const PW = createRequire(import.meta.url)("playwright"), BROWSER = process.env.MZDRAW_BROWSER || "chromium";
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const TYPES = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".css": "text/css", ".wasm": "application/wasm", ".json": "application/json" };
const server = http.createServer(async (q, s) => {
  let p = decodeURIComponent(new URL(q.url || "/", "http://x").pathname); if (p.endsWith("/")) p += "index.html";
  const f = path.join(root, "site", path.normalize(p));
  try { const b = await readFile(f); s.writeHead(200, { "content-type": TYPES[path.extname(f)] || "application/octet-stream" }); s.end(b); } catch { s.writeHead(404); s.end(); }
});
await new Promise(r => server.listen(0, "127.0.0.1", () => r(null)));
const base = `http://127.0.0.1:${server.address().port}/`;
const browser = await PW[BROWSER].launch({ headless: !process.env.MZDRAW_HEADED });
const say = (...a) => console.log("  tab:", ...a);
try {
  for (const [w, h] of [[1280, 800], [844, 390], [700, 320], [568, 320], [900, 400], [650, 320]]) {
    const ctx = await browser.newContext({ viewport: { width: w, height: h } });
    const pg = await ctx.newPage();
    pg.on("pageerror", e => say("pageerror", String(e)));
    await pg.goto(base);
    for (const t0 = Date.now(); !(await pg.evaluate("document.documentElement.dataset.d2Ready === '1'"));) { if (Date.now() - t0 > 60000) throw new Error("not ready"); await new Promise(r => setTimeout(r, 50)); }
    await pg.evaluate(() => {
      window.__f = []; window.__m = 0;
      new MutationObserver(l => { window.__m += l.length; }).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["style", "tabindex", "hidden"] });
      const nm = e => e && e.tagName ? (e.dataset?.testid || e.id || e.tagName) : String(e);
      for (const n of ["focusin", "focusout"]) document.addEventListener(n, e => window.__f.push(n[5] + ":" + nm(e.target) + ">" + nm(e.relatedTarget) + " m" + window.__m), true);
    });
    const name = "(e => (e.dataset.testid || e.id || e.tagName) + (e.closest('.pal') ? '@' + e.closest('.pal').dataset.pal : ''))(document.activeElement)";
    for (const key of ["Tab", "Shift+Tab"]) {
      await pg.evaluate("document.activeElement && document.activeElement.blur()");
      const seen = []; let stuck = null;
      for (let i = 0; i < 70; i++) {
        await pg.evaluate("window.__f.length = 0");
        await pg.keyboard.press(key);
        const now = await pg.evaluate(name);
        if (seen.length && seen[seen.length - 1] === now) { stuck = [now, await pg.evaluate("window.__f")]; break; }
        seen.push(now);
        if (seen.length > 3 && now === seen[0]) break;
      }
      say(`${w}x${h} ${key}:`, stuck ? "STUCK at " + JSON.stringify(stuck) : "cycle of " + seen.length, JSON.stringify(seen).slice(0, 900));
    }
    await ctx.close();
  }
} catch (e) { say("CRASH", String(e && e.stack || e).slice(0, 600)); }
finally { await browser.close(); server.close(); }

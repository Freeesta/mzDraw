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
const say = (...a) => console.log("  find:", ...a);
try {
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 } });
  const pg = await ctx.newPage();
  await pg.goto(base);
  for (const t0 = Date.now(); !(await pg.evaluate("document.documentElement.dataset.d2Ready === '1'"));) { if (Date.now() - t0 > 60000) throw new Error("not ready"); await new Promise(r => setTimeout(r, 50)); }
  const b = await pg.locator("#d2-canvas").boundingBox();
  await pg.mouse.click(b.x + b.width / 2, b.y + b.height / 2);
  for (const k of ["'", "/"]) {
    await pg.focus("#d2-canvas"); await pg.keyboard.press(k); await new Promise(r => setTimeout(r, 400));
    const where = await pg.evaluate("document.activeElement.id || document.activeElement.tagName");
    await pg.keyboard.press("n"); await new Promise(r => setTimeout(r, 300));
    say("after", k, "focus:", where, "then n:", await pg.evaluate("document.documentElement.dataset.d2"));
    await pg.keyboard.press("Escape");
  }
} catch (e) { say("CRASH", String(e && e.stack || e).slice(0, 600)); }
finally { await browser.close(); server.close(); }

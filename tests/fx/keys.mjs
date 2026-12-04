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
const say = (...a) => console.log("  probe:", ...a);
try {
  const ctx = await browser.newContext({ viewport: { width: 1280, height: 800 }, acceptDownloads: true });
  const pg = await ctx.newPage();
  pg.on("pageerror", e => say("pageerror", String(e)));
  pg.on("console", m => { if (m.type() !== "log") say("console." + m.type(), m.text().slice(0, 300)); });
  await pg.goto(base);
  for (const t0 = Date.now(); !(await pg.evaluate("document.documentElement.dataset.d2Ready === '1'"));) { if (Date.now() - t0 > 60000) throw new Error("not ready"); await new Promise(r => setTimeout(r, 50)); }
  say("ua", await pg.evaluate("navigator.userAgent"));
  const st = () => pg.evaluate("document.documentElement.dataset.d2");
  const b = await pg.locator("#d2-canvas").boundingBox(), cx = b.x + b.width / 2, cy = b.y + b.height / 2;
  await pg.mouse.click(cx, cy); await pg.mouse.click(cx, cy); say("after two clicks", await st());
  await pg.evaluate(() => { window.__k = []; window.addEventListener("keydown", e => window.__k.push([e.key, e.code, e.ctrlKey, e.altKey, e.shiftKey, e.getModifierState("AltGraph"), e.defaultPrevented])); });
  await pg.focus("#d2-canvas");
  for (const k of ["/", "'", "Backspace", "Control+z", "Control+y", "Control+Shift+z", "F2", "Shift+F10", "Escape", "ContextMenu", "Escape", "Alt+ArrowLeft", "Alt+ArrowRight", "Space", "F7", "Control+d", "Control+l", "Control+a", "AltGraph", "F1", "F3", "Control+f", "Control+g", "Control+s", "Control+o", "Control+p", "Control+b", "Control+i", "Control+u", "Control+k", "Control+e", "Control+h", "Control+j", "Control+r"]) {
    await pg.evaluate("window.__k.length = 0"); await pg.focus("#d2-canvas");
    try { await pg.keyboard.press(k); } catch (e) { say("press failed", k, String(e).slice(0, 80)); }
    say("key", k, JSON.stringify(await pg.evaluate("window.__k").catch(e => String(e))), "focus:", await pg.evaluate("document.activeElement && (document.activeElement.id || document.activeElement.tagName)").catch(e => String(e)), "url:", pg.url() === base);
    if (pg.url() !== base) { await pg.goto(base); await new Promise(r => setTimeout(r, 1500)); await pg.evaluate(() => { window.__k = []; window.addEventListener("keydown", e => window.__k.push([e.key, e.code, e.ctrlKey, e.altKey, e.shiftKey, e.getModifierState("AltGraph"), e.defaultPrevented])); }); }
  }
  say("state after keys", await st());
  // real copy and paste by keyboard
  await pg.focus("#d2-canvas"); await pg.keyboard.press("Control+a"); say("select all", await st());
  await pg.evaluate(() => { window.__c = []; for (const n of ["copy", "cut", "paste"]) document.addEventListener(n, e => window.__c.push([n, e.defaultPrevented, [...(e.clipboardData?.types || [])]])); });
  await pg.keyboard.press("Control+c"); await pg.keyboard.press("Control+v"); await new Promise(r => setTimeout(r, 500));
  say("copy/paste events", JSON.stringify(await pg.evaluate("window.__c")), await st());
  await pg.keyboard.press("Control+x"); await new Promise(r => setTimeout(r, 300)); say("cut", JSON.stringify(await pg.evaluate("window.__c")), await st());
  // wheel
  await pg.evaluate(() => { window.__w = []; document.getElementById("d2-canvas").addEventListener("wheel", e => window.__w.push([e.deltaY, e.deltaMode, e.ctrlKey, e.defaultPrevented])); });
  await pg.mouse.move(cx, cy); await pg.mouse.wheel(0, -120); await pg.mouse.wheel(0, 120); await new Promise(r => setTimeout(r, 300));
  say("wheel", JSON.stringify(await pg.evaluate("window.__w")));
  // right button
  await pg.evaluate(() => { window.__m = []; for (const n of ["pointerdown", "pointerup", "contextmenu", "auxclick"]) document.getElementById("d2-canvas").addEventListener(n, e => window.__m.push([n, e.button, e.buttons, e.defaultPrevented])); });
  await pg.mouse.click(cx + 150, cy + 150, { button: "right" }); await new Promise(r => setTimeout(r, 300));
  say("right click", JSON.stringify(await pg.evaluate("window.__m")), "menu:", await pg.evaluate("[...document.querySelectorAll('[role=menu]')].map(m => [m.id, m.hidden, m.offsetParent !== null])").then(JSON.stringify));
  await pg.mouse.click(cx + 150, cy + 150, { button: "middle" }); await new Promise(r => setTimeout(r, 300));
  say("middle click", JSON.stringify(await pg.evaluate("window.__m")));
} catch (e) { say("CRASH", String(e && e.stack || e).slice(0, 600)); }
finally { await browser.close(); server.close(); }

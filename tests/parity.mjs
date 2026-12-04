// Golden parity: the editor module (.wasm, target/pkg-node) replays every command log of the files of tests/data/log/ (one per area, read in the order of their names) to the same bytes as
// the native crate (its example `replay`) and as the recorded outputs (held natively by crates/mzdraw/tests/replay.rs too), the context menu of a right-click on each kind of target (`contexts`) and the settings file after `set` of the layout and export defaults (`settings`); a refused
// request is the same keyed JSON error on both sides.
// Run after tools/build_site.sh and `cargo build -p mzdraw --example replay`:  node tests/parity.mjs
import { createRequire } from "node:module";
import { readFileSync, readdirSync, existsSync, openSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import path from "node:path";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const wasm = createRequire(import.meta.url)(path.join(root, "target/pkg-node/mzdraw_wasm.js"));
// the golden files: every *.json of tests/data/log/, sorted by name, each with some of the sections below (as crates/mzdraw/tests/common reads them)
const logDir = path.join(root, "tests/data/log");
const fx = { cases: [], contexts: [], refused: [], results: [], schemas: [], settings: [], pdf: [], trasf: [], diffs: [], losses: [], values: [], feedbacks: [], histories: [], batches: [] };
for (const f of readdirSync(logDir).filter(f => f.endsWith(".json")).sort()) {
  const part = JSON.parse(readFileSync(path.join(logDir, f), "utf8"));
  for (const k of Object.keys(part)) {
    if (!(k in fx)) throw new Error(`${f}: unknown section ${k}`);
    fx[k].push(...part[k]);
  }
}
const native = request => spawnSync(path.join(root, "target/debug/examples/replay"), { input: request, encoding: "utf8" });
const site = request => { try { return { status: 0, stdout: wasm.replay(request), stderr: "" }; } catch (e) { return { status: 1, stdout: "", stderr: String(e) }; } };

// the engines of mzLab (src/glue.rs): the example `replay_glue` is built here when the command above did not build it
const glueBin = path.join(root, "target/debug/examples/replay_glue");
spawnSync("cargo", ["build", "--locked", "-q", "-p", "mzdraw-wasm", "--example", "replay_glue"], { cwd: root, stdio: "inherit" });
const nativeGlue = request => spawnSync(glueBin, { input: request, encoding: "utf8" });
const siteGlue = request => { try { return { status: 0, stdout: wasm.replay_glue(request), stderr: "" }; } catch (e) { return { status: e.includes?.("engineMissing") ? 2 : 1, stdout: "", stderr: String(e) }; } };

let n = 0, bad = 0;
const check = (ok, what) => { n++; if (!ok) { bad++; console.error("FAIL " + what); } };
// every recorded output of every case (a reaction file is recorded only for the drawings that are a reaction)
for (const c of fx.cases) for (const out of Object.keys(c.out)) {
  const request = JSON.stringify({ ...c.request, out }), a = site(request), b = native(request);
  check(a.status === 0 && b.status === 0, `${c.name} as ${out}: runs on both sides (${a.stderr} ${b.stderr} ${b.error || ""})`);
  check(a.stdout === b.stdout, `${c.name} as ${out}: wasm == native`);
  check(a.stdout === c.out[out], `${c.name} as ${out}: the recorded bytes`);
}
// the context menu (JSON) of a right-click on each kind of target
for (const c of fx.contexts) {
  const request = JSON.stringify(c.request), a = site(request), b = native(request);
  check(a.status === 0 && b.status === 0, `${c.name}: runs on both sides (${a.stderr} ${b.stderr})`);
  check(a.stdout === b.stdout, `${c.name}: wasm == native`);
  if (c.request.out === "tooltip") { check(a.stdout === c.out && c.out.length > 0, `${c.name}: the recorded tooltip`); continue; }   // a text, not a JSON document
  const v = JSON.parse(c.out);
  if (Array.isArray(v)) { check(a.stdout === c.out && v.length === 3, `${c.name}: the recorded place of the menu`); continue; }   // `context-place:`: left, top, max height
  check(a.stdout === c.out && (v.items ? v.items.length > 0 : v.flags.length > 0 && v.valid.length === 2), `${c.name}: the recorded menu or state`);
}
// the table of the operations (`draw-edit-schema/1`)
for (const c of fx.schemas) {
  const request = JSON.stringify(c.request), a = site(request), b = native(request);
  check(a.status === 0 && b.status === 0, `${c.name}: runs on both sides (${a.stderr} ${b.stderr})`);
  check(a.stdout === b.stdout, `${c.name}: wasm == native`);
  const out = Array.isArray(c.out) ? c.out.join("") : c.out; // the golden keeps the table one row per line
  check(a.stdout === out && JSON.parse(out).format === "draw-edit-schema/1", `${c.name}: the recorded table`);
}
// the history of the session (`out: history`) after a log and the history commands `undo:<n>`, `redo:<n>`, `jump:<n>`: the same bytes from the page and from the replay
for (const c of fx.histories) {
  const request = JSON.stringify(c.request), a = site(request), b = native(request);
  check(a.status === 0 && b.status === 0, `${c.name}: runs on both sides (${a.stderr} ${b.stderr})`);
  check(a.stdout === b.stdout, `${c.name}: wasm == native`);
  const h = JSON.parse(c.out);
  check(a.stdout === c.out && h.format === "history/1" && h.steps.length > 0, `${c.name}: the recorded history`);
}
// the settings file after layout and export defaults were set through the route of Editor::set (`set`, the --set of the CLI)
for (const c of fx.settings) {
  const request = JSON.stringify(c.request), a = site(request), b = native(request);
  check(a.status === 0 && b.status === 0, `${c.name}: runs on both sides (${a.stderr} ${b.stderr})`);
  check(a.stdout === b.stdout, `${c.name}: wasm == native`);
  const file = JSON.parse(c.out);
  check(a.stdout === c.out && file.layout && file.export, `${c.name}: the recorded settings`);
}
// the PDF file as base64 (`out: pdf`): the same bytes from the page and from the replay, and the recorded ones
for (const c of fx.pdf) {
  const request = JSON.stringify(c.request), a = site(request), b = native(request);
  check(a.status === 0 && b.status === 0, `${c.name}: runs on both sides (${a.stderr} ${b.stderr})`);
  check(a.stdout === b.stdout, `${c.name}: wasm == native`);
  check(a.stdout === c.out && Buffer.from(c.out, "base64").subarray(0, 8).toString("latin1") === "%PDF-1.7", `${c.name}: the recorded bytes`);
}
// a drawn parent and product as `trasf/1` with its two records (`out: trasf`): the same bytes from the page and from the replay, the recorded ones, the record's delta
for (const c of fx.trasf) {
  const request = JSON.stringify(c.request), a = site(request), b = native(request);
  check(a.status === 0 && b.status === 0, `${c.name}: runs on both sides (${a.stderr} ${b.stderr})`);
  check(a.stdout === b.stdout, `${c.name}: wasm == native`);
  const lines = c.out.split("\n").filter(Boolean), record = JSON.parse(lines[0]);
  check(a.stdout === c.out && lines.length === 3 && record.format === "trasf/1" && record.delta === c.delta, `${c.name}: the recorded record and delta`);
}
// the verdict of a request that asks for one (`draw-result/1`): the same bytes on both sides, exit 0 when `ok` and 1 when not; a request number `n` of a batch is the `id` of an answer without one
for (const c of fx.results) {
  const request = JSON.stringify(c.request), n = c.n ?? 0;
  const a = site(request), b = spawnSync(path.join(root, "target/debug/examples/replay"), { input: request, encoding: "utf8", env: { ...process.env, MZDRAW_REQUEST_N: String(n) } });
  const want = JSON.parse(c.out);
  // exit 0 when `ok`, 1 when an operation or a command failed, 5 when only an `expect` is false (docs/built/exit-codes.md)
  check(a.status === 0 && b.status === (want.ok ? 0 : want.failed ? 1 : 5), `${c.name}: exit codes (wasm ${a.status}, native ${b.status})`);
  check(want.format === "draw-result/1", `${c.name}: a draw-result/1 document`);
  // the .wasm has no batch: its answer carries the id of the request or 0, so only a request with an id or n = 0 is held to the recorded bytes there
  if (c.request.id !== undefined || n === 0) check(a.stdout === c.out, `${c.name}: wasm == the recorded bytes`);
  check(b.stdout === c.out, `${c.name}: native == the recorded bytes`);
}
// what a format would drop of the drawing (`out: loss:FORMAT`, `loss/1`): the same bytes on both sides, the recorded ones
for (const c of fx.losses) {
  const request = JSON.stringify(c.request), a = site(request), b = native(request);
  check(a.status === 0 && b.status === 0, `${c.name}: runs on both sides (${a.stderr} ${b.stderr})`);
  check(a.stdout === b.stdout, `${c.name}: wasm == native`);
  const v = JSON.parse(c.out);
  check(a.stdout === c.out && v.format === "loss/1" && Array.isArray(v.items), `${c.name}: the recorded loss/1`);
}
// the calculated values (arch-web-17, `values/1` and the masses drawn under a structure): through the glue door (the engine `sel` of mzLab),
// wasm == native == the recorded bytes, so the masses and m/z are the same on the page and on the command line; a case that says `plain` goes
// through the plain replay (no engine: the formulas, never a made-up number), which the `.wasm` and the native example answer alike
for (const c of fx.values) {
  const request = JSON.stringify(c.request), [onPage, onCli] = c.plain ? [site(request), native(request)] : [siteGlue(request), nativeGlue(request)];
  // a failed pathway check (`ok` false) makes the native example exit 3 (the .wasm and the glue door answer with the text alone, status 0)
  const exitWanted = c.plain && c.request.out === "pathway-check" && JSON.parse(c.out).ok === false ? 3 : 0;
  check(onPage.status === 0 && onCli.status === exitWanted, `${c.name}: runs on both sides (${onPage.stderr} ${onCli.stderr}); native exit ${onCli.status}, wanted ${exitWanted}`);
  check(onPage.stdout === onCli.stdout, `${c.name}: wasm == native`);
  check(onPage.stdout === c.out, `${c.name}: the recorded bytes`);
  // the engine was there: `values/1` says so, a table has masses with four decimals, a drawing has the mass text
  if (!c.plain) check(!c.refusal && (c.request.commands || []).some(x => x.command === "tp:table") ? /\d+\.\d{4}/.test(c.out) : c.refusal ? /note\W+error\.(grafo|draw2)\.\w+/.test(c.out) && !/\d+\.\d{4}/.test(c.out) : c.request.props ? (c.request.props.text ? /\d+\.\d{4}/.test(c.out) : /"engine":true/.test(c.out)) : c.request.values ? /"engine":true/.test(c.out) : String(c.request.out).startsWith("tptable") ? /\d+\.\d{4}/.test(c.out) : c.request.out === "pathway-check" ? /"engine":true/.test(c.out) : c.request.out === "cdxml" ? /Exact mass \d+\.\d{4}/.test(c.out) : /<text/.test(c.out), `${c.name}: the engine was there`);
}
// the report of a bug or an improvement (`feedback/1`): the same bytes from the page and from the replay, and the recorded ones; the URL
// stays under 6000 bytes and the log is in it only when the request ticked it and it fits
for (const c of fx.feedbacks) {
  const request = JSON.stringify(c.request), a = site(request), b = native(request);
  check(a.status === 0 && b.status === 0, `${c.name}: runs on both sides (${a.stderr} ${b.stderr})`);
  check(a.stdout === b.stdout, `${c.name}: wasm == native`);
  const v = JSON.parse(c.out);
  check(a.stdout === c.out && v.format === "feedback/1" && v.url.length <= 6000, `${c.name}: the recorded bytes`);
  check(v.url.includes("&log=") === (v.truncated === false && !!c.request.feedback.log), `${c.name}: the log is in the URL only when asked for and it fits`);
}
// the semantic diff of two documents: the same patch and hunks on both sides, the recorded ones
for (const c of fx.diffs) {
  const request = JSON.stringify(c.request), a = site(request), b = native(request);
  check(a.status === 0 && b.status === 0, `${c.name}: runs on both sides (${a.stderr} ${b.stderr})`);
  check(a.stdout === b.stdout, `${c.name}: wasm == native`);
  const v = JSON.parse(c.out);
  check(a.stdout === c.out && Array.isArray(v.ops) && Array.isArray(v.hunks), `${c.name}: the recorded patch and hunks`);
}
// plan-16, independent of the proposal code: the hunks come from the `diff` door (a and b made by plain replay, no `propose`), the accepted
// hunks' operations are replayed as a plain log, and the bytes (document and log) must equal what `propose` + `accept` gave, on both sides
for (const c of fx.cases.filter(c => c.request.propose && !c.request.commands)) {
  const R = (req, run = native) => run(JSON.stringify(req)).stdout, { propose, accept = [], ...base } = c.request;
  const a = JSON.parse(R({ ...base, out: "mzdraw" })), b = JSON.parse(R({ ...base, log: [...base.log, ...propose], out: "mzdraw" }));
  const d = JSON.parse(R({ diff: { a, b } }));
  const canon = v => JSON.stringify(v, (_, x) => x && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).sort(([k], [l]) => k < l ? -1 : 1)) : x);
  // a patch that `diff` would not write (rotate, an add with no id) is one hunk by the rule of `hunks`: those cases carry `independent_proof: false` and are only checked for self-consistency (the whole patch or nothing), which is not a proof
  const diffShaped = canon(d.ops) === canon(propose);
  // a case that says `"independent_proof": false` is not covered by this proof (its hunking is the rule of `hunks` alone); anything else must be what diff writes
  check(diffShaped || c.independent_proof === false, `${c.name}: the patch is what diff writes, or the case says it has no independent proof`);
  const plain = { ...base, log: [...base.log, ...(diffShaped ? accept.flatMap(n => d.hunks[n - 1].ops) : accept.length ? propose : [])] };
  for (const out of ["mzdraw", "log"]) {
    const want = R({ ...plain, out }), got = R({ ...c.request, out }), onPage = R({ ...c.request, out }, site);
    check(got === want && onPage === want, `${c.name}: propose + accept equals the plain replay of the accepted hunks (${out})`);
  }
}
// batch input and streaming (`--batch`, NDJSON): the recorded lines, the exit code, and every answered line equal to the page's answer to the same request
for (const c of fx.batches) {
  const run = spawnSync(path.join(root, "target/debug/examples/replay"), c.flags, { input: c.input.join("\n") + "\n", encoding: "utf8" });
  const lines = run.stdout.split("\n").slice(0, -1);
  check(run.stdout.endsWith("\n") && lines.length === c.out.length && lines.every((l, i) => l === c.out[i]), `${c.name}: the recorded lines`);
  check(run.status === c.exit, `${c.name}: exit code ${run.status}`);
  // each line answers as the page does to the same request alone (a carried line starts from the line before it, which the page has no way to say)
  if (!c.flags.includes("--carry")) {
    const requests = c.input.filter(l => l.trim() !== "");
    lines.forEach((text, i) => {
      const row = JSON.parse(text), page = site(requests[i]);
      if (row.error) check(page.status === 1 && JSON.parse(page.stderr).error_key === row.error.error_key && page.stderr === JSON.stringify(row.error), `${c.name}: line ${i}: the page refuses with the same line`);
      // a `draw-result/1` without an id of its own is numbered by its index in a batch; the page has no batch, its number is 0
      else if (row.index === 0 || !String(row.out).startsWith('{"format":"draw-result/1"') || /"id"\s*:/.test(requests[i])) check(page.status === 0 && page.stdout === row.out, `${c.name}: line ${i}: the page answers the same bytes`);
    });
  }
}
// stdin that is not text ends a batch with exit 2 after the lines before it, even when one of them failed (docs/built/batch-ndjson.md)
{
  const input = Buffer.concat([Buffer.from('{"log":[{"op":"nope"}]}\n'), Buffer.from([0xff, 0xfe, 0x0a])]);
  const r = spawnSync(path.join(root, "target/debug/examples/replay"), ["--batch"], { input });
  check(r.status === 2 && r.stdout.toString().split("\n").filter(Boolean).length === 1, "an unreadable stdin ends a batch with exit 2, the lines before it answered");
}
// what the import did not keep, on the plain route: ONE json line on stderr, the data on stdout, exit 0
{
  const r = spawnSync(path.join(root, "target/debug/examples/replay"), [], { input: JSON.stringify({ import: "CC |^1:0,(0,0,;1,0,)|", out: "smiles" }), encoding: "utf8" });
  const note = JSON.parse(r.stderr);
  check(r.status === 0 && r.stdout === "CC" && r.stderr.endsWith("\n") && r.stderr.trim().split("\n").length === 1 && note.format === "draw-notes/1" && JSON.stringify(note.imported) === JSON.stringify([{ key: "draw2.import.cxRadicals", n: 1 }, { key: "draw2.import.cxFields", n: 1 }]), "plain route: the import notes are one stderr line, the data stays on stdout");
  const clean = spawnSync(path.join(root, "target/debug/examples/replay"), [], { input: JSON.stringify({ import: "CCO", out: "smiles" }), encoding: "utf8" });
  check(clean.status === 0 && clean.stderr === "", "plain route: a clean import says nothing on stderr");
}
// stdout that cannot be written to (a full disk): the batch ends with exit 1 and one exact diagnostic line; the answers were lost, so it is not 0.
// /dev/full is a Linux device: on Linux its absence fails the test, elsewhere the check is skipped and says so
if (process.platform === "linux" || existsSync("/dev/full")) {
  check(existsSync("/dev/full"), "/dev/full exists (Linux): the write-error check cannot run without it");
  const full = openSync("/dev/full", "w");
  const r = spawnSync(path.join(root, "target/debug/examples/replay"), ["--batch"], { input: '{"import":"CCO","out":"smiles"}\n', stdio: ["pipe", full, "pipe"], encoding: "utf8" });
  check(r.status === 1 && r.stderr === '{"error_key":"error.draw2.write","params":{"id":0},"class":"refused","exit":1}\n', `a batch whose stdout is full ends 1 with the write line (status ${r.status}, stderr ${JSON.stringify(r.stderr)})`);
} else console.log("skipped: no /dev/full on this platform (the write-error check of a batch)");
// a flag that is none: exit 4 and one diagnostic line naming it, nothing read
{
  const bad = spawnSync(path.join(root, "target/debug/examples/replay"), ["--bogus"], { input: '{"out":"smiles"}\n', encoding: "utf8" });
  const e = JSON.parse(bad.stderr || "{}");
  check(bad.status === 4 && bad.stdout === "" && bad.stderr.endsWith("\n") && e.error_key === "error.draw2.request" && e.params.field === "--bogus" && e.exit === 4, "an unknown flag of the example: exit 4, one line naming the flag");
}
for (const c of fx.refused) {
  const request = JSON.stringify(c.request), a = site(request), b = native(request);
  // the page throws the line, the CLI writes it with a newline and the exit code it says (1 refused, 4 invalid request: docs/built/exit-codes.md)
  const code = JSON.parse(b.stderr || "{}").exit;
  check(a.status === 1 && b.status === code && [1, 4].includes(code), `${c.error_key}: refused on both sides (native exit ${b.status})`);
  check(b.stderr.endsWith("\n") && a.stderr === b.stderr.slice(0, -1) && JSON.parse(a.stderr || "{}").error_key === c.error_key, `${c.error_key}: the same keyed error, one line ending in a newline`);
  if (c.stderr !== undefined) check(a.stderr === c.stderr && c.exit === b.status, `${c.name}: the recorded line and exit code`);
}
// each engine on a drawing whose ids are not 0..n (a ring with three atoms deleted, a chain O-S-Cl added): wasm == native, bytes
const drawn = [{ op: "ring", n: 6, arom: false, x: 0, y: 0 }, { op: "remove", atoms: [2, 3, 5] }, { op: "atom.add", el: "O", x: 3, y: 0 },
  { op: "atom.add", el: "S", x: 4, y: 1 }, { op: "atom.add", el: "Cl", x: 5, y: 2 }, { op: "bond.add", a: 13, b: 14 }, { op: "bond.add", a: 14, b: 15 }];
const engines = [["check", {}, "check/1"], ["cip", {}, "cip/1"], ["cut", { bonds: [[3, 4]] }, "cut/1"], ["mech", { arrows: [] }, "mechanism/1"],
  ["hilite", { layers: [] }, "highlight/1"], ["sel", { part: false }, "selection/1"]];
for (const [engine, args, schema] of engines) {
  const request = JSON.stringify({ log: drawn, engines: [{ engine, args }] }), a = siteGlue(request), b = nativeGlue(request);
  check(a.status === 0 && b.status === 0, `engine ${engine}: runs on both sides (${a.stderr} ${b.stderr})`);
  check(a.stdout === b.stdout, `engine ${engine}: wasm == native`);
  check(JSON.parse(a.stdout || "{}").engines?.[0]?.answer?.schema === schema, `engine ${engine}: answers ${schema}`);
}
{ // several engines in one request keep the request order; a missing engine is the same keyed refusal, exit 2, on both sides
  const request = JSON.stringify({ log: drawn, engines: engines.map(([engine, args]) => ({ engine, args })) }), a = siteGlue(request), b = nativeGlue(request);
  check(a.stdout === b.stdout && JSON.parse(a.stdout).engines.map(e => e.engine).join() === engines.map(e => e[0]).join(), "engines: one request, request order, wasm == native");
  const missing = JSON.stringify({ log: drawn, engines: [{ engine: "nope" }] }), c = siteGlue(missing), d = nativeGlue(missing);
  check(c.status === 2 && d.status === 2 && c.stderr === d.stderr && JSON.parse(d.stderr).error_key === "error.draw2.engineMissing", "engine missing: same keyed refusal, exit 2");
}
check(fx.cases.length >= 3 && fx.refused.length >= 1 && fx.contexts.length >= 14 && fx.settings.length >= 2, "the fixture has cases");
console.log(`parity: ${n - bad}/${n} checks ok`);
process.exit(bad ? 1 : 0);

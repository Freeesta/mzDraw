// The page: forwards pointer, wheel and key events to the editor in the mzdraw .wasm and paints the display list it returns.
// No chemistry and no decision here: what a click does is decided in Rust (crates/mzdraw).

import { build, layout, show, open, PALETTES } from "./palettes.js";
import { NAMES } from "./names.js";
import { contextMenu } from "./context.js";
import { feedbackBoxes } from "./feedback.js";
import { themeFade } from "./fade.js";
import { buildPrefs, applyTheme } from "./prefs.js";
import { unsavedDialog, unsavedOpen } from "./unsaved.js";

const I = /** @type {any} */ (window).I18N, t = (k, p = {}) => I.t(k, p);
const $ = id => /** @type {HTMLElement} */ (document.getElementById(id));
const REPAINT = 1, CHANGED = 2, TOOL = 4, HANDLED = 8, ASK_LABEL = 16, ASK_TEXT = 32, FOCUS = 64, MENU = 512, PROPOSAL = 1024, STEP = 2048;
// what each save format is called when downloaded: file name and media type (png is drawn by the page, savePng; pdf is bytes, savePdf)
const FILES = /** @type {Record<string, [string, string]>} */ ({ molfile: ["drawing.mol", "chemical/x-mdl-molfile"], "molfile-v3000": ["drawing-v3000.mol", "chemical/x-mdl-molfile"],
  sdf: ["drawing.sdf", "chemical/x-mdl-sdfile"], smiles: ["drawing.smi", "chemical/x-daylight-smiles"], ket: ["drawing.ket", "application/json"], cdxml: ["drawing.cdxml", "chemical/x-cdxml"],
  cml: ["drawing.cml", "chemical/x-cml"], rxn: ["drawing.rxn", "chemical/x-mdl-rxnfile"], trasf: ["drawing.trasf.json", "application/json"], tptable: ["drawing.tptable.json", "application/json"], "tptable-csv": ["drawing.tptable.csv", "text/csv"], svg: ["drawing.svg", "image/svg+xml"], [NAMES.slug]: [NAMES.doc, "application/json"], log: ["drawing.log.json", "application/json"] });
/** the columns a TP table can have (`tpcanvas::COLUMNS` in Rust, held equal by a test): only to look up the header of each in the catalog */
const TABLE_COLUMNS = ["name", "structure", "formula", "mass", "adduct", "mz", "mz_obs", "ppm", "rt", "parent", "delta", "shift", "reaction", "level"];
const COLOURS = ["--d2-ink", "--d2-select", "--d2-hover", "--d2-warn", "--d2-preview", "--d2-n", "--d2-o", "--d2-s", "--d2-x", "--d2-p", "--d2-focus", "--d2-accent", "--d2-muted"];

/** @type {any} */ let ed = null;
/** copies the canvas before a new theme is put on the page (fade.js) @type {() => void} */ let beforeTheme = () => {};
/** the context menu of the canvas (context.js) @type {ReturnType<typeof contextMenu>} */ let menu;
const cv = /** @type {HTMLCanvasElement} */ ($("d2-canvas")), g = /** @type {CanvasRenderingContext2D} */ (cv.getContext("2d"));

async function load() {
  const mod = await import(`./pkg/${NAMES.wasm}.js`);
  await mod.default();
  if (mod.version() !== NAMES.bridge) throw new Error("version");
  return mod;
}

/** the CIP notes of the drawing as it is (the module counts what it left without labels); a new one is said once on the live line,
 * after the handler that caused the paint has said its own line (a setting says "set": the note of what was left without labels
 * is the last word, or turning the labels on in the Preferences would hide it) */
let cipSaid = "[]";
function cipNote() {
  const n = ed.cip_notes();
  if (n === cipSaid) return;
  cipSaid = n;
  const said = JSON.parse(n).map((/** @type {[string, number]} */ [key, k]) => t(key, { n: k })).join(" ");
  if (said) queueMicrotask(() => { $("d2-live").textContent = said; });
}

function paint() {
  cipNote();
  const d = ed.scene(), s = ed.strings(), css = getComputedStyle(document.documentElement), col = COLOURS.map(c => css.getPropertyValue(c).trim());
  const r = devicePixelRatio || 1;
  g.setTransform(r, 0, 0, r, 0, 0);
  g.clearRect(0, 0, cv.clientWidth, cv.clientHeight);
  g.lineCap = "round"; g.textBaseline = "middle";
  for (let i = 0; i < d.length;) {
    const op = d[i];
    if (op === 1) { g.strokeStyle = col[d[i + 6]]; g.lineWidth = d[i + 5]; g.beginPath(); g.moveTo(d[i + 1], d[i + 2]); g.lineTo(d[i + 3], d[i + 4]); g.stroke(); i += 7; }
    else if (op === 2) { g.fillStyle = col[d[i + 4]]; g.font = d[i + 3] + "px Arial, Helvetica, sans-serif"; g.textAlign = d[i + 6] ? "left" : "center"; g.fillText(s[d[i + 5]], d[i + 1], d[i + 2]); i += 7; }
    else if (op === 7) { const f = d[i + 7], fam = s[d[i + 9]] ? `"${s[d[i + 9]]}", ` : ""; g.fillStyle = d[i + 8] < 0 ? col[d[i + 4]] : "#" + d[i + 8].toString(16).padStart(6, "0"); g.font = `${f & 2 ? "italic " : ""}${f & 1 ? "bold " : ""}${d[i + 3]}px ${fam}Arial, Helvetica, sans-serif`; g.textAlign = d[i + 6] ? "left" : "center"; g.fillText(s[d[i + 5]], d[i + 1], d[i + 2]); if (d[i + 10] > 0) { const x = d[i + 6] ? d[i + 1] : d[i + 1] - d[i + 12] / 2; g.strokeStyle = g.fillStyle; g.lineWidth = d[i + 11]; g.beginPath(); g.moveTo(x, d[i + 2] + d[i + 10]); g.lineTo(x + d[i + 12], d[i + 2] + d[i + 10]); g.stroke(); } i += 13; }
    else if (op === 8) { g.save(); g.translate(d[i + 1], d[i + 2]); g.rotate(d[i + 3] * Math.PI / 180); g.translate(-d[i + 1], -d[i + 2]); i += 4; }   // the text of a sloped arrow, turned by the angle Rust gives
    else if (op === 9) { g.restore(); i += 1; }
    else if (op === 3) { g.strokeStyle = col[d[i + 5]]; g.lineWidth = 1; g.setLineDash([4, 3]); g.strokeRect(d[i + 1], d[i + 2], d[i + 3], d[i + 4]); g.setLineDash([]); i += 6; }
    else if (op === 6) { g.fillStyle = col[d[i + 7]]; g.beginPath(); g.moveTo(d[i + 1], d[i + 2]); g.lineTo(d[i + 3], d[i + 4]); g.lineTo(d[i + 5], d[i + 6]); g.closePath(); g.fill(); i += 8; }
    else { g.beginPath(); g.arc(d[i + 1], d[i + 2], d[i + 3], 0, 2 * Math.PI); if (op === 4) { g.fillStyle = col[d[i + 4]]; g.fill(); } else { g.strokeStyle = col[d[i + 4]]; g.lineWidth = 2; g.stroke(); } i += 5; }
  }
}

/** the canvas takes the area the palettes leave free @param {number[]} a [x, y, width, height] */
function place(a) {
  const s = $("d2-stage").style, [x, y, w, h] = a.map(v => v + "px");
  if (s.left === x && s.top === y && s.width === w && s.height === h) return;
  Object.assign(s, { left: x, top: y, width: w, height: h });
  size();
}

function size() {
  const r = devicePixelRatio || 1;
  cv.width = Math.round(cv.clientWidth * r); cv.height = Math.round(cv.clientHeight * r);
  if (ed) ed.canvas(cv.clientWidth, cv.clientHeight);
  paint();
}

/** the data of each structure (the data fields of an SDF record) as rows of name and value that can be edited, added and, by
 * emptying the name, taken away; "Apply" gives the rows of one structure to the module, which judges them. Not rebuilt while a
 * field of it is being typed in. @param {any[]} outline */
function dataFields(outline) {
  const box = $("d2-data"), active = document.activeElement;
  if (active && box.contains(active) && active.tagName !== "BUTTON") return;
  const row = (/** @type {string} */ k, /** @type {string} */ v) => {
    const r = document.createElement("div"), name = document.createElement("input"), value = document.createElement("textarea");
    r.className = "row d2-datum"; name.type = "text"; name.value = k; name.maxLength = 80; name.setAttribute("aria-label", t("draw2.data.name")); name.placeholder = t("draw2.data.name");
    value.rows = 1 + v.split("\n").length - 1; value.value = v; value.setAttribute("aria-label", t("draw2.data.value")); value.placeholder = t("draw2.data.value");
    r.append(name, value);
    return r;
  };
  box.replaceChildren(...outline.map((s, i) => {
    const set = document.createElement("fieldset"), legend = document.createElement("legend"), rows = document.createElement("div"), buttons = document.createElement("div");
    const add = document.createElement("button"), apply = document.createElement("button");
    set.dataset.anchor = String(s.anchor);
    legend.textContent = t("draw2.data.piece", { n: i + 1, formula: s.formula });
    rows.append(...s.data.map((/** @type {[string, string]} */ d) => row(d[0], d[1])));
    add.type = apply.type = "button"; add.textContent = t("draw2.data.add"); apply.textContent = t("draw2.data.apply"); buttons.className = "row";
    add.addEventListener("click", () => { const r = row("", ""); rows.append(r); /** @type {HTMLInputElement} */ (r.firstChild).focus(); });
    apply.addEventListener("click", () => {
      const data = [...rows.children].map(r => [/** @type {HTMLInputElement} */ (r.children[0]).value.trim(), /** @type {HTMLTextAreaElement} */ (r.children[1]).value.replace(/\r/g, "").replace(/\n+$/, "")]).filter(d => d[0]);
      const f = after(ed.set_data(s.anchor, JSON.stringify(data))), st = JSON.parse(ed.state());
      $("d2-data-note").textContent = f & CHANGED ? t("draw2.data.done", { n: data.length }) : t(st.error || "error.draw2.data");
    });
    buttons.append(add, apply); set.append(legend, rows, buttons);
    return set;
  }));
}

/** the atom-to-atom map field: what is typed is given to the module, which picks the atom (the focused or the only selected one) and judges the number */
function mapField() {
  const input = /** @type {HTMLInputElement} */ ($("d2-map")), note = $("d2-map-note");
  const apply = () => {
    const f = after(ed.set_map(input.value)), st = JSON.parse(ed.state());
    note.textContent = f & CHANGED ? t("draw2.map.done", { n: Number(input.value.trim()) }) : t(st.error || "error.draw2.map");
  };
  $("d2-map-set").addEventListener("click", apply);
  input.addEventListener("keydown", e => { if (e.key === "Enter") { e.preventDefault(); apply(); } });
}

/** the colour flyout: Automatic, the palette the module lists (each with its name as text, not by colour alone), and a field for a
 * colour typed as hex. A choice goes to the module, which judges it and colours the selected atoms and bonds (or the focused atom) in
 * one undo step; the page decides nothing about colours. */
function colourField() {
  const list = $("d2-colour-list"), input = /** @type {HTMLInputElement} */ ($("d2-colour-hex")), note = $("d2-colour-note");
  const rows = [{ key: "auto", hex: "" }, ...JSON.parse(ed.colour_palette())];
  const choose = (/** @type {string} */ hex, /** @type {string} */ name) => {
    const f = after(ed.set_colour(hex)), st = JSON.parse(ed.state());
    note.textContent = f & CHANGED ? t("draw2.colour.done", { name }) : st.error ? t(st.error) : t("draw2.colour.same", { name });
    $("d2-live").textContent = note.textContent;
    if (st.error === "error.draw2.colour") input.setAttribute("aria-invalid", "true"); else input.removeAttribute("aria-invalid");
    return f;
  };
  list.replaceChildren(...rows.map(r => {
    const b = document.createElement("button"), chip = document.createElement("span"), name = document.createElement("span");
    b.type = "button"; b.dataset.testid = "d2-colour-" + r.key; b.dataset.hex = r.hex;
    chip.className = "chip" + (r.key === "auto" ? " auto" : ""); chip.setAttribute("aria-hidden", "true");
    if (r.hex) chip.style.background = r.hex;
    name.className = "txt"; name.textContent = t("draw2.colour." + r.key);
    b.title = r.key === "auto" ? t("draw2.colour.auto.title") : t("draw2.colour.title", { name: name.textContent });
    b.append(chip, name);
    b.addEventListener("click", e => { choose(r.hex, name.textContent || ""); if (e.detail) cv.focus({ preventScroll: true }); });
    return b;
  }));
  const apply = () => { const f = choose(input.value.trim(), input.value.trim()); if (f & CHANGED) input.value = ""; };
  $("d2-colour-set").addEventListener("click", apply);
  input.addEventListener("input", () => input.removeAttribute("aria-invalid"));
  input.addEventListener("keydown", e => { if (e.key === "Enter") { e.preventDefault(); apply(); } });
}

/** the lines kept under the molecule of the selection (struct-props): one checkbox per line the module lists, ticked when the molecule's choice has it;
 * a tick goes to the module, which judges it and keeps the choice on the molecule in one undo step. The words and numbers are the module's (this
 * file only puts them in a list). The copy of the values as text is the module's too. */
function propsField() {
  const box = $("d2-props-lines"), note = $("d2-props-note"), form = /** @type {HTMLSelectElement} */ ($("d2-props-form"));
  const keys = JSON.parse(ed.props()).keys;
  box.replaceChildren(...keys.map((/** @type {string} */ key) => {
    const label = document.createElement("label"), input = document.createElement("input"), name = document.createElement("span"), val = document.createElement("span");
    input.type = "checkbox"; input.dataset.key = key; input.dataset.testid = "d2-props-" + key;
    name.textContent = t("draw2.props.line." + key); val.className = "val";
    label.title = val.title = t("draw2.props.method." + key);       // every value shows its method
    // the method is visible text under the name (a tooltip is not on the keyboard or on a touch screen), and the title repeats it
    const how = document.createElement("small"); how.className = "how"; how.textContent = t("draw2.props.method." + key);
    const text = document.createElement("span"); text.className = "txt"; text.append(name, val, how);
    label.append(input, text);
    input.addEventListener("change", () => {
      const f = after(ed.toggle_line(key, input.checked)), st = JSON.parse(ed.state());
      note.textContent = f & CHANGED ? t("draw2.say.lines", { what: (st.lines || []).join(", ") }) : st.error ? t(st.error) : "";
      $("d2-live").textContent = note.textContent;
      if (!(f & CHANGED)) input.checked = !input.checked;
    });
    return label;
  }));
  form.replaceChildren(...["text", "tsv", "line"].map(f => new Option(t("draw2.props.form." + f), f)));
  $("d2-props-copy").addEventListener("click", () => {
    const text = ed.copy_values(form.value);
    if (!text) { note.textContent = t(JSON.parse(ed.state()).error || "error.draw2.propsCopy"); return; }
    navigator.clipboard?.writeText(text).catch(() => { });       // best effort
    note.textContent = t("draw2.props.copied", { form: form.options[form.selectedIndex].text });
    $("d2-live").textContent = note.textContent;
  });
}

/** the ticks and the numbers beside them follow the module (only while the section is open: it costs a call) @param {any} st */
function propsState(st) {
  if (!/** @type {HTMLDetailsElement} */ ($("d2-props")).open) return;
  const p = JSON.parse(ed.props()), one = p.selection || (p.structures.length === 1 ? p.structures[0] : null);
  for (const input of /** @type {NodeListOf<HTMLInputElement>} */ ($("d2-props-lines").querySelectorAll("input"))) {
    const key = input.dataset.key || "", val = /** @type {HTMLElement} */ (input.parentElement).querySelector(".val");
    input.checked = !!st.lines && st.lines.includes(key); input.disabled = st.lines === null;
    if (val) val.textContent = one ? (one.values[key] || []).map((/** @type {string[]} */ [n, v]) => `${n} ${v}`).join("; ") : "";
  }
  // why a number is not there, in words (the module's key); the words for "no molecule" go when there is one
  const note = $("d2-props-note"), none = t("draw2.props.none");
  const why = one && (one.error || one.propsError);
  if (st.lines === null) note.textContent = none;
  else if (why) note.textContent = t(why);
  else if (note.textContent === none || (one && note.dataset.why)) note.textContent = "";
  note.dataset.why = why ? "1" : "";
}

/** the colour in use on the selection is the pressed one; a mixed selection presses none @param {any} st */
function colourState(st) {
  const now = st.colour;
  for (const b of /** @type {NodeListOf<HTMLElement>} */ ($("d2-colour-list").querySelectorAll("button"))) b.setAttribute("aria-pressed", String(now !== null && b.dataset.hex === now));
}

/** the annotation of each structure: level, identifier, evidence, note; what is typed is given to the module, which decides @param {any[]} outline */
function annFields(outline) {
  const box = $("d2-ann"), active = document.activeElement;
  if (active && box.contains(active) && active.tagName !== "BUTTON") return;
  const schema = JSON.parse(ed.ann_schema());
  $("d2-ann-kinds").textContent = t("draw2.ann.kinds", { list: schema.kinds.join(", ") });
  box.replaceChildren(...outline.map((s, i) => {
    const set = document.createElement("fieldset"), legend = document.createElement("legend"), apply = document.createElement("button");
    const scale = document.createElement("select"), level = document.createElement("select"), id = document.createElement("input"), evidence = document.createElement("textarea"), note = document.createElement("textarea");
    set.dataset.anchor = String(s.anchor);
    const a = s.ann || { scale: schema.scale, level: "", known: true, identifier: "", evidence: "", note: "", entries: 0 };
    legend.textContent = t("draw2.data.piece", { n: i + 1, formula: s.formula });
    // the scales are those of the module (and the scale of a file, as it is written); the levels follow the scale, and a level
    // not of the scale (as read from a file) is kept and offered as "of the file"
    const scales = schema.scales.map((/** @type {any} */ x) => x.name);
    for (const n of [...scales, ...(scales.includes(a.scale) ? [] : [a.scale])]) scale.append(new Option(scales.includes(n) ? t(`draw2.ann.scale.${n}`) : t("draw2.ann.scale.file", { scale: n }), n));
    scale.value = a.scale;
    const fill = (/** @type {string} */ keep = level.value) => {
      // the list (and which level is "of the file") is the module's; the chosen level stays if the new list has it
      const list = JSON.parse(ed.ann_levels(scale.value, a.level));
      level.replaceChildren(new Option(t("draw2.ann.level.none"), ""), ...list.map((/** @type {any} */ x) => new Option(x.ofFile ? t("draw2.ann.level.file", { level: x.level }) : t("draw2.ann.level.m", { level: x.level, meaning: t(`draw2.ann.level.${scale.value}.${x.level}`) }), x.level)));
      level.value = list.some((/** @type {any} */ x) => x.level === keep) ? keep : "";
    };
    scale.addEventListener("change", () => fill());
    fill(a.level);
    id.type = "text"; id.value = a.identifier; id.maxLength = 200; evidence.value = a.evidence; note.value = a.note;
    evidence.rows = 2; note.rows = 1;
    const field = (/** @type {string} */ key, /** @type {HTMLElement} */ el) => { const l = document.createElement("label"); l.className = "d2-annf"; l.append(t(key), el); return l; };
    apply.type = "button"; apply.textContent = t("draw2.data.apply");
    apply.addEventListener("click", () => {
      const f = after(ed.annotate(s.anchor, scale.value, level.value, id.value, evidence.value.replace(/\r/g, ""), note.value.replace(/\r/g, ""))), st = JSON.parse(ed.state());
      $("d2-ann-note").textContent = f & CHANGED ? t(level.value ? "draw2.ann.done" : "draw2.ann.gone", { level: level.value }) : t(st.error || "error.draw2.ann");
    });
    const history = document.createElement("p"); history.className = "hint"; history.textContent = a.entries > 1 ? t("draw2.ann.history", { n: a.entries }) : "";
    set.append(legend, field("draw2.ann.scale", scale), field("draw2.ann.level", level), field("draw2.ann.identifier", id), field("draw2.ann.evidence", evidence), field("draw2.ann.note", note), apply, history);
    return set;
  }));
}

/** the text of one check/1 warning, from the Drawing check catalog @param {any} w */
function warningText(w) {
  const allowed = (w.allowed || []).join(", ");
  return t(`draw.check.${w.code}.what`, { el: w.el || "", valence: w.valence ?? "", allowed, q: w.q ?? "", fix: w.fix ?? "", n: w.n ?? "", iso: w.iso ?? "", list: allowed });
}

/** the calculated values of one structure or of the selection as one sentence: the numbers are the module's strings, this only puts them in words (no chemistry here) @param {any} v @param {string[]} adducts */
function valuesText(v, adducts) {
  if (!v) return "";
  if (v.error) return t(v.error);
  if (v.mass === null) return "";
  const parts = [t("draw2.values.mono", { mass: v.mass })];
  if (v.average) parts.push(t("draw2.values.average", { mass: v.average }));
  if (v.ionMz) parts.push(t("draw2.values.ion", { mz: v.ionMz }));
  for (const a of adducts) if (v.mz[a]) parts.push(`${a} ${v.mz[a]}`);
  return parts.join("; ") + ".";
}

/** the history list (`history()` of the module: the steps newest first, the current one marked): it only paints them, a click or Enter
 *  on a row sends `jump:<index>` and the module undoes or redoes to that step */
/** the last `history()` text the list was built from @type {string} */
let shown = "";
function historyList() {
  const box = $("d2-history"), list = $("d2-history-list");
  if (!(/** @type {HTMLDetailsElement} */ (box)).open) return;
  const text = ed.history();
  if (text === shown && list.childElementCount) return;      // nothing changed: the rows stay, so a press that began on one still ends on it
  shown = text;
  const h = JSON.parse(text), had = list.contains(document.activeElement), keep = /** @type {HTMLElement | null} */ (document.activeElement)?.dataset.index;
  const rows = [...h.steps, { say: "draw2.history.start", what: "", index: 0, state: h.start }];
  list.replaceChildren(...rows.map((/** @type {any} */ r, /** @type {number} */ i) => {
    const li = document.createElement("li");
    li.setAttribute("role", "option"); li.dataset.index = String(r.index); li.dataset.state = r.state;
    li.setAttribute("aria-selected", String(r.state === "current"));
    li.tabIndex = (keep !== undefined ? String(r.index) === keep : r.state === "current") ? 0 : -1;
    li.textContent = (r.state === "undone" ? "↷ " : "") + t(r.say, { what: r.what });
    return li;
  }));
  if (had) /** @type {HTMLElement | null} */ (list.querySelector('[tabindex="0"]'))?.focus({ preventScroll: true });
  if (!list.querySelector('[tabindex="0"]')) /** @type {HTMLElement} */ (list.firstElementChild)?.setAttribute("tabindex", "0");
}

function historyEvents() {
  const list = $("d2-history-list"), jump = (/** @type {HTMLElement} */ li) => {
    after(ed.command("jump:" + li.dataset.index)); list.querySelector(`[data-index="${li.dataset.index}"]`)?.setAttribute("tabindex", "0");
    $("d2-live").textContent = t("draw2.say.jump", { what: li.dataset.index });
  };
  $("d2-history").addEventListener("toggle", historyList);
  list.addEventListener("click", e => { const li = /** @type {HTMLElement} */ (e.target).closest("li"); if (li) { jump(li); /** @type {HTMLElement | null} */ (list.querySelector(`[data-index="${li.dataset.index}"]`))?.focus({ preventScroll: true }); } });
  list.addEventListener("keydown", e => {
    const li = /** @type {HTMLElement} */ (e.target).closest("li");
    if (!li) return;
    const move = { ArrowDown: li.nextElementSibling, ArrowUp: li.previousElementSibling, Home: list.firstElementChild, End: list.lastElementChild }[e.key];
    if (move) { e.preventDefault(); li.tabIndex = -1; /** @type {HTMLElement} */ (move).tabIndex = 0; /** @type {HTMLElement} */ (move).focus({ preventScroll: true }); }
    else if (e.key === "Enter") { e.preventDefault(); jump(li); }
  });
}

function refresh() {
  const st = JSON.parse(ed.state());
  show(st);
  historyList();
  colourState(st);
  propsState(st);
  textBar(st);
  for (const b of document.querySelectorAll("button[data-cmd]")) {
    const c = /** @type {HTMLElement} */ (b).dataset.cmd || "";
    if (c.includes(":") || ["select", "erase", "arrow", "plus", "chain", "lonepair"].includes(c)) b.setAttribute("aria-pressed", String(c === st.tool));
    if (c === "move-here") b.setAttribute("aria-pressed", String(st.moveHere));
    if (c === "undo") /** @type {HTMLButtonElement} */ (b).disabled = !st.undo;
    if (c === "redo") /** @type {HTMLButtonElement} */ (b).disabled = !st.redo;
    if (c === "copy" || c === "cut" || c === "duplicate") /** @type {HTMLButtonElement} */ (b).disabled = !st.selected;
    if (c === "paste") /** @type {HTMLButtonElement} */ (b).disabled = !st.clip;
    // what "Label arrows" writes now, and what that means, as the module says (the choice is the scheme's, else the Preferences'); the tooltip stays the catalog's
    if (c === "pathway-label") b.setAttribute("aria-description", t(st.labels.now, { adduct: st.labels.adduct }));
  }
  $("d2-outline").replaceChildren(...st.outline.map((/** @type {any} */ s, /** @type {number} */ i) => {
    const li = document.createElement("li");
    li.textContent = t("draw2.outline.piece", { n: i + 1, formula: s.formula, atoms: s.atoms, bonds: s.bonds }) + (s.ann ? " " + t("draw2.outline.level", { level: s.ann.level }) : "")
      + (s.lens ? " " + t(s.lens.delta ? "draw2.outline.lens" : "draw2.outline.lens.same", s.lens) : "");
    return li;
  }));
  if (!st.outline.length) { const li = document.createElement("li"); li.textContent = t("draw2.outline.empty"); $("d2-outline").append(li); }
  // the calculated values, one line per structure, apart from the outline (which keeps its words)
  $("d2-values").replaceChildren(...st.values.structures.map((/** @type {any} */ v, /** @type {number} */ i) => {
    const li = document.createElement("li");
    li.textContent = t("draw2.values.piece", { n: i + 1 }) + " " + (valuesText(v, st.values.adducts) || t("draw2.values.none"));
    return li;
  }));
  const sel = st.values.selection;
  $("d2-values-sel").textContent = sel ? t("draw2.values.selection", { formula: sel.formula, atoms: sel.atoms }) + " " + valuesText(sel, st.values.adducts) : "";
  dataFields(st.outline); annFields(st.outline);
  { const lens = /** @type {HTMLSelectElement | null} */ (document.getElementById("d2-style-display.lens")); if (lens && lens.value !== st.lens) lens.value = st.lens; }
  $("d2-lens-note").textContent = st.lensNote ? t(st.lensNote.key, { n: st.lensNote.n }) : "";
  $("d2-focus").textContent = st.focus ? focusText(st.focus) : "";
  for (const [id, kind] of [["d2-element", "atom:"], ["d2-label", "label:"], ["d2-text-tool", "text:"]]) {
    const input = /** @type {HTMLInputElement} */ ($(id)), on = st.tool.startsWith(kind);
    input.classList.toggle("on", on);
    // the field shows the tool: what it holds when another tool is chosen is taken away (a text still being typed is left, a
    // refused one is not)
    if (!on && input.value && (document.activeElement !== input || input.hasAttribute("aria-invalid"))) { input.value = ""; input.removeAttribute("aria-invalid"); }
  }
  // the counts are not painted on the canvas: they stay for assistive technology, in a visually hidden live region (and "What is drawn" of the Check panel lists the same)
  const counts = document.createElement("span"); counts.className = "sr"; counts.id = "d2-counts";
  counts.textContent = t(st.objects ? "draw2.count.objects" : "draw2.count", { atoms: st.atoms, bonds: st.bonds, objects: st.objects });
  $("d2-status").replaceChildren(counts);
  // a report Rust keeps until the next step (the stereo guard) is shown on the canvas, as well as said by the live line
  if (st.notice.key) { const n = document.createElement("span"); n.className = "d2-notice"; n.textContent = " " + t(st.notice.key, { what: st.notice.what }); $("d2-status").append(n); }
  const list = $("d2-warnings"), ws = (st.check && st.check.warnings) || [];
  list.replaceChildren(...ws.map((/** @type {any} */ w) => {
    const li = document.createElement("li"), b = document.createElement("span");
    b.className = "lvl"; b.textContent = t(`draw.check.level.${w.level}`) + ": ";
    li.append(b, warningText(w)); li.dataset.code = w.code;
    return li;
  }));
  // the drawing checks: Rust names the checks that have findings, the page lists them (a line selects what it is about)
  const std = st.std.lines;
  $("d2-std-list").replaceChildren(...std.map((/** @type {any} */ c) => {
    const li = document.createElement("li"), b = document.createElement("button"), g = document.createElement("span");
    g.className = "lvl"; g.textContent = t(`draw2.std.grade.${c.grade}`);
    b.type = "button"; b.dataset.key = c.key; b.dataset.grade = c.grade; b.append(g, " ", t(`draw2.${c.key}`, { n: c.n }));
    li.append(b); return li;
  }));
  $("d2-std-note").textContent = st.std.none ? t("draw2.std.none") : "";
  $("d2-summary").textContent = !st.atoms ? t("draw.check.empty") : ws.length ? t("draw.check.found", { n: ws.length }) : t("draw.check.ok");
  proposalPanel(st.proposal);
  if (st.error) $("d2-live").textContent = I.err({ error_key: st.error, params: st.errorParams || {} }).message;
  else if (st.proposal?.speak) $("d2-live").textContent = t(st.say.key, { what: st.say.what }) + " " + hunkText(st.proposal, st.proposal.hunks.find((/** @type {any} */ h) => h.n === st.proposal.cur));
  else if (st.say.key) $("d2-live").textContent = t(st.say.key, { what: st.say.what, ...st.say.params });
  document.documentElement.dataset.d2 = JSON.stringify({ focus: st.focus ? st.focus.index : 0, atoms: st.atoms, bonds: st.bonds, objects: st.objects, tool: st.tool, style: st.style, warnings: ws.length, std: std.length, selected: st.selected });
}

/** what a hunk does, in words: the parts Rust names, in the language of the page @param {any} p @param {any} h */
function hunkText(p, h) {
  return h ? t("draw2.proposal.at", { n: h.n, of: p.hunks.length }) + " " + h.say.map((/** @type {[string, string]} */ [key, what]) => t(key, { what })).join(" ") : "";
}

/** the panel of the open proposal: one line per hunk with what it does, and the buttons; every button is a call to the module @param {any} p */
function proposalPanel(p) {
  const box = $("d2-proposal");
  box.hidden = !p;
  if (!p) return;
  $("d2-proposal-at").textContent = hunkText(p, p.hunks.find((/** @type {any} */ h) => h.n === p.cur)) || t("draw2.proposal");
  $("d2-proposal-list").replaceChildren(...p.hunks.map((/** @type {any} */ h) => {
    const li = document.createElement("li"), say = document.createElement("span");
    li.setAttribute("aria-current", String(h.n === p.cur));
    say.className = "say"; say.textContent = t("draw2.proposal.hunk", { n: h.n, what: h.say.map((/** @type {[string, string]} */ [key, what]) => t(key, { what })).join(" ") });
    li.append(say);
    for (const [act, key] of [["select", "select"], ["accept", "accept"], ["reject", "reject"]]) {
      const b = document.createElement("button");
      b.type = "button"; b.dataset.act = `${act}:${h.n}`; b.textContent = t(`draw2.proposal.${key}`); b.title = t(`draw2.proposal.${key}.title`);
      li.append(b);
    }
    return li;
  }));
}

/** the buttons of the proposal panel and the patch field; what a hunk is and does is decided in the module */
function proposalEvents() {
  $("d2-proposal").addEventListener("click", e => {
    const b = /** @type {HTMLElement} */ (e.target).closest("button");
    const act = b === $("d2-accept-all") ? "accept-all" : b === $("d2-reject-all") ? "reject-all" : b?.dataset.act;
    if (!act) return;
    after(ed.proposal(act));
    cv.focus({ preventScroll: true });
  });
  $("d2-propose").addEventListener("click", () => {
    const note = $("d2-patch-note");
    try { after(ed.propose(/** @type {HTMLTextAreaElement} */ ($("d2-patch")).value)); note.textContent = ""; cv.focus({ preventScroll: true }); }
    catch (e) { note.textContent = I.err(JSON.parse(String(e))).message; }
  });
}

/** the step field (tp-11): paints what the module says (the rows its filter selects, the chosen row, the live line) and forwards the
 *  text, the keys and the taps; the filter, the sites, `[` `]` `Enter` `Escape` and the overlay are decided in the module */
function stepField() {
  const box = $("d2-step"), input = /** @type {HTMLInputElement} */ ($("d2-step-text")), list = $("d2-step-list");
  const s = JSON.parse(ed.step_field()), was = !box.hidden;
  box.hidden = !s.open;
  if (!s.open) { if (was) cv.focus({ preventScroll: true }); return; }
  if (input.value !== s.text) input.value = s.text;       // the text is the module's: a field opened again starts empty
  if (!was) input.focus();
  list.replaceChildren(...s.rows.map((/** @type {any} */ r, /** @type {number} */ i) => {
    const li = document.createElement("li"), name = document.createElement("span"), delta = document.createElement("span");
    li.setAttribute("role", "option"); li.setAttribute("aria-selected", String(i === s.pick)); li.dataset.i = String(i); li.id = `d2-step-row-${i}`;
    name.textContent = r.name; delta.className = "delta"; delta.textContent = r.mass ? `${r.delta}  ${r.mass}` : r.delta;
    li.append(name, delta);
    return li;
  }));
  input.setAttribute("aria-activedescendant", s.rows.length ? `d2-step-row-${s.pick}` : "");
  $("d2-step-line").textContent = s.error ? t(s.error)
    : !s.rows.length ? t("draw2.step.nomatch")
    : !s.sites.length ? t("draw2.step.nosite", { step: s.step, delta: s.delta })
    : t("draw2.step.line", { step: s.step, delta: s.delta, at: s.at, n: s.site + 1, of: s.sites.length });
}

function stepEvents() {
  const input = /** @type {HTMLInputElement} */ ($("d2-step-text"));
  input.addEventListener("input", () => after(ed.step_text(input.value)));
  // every key goes to the module, which says which are the field's (`[` `]` Enter Escape, the arrows); the others are typed
  input.addEventListener("keydown", e => {
    if (((e.ctrlKey && !e.altKey) || e.metaKey) || e.isComposing) return;       // Ctrl with Alt is AltGr: the module decides
    const f = ed.key(e.key, mods(e), e.timeStamp);
    if (after(f) & HANDLED) e.preventDefault();
  });
  $("d2-step-list").addEventListener("click", e => { const li = /** @type {HTMLElement} */ (e.target).closest("li"); if (li) after(ed.step_pick(Number(li.dataset.i))); });
  $("d2-step-derive").addEventListener("click", () => after(ed.step_derive() | CHANGED));
  $("d2-step-close").addEventListener("click", () => after(ed.step_close()));
}

/** where the keyboard focus is, in words @param {any} f */
function focusText(f) {
  // one whole sentence per case: nothing is glued together
  const key = f.charge > 0 ? "draw2.focus.atom.plus" : f.charge < 0 ? "draw2.focus.atom.minus" : "draw2.focus.atom";
  const said = t(key, { name: f.name, index: f.index, of: f.of, bonds: f.bonds, hydrogens: f.hydrogens, n: Math.abs(f.charge) });
  // the enhanced-stereo group of the atom is a sentence of its own, after the first
  return f.group ? said + " " + t("draw2.focus.atom.group", { what: f.group }) : said;
}

/** acts on the flags an editor call returned @param {number} f */
function after(f) {
  if (f & REPAINT) paint();
  if (f & (CHANGED | TOOL | PROPOSAL)) refresh();
  if (f & CHANGED) autosave.touch();
  if (f & PALETTES) { layout(); keep(); }
  if (f & STEP) stepField();
  menu?.sync();
  if (f & FOCUS) { refresh(); const st = JSON.parse(ed.state()); $("d2-live").textContent = st.focus ? focusText(st.focus) : t("draw2.focus.none"); }
  return f;
}

/** the text panel (state.text): shown while a text is selected or edited. Each control forwards to the module (`text_style`, `text_edit`,
 * `text_input`) and shows what the module says: the style of the range, `null` for a mixed one. The page decides nothing about text. */
const textPanel = (() => {
  const $in = () => /** @type {HTMLInputElement} */ ($("d2-text-input"));
  /** @type {any} */ let now = null, said = "", built = false;
  const colours = () => /** @type {HTMLElement} */ ($("d2-text-colours"));
  /** the keyboard goes to the text while it is edited, to the canvas when it is only selected */
  const focus = () => { const x = JSON.parse(ed.state()).text; if (x?.editing) $in().focus({ preventScroll: true }); };
  const style = (/** @type {string} */ kind, /** @type {string} */ value) => { after(ed.text_style(kind, value) | CHANGED); const st = JSON.parse(ed.state()); if (st.error) $("d2-status").textContent = t(st.error); else $("d2-status").textContent = ""; focus(); };
  const build = () => {
    built = true;
    for (const b of /** @type {NodeListOf<HTMLElement>} */ ($("d2-textbar").querySelectorAll("button[data-text]"))) b.addEventListener("click", () => style(b.dataset.text || "", ""));
    $("d2-text-edit").addEventListener("click", () => { after(ed.text_edit(!now?.editing) | CHANGED); focus(); if (!now?.editing) cv.focus({ preventScroll: true }); });
    $("d2-text-font").addEventListener("change", e => style("font", /** @type {HTMLSelectElement} */ (e.target).value));
    $("d2-text-size").addEventListener("change", e => style("size", /** @type {HTMLSelectElement} */ (e.target).value));
    const pop = colours(), open = $("d2-text-colour");
    for (const r of [{ key: "auto", hex: "" }, ...JSON.parse(ed.colour_palette())]) {
      const b = document.createElement("button"), sw = document.createElement("span"), name = document.createElement("span");
      b.type = "button"; b.dataset.hex = r.hex; b.dataset.testid = "d2-text-colour-" + r.key;
      sw.className = "sw"; sw.setAttribute("aria-hidden", "true"); if (r.hex) sw.style.background = r.hex;
      name.textContent = t("draw2.colour." + r.key); b.append(sw, name);
      b.addEventListener("click", () => { pop.hidden = true; open.setAttribute("aria-expanded", "false"); style("colour", r.hex); });
      pop.append(b);
    }
    open.addEventListener("click", () => { pop.hidden = !pop.hidden; open.setAttribute("aria-expanded", String(!pop.hidden)); if (!pop.hidden) /** @type {HTMLElement} */ (pop.querySelector('[aria-pressed="true"]') || pop.querySelector("button"))?.focus(); });
    pop.addEventListener("keydown", e => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); pop.hidden = true; open.setAttribute("aria-expanded", "false"); open.focus(); } });
    // typed text that did not come through a key (an input method, a phone's keyboard, a dictation)
    const inp = $in();
    inp.addEventListener("input", e => { if (/** @type {InputEvent} */ (e).isComposing) return; const v = inp.value; inp.value = ""; if (v) after(ed.text_input(v) | CHANGED); });
    inp.addEventListener("compositionend", e => { const v = /** @type {CompositionEvent} */ (e).data; inp.value = ""; if (v) after(ed.text_input(v) | CHANGED); });
  };
  /** @param {any} st the state of the module */
  const show = st => {
    const x = st.text, bar = $("d2-textbar");
    if (!built) build();
    bar.hidden = !x; now = x;
    if (!x) { colours().hidden = true; $("d2-text-colour").setAttribute("aria-expanded", "false"); said = ""; if (document.activeElement === $in()) cv.focus({ preventScroll: true }); return; }
    const edit = $("d2-text-edit");
    edit.setAttribute("aria-pressed", String(x.editing)); edit.textContent = t(x.editing ? "draw2.text.done" : "draw2.text.edit"); edit.title = t(x.editing ? "draw2.text.done.title" : "draw2.text.edit.title");
    for (const b of /** @type {NodeListOf<HTMLElement>} */ (bar.querySelectorAll("button[data-text]"))) { const v = x.style[b.dataset.text || ""]; b.setAttribute("aria-pressed", v === null ? "mixed" : String(v)); }
    // the lists and the entries come from the module (`fontKey`, `fontExtra`, `sizes`, `range`): this only paints them
    const fonts = /** @type {HTMLSelectElement} */ ($("d2-text-font")), sizes = /** @type {HTMLSelectElement} */ ($("d2-text-size"));
    const opt = (/** @type {string} */ v, /** @type {string} */ label, /** @type {boolean} */ off = false) => { const o = document.createElement("option"); o.value = v; o.textContent = label; o.disabled = off; return o; };
    fonts.replaceChildren(...(x.fontExtra ? [opt(x.fontExtra.key, x.fontExtra.name || t("draw2.text.mixed"), true)] : []), ...x.fonts.map((/** @type {any} */ f) => opt(f.key, f.name || t("draw2.text.font.default"))));
    fonts.value = x.fontKey;
    sizes.replaceChildren(...(x.style.size === null ? [opt("-1", t("draw2.text.size.mixed"), true)] : []), ...x.sizes.map((/** @type {number} */ n) => opt(String(n), t("draw2.text.size.pct", { n }))));
    sizes.value = x.style.size === null ? "-1" : String(x.style.size);
    for (const b of /** @type {NodeListOf<HTMLElement>} */ (colours().querySelectorAll("button"))) b.setAttribute("aria-pressed", String(x.style.colour !== null && b.dataset.hex === x.style.colour));
    // the keyboard goes to the text while it is edited, and back to the canvas when it stops
    const at = document.activeElement;
    if (x.editing && (at === cv || at === document.body)) $in().focus({ preventScroll: true });
    else if (!x.editing && at === $in()) cv.focus({ preventScroll: true });
    const range = t("draw2.text.range." + x.range.kind, x.range);
    const line = t("draw2.text.state", { range });
    if (line !== said) { said = line; $("d2-text-state").textContent = line; }
  };
  return { show };
})();
/** @param {any} st */
function textBar(st) { textPanel.show(st); }

// Autosave: the document is written to the browser's private file system (OPFS) one second after the last change, and offered back
// on the next visit. What is worth offering and what a saved text holds is decided in Rust (saved_summary, open). While an offer
// waits for its answer nothing is written, so the saved drawing cannot be lost to a stray click. Without OPFS there is no autosave.
const autosave = (() => {
  const NAME = NAMES.autosave;
  let timer = 0, last = "", paused = false;
  // the file of the name in use, and the files an earlier name wrote (read when the current one is not there)
  const OLD = NAMES.autosaveOld;
  const file = async (/** @type {boolean} */ create, /** @type {string} */ name = NAME) => (await (await navigator.storage.getDirectory()).getFileHandle(name, { create }));
  const mark = (/** @type {string} */ k, /** @type {string} */ v) => { document.documentElement.dataset[k] = v; };
  async function write() {
    timer = 0;
    const text = ed.save(NAMES.slug);
    if (paused || text === last) return;
    try {
      const w = await (await file(true)).createWritable();
      await w.write(text); await w.close();
      last = text; mark("d2Saved", String(Number(document.documentElement.dataset.d2Saved || 0) + 1));
    } catch { mark("d2Autosave", "off"); }
  }
  async function read() {
    for (const name of [NAME, ...OLD]) { try { return await (await (await file(false, name)).getFile()).text(); } catch { /* not there */ } }
    return "";
  }
  async function drop() {
    for (const name of [NAME, ...OLD]) { try { await (await navigator.storage.getDirectory()).removeEntry(name); } catch { /* nothing saved */ } }
  }
  /** shows the offer when a drawing worth restoring was saved */
  async function offer() {
    const text = await read(), found = text && ed.saved_summary(text);
    mark("d2Autosave", "on");
    if (!found) return;
    paused = true;
    const n = JSON.parse(found), bar = $("d2-restore");
    $("d2-restore-text").textContent = t(n.objects ? "draw2.restore.found.objects" : "draw2.restore.found", n);
    const done = (/** @type {string} */ say) => { bar.hidden = true; paused = false; $("d2-live").textContent = t(say); size(); cv.focus({ preventScroll: true }); };
    // the saved drawing replaces what was drawn while the offer waited: the guard asks first when that holds unsaved work
    $("d2-restore-yes").addEventListener("click", () => guarded(discard => {
      try { last = text; after(ed.open_drawing(text, discard)); after(ed.fit(cv.clientWidth, cv.clientHeight)); done("draw2.restore.done"); }
      catch (e) { $("d2-restore-text").textContent = I.err(JSON.parse(String(e))).message; }
    }));   // not once: a Cancel in the question leaves the offer as it was
    $("d2-restore-no").addEventListener("click", async () => { await drop(); done("draw2.restore.dropped"); }, { once: true });
    bar.hidden = false; size();
  }
  return {
    offer,
    touch() { if (!timer) timer = setTimeout(write, 1000); else { clearTimeout(timer); timer = setTimeout(write, 1000); } },
    flush() { if (timer) { clearTimeout(timer); write(); } },
  };
})();

/** a toolbar command: view commands are handled here, the rest is the editor's @param {string} c */
function run(c) {
  const w = cv.clientWidth, h = cv.clientHeight;
  if (c === "zoom-in") after(ed.zoom(w / 2, h / 2, 1.25));
  else if (c === "zoom-out") after(ed.zoom(w / 2, h / 2, 0.8));
  else if (c === "fit") after(ed.fit(w, h));
  else if (c === "clear") newDrawing();
  else if (c === "pathway-label") after(ed.command("pathway-label:" + t("draw2.label.isomer")) | CHANGED);
  else if (c === "tp-table") after(ed.command("tp-table:" + JSON.stringify(Object.fromEntries(TABLE_COLUMNS.map(k => [k, t("draw2.table.col." + k)])))) | CHANGED);   // the headers in the words of the page; the columns are Rust's
  else after(ed.command(c) | CHANGED);
  if (c === "copy" || c === "cut") navigator.clipboard?.writeText(ed.clipboard("molfile")).catch(() => { });       // best effort: the editor keeps its own copy
}

// The system clipboard: plain text is a molfile (for other programs), our own type is the document (nothing lost between two pages of the editor).
const CLIP = NAMES.clip;
function clipboardEvents() {
  const here = () => document.activeElement === cv || document.activeElement === $("d2-text-input");
  const put = (/** @type {ClipboardEvent} */ e, /** @type {string} */ c) => {
    if (!here() || !e.clipboardData) return;
    // the characters of a text being edited are what is copied or cut, as plain text
    if (ed.text_editing()) {
      const chars = ed.text_selected();
      if (chars) { e.clipboardData.setData("text/plain", chars); e.preventDefault(); if (c === "cut") after(ed.text_cut() | CHANGED); }
      return;
    }
    const f = ed.command(c);
    if (!ed.clipboard(NAMES.slug)) return;
    e.clipboardData.setData("text/plain", ed.clipboard("molfile")); e.clipboardData.setData(CLIP, ed.clipboard(NAMES.slug));
    e.preventDefault(); after(f | CHANGED);
  };
  document.addEventListener("copy", e => put(e, "copy"));
  document.addEventListener("cut", e => put(e, "cut"));
  document.addEventListener("paste", e => {
    if (!here() || !e.clipboardData) return;
    if (ed.text_editing()) { const typed = e.clipboardData.getData("text/plain"); e.preventDefault(); if (typed) after(ed.text_input(typed) | CHANGED); return; }
    const own = [CLIP, ...NAMES.clipOld].map(k => /** @type {DataTransfer} */ (e.clipboardData).getData(k)).find(Boolean);
    const text = own || e.clipboardData.getData("text/plain");
    if (text) { e.preventDefault(); after(ed.paste(text) | CHANGED); }
  });
}

/** a flyout field that picks a tool with an argument: the element field (any symbol), the label field (an abbreviation or an R group,
 * with its list) and the text field (a line of text to place, or to set on an arrow); Enter or a choice picks the tool; the module
 * judges what is typed @param {string} kind */
function field(kind) {
  const box = document.createElement("label"), input = document.createElement("input"), out = [box];
  box.className = "field"; box.append(t(`draw2.tool.${kind}`) + " ", input);
  input.id = { atom: "d2-element", label: "d2-label", text: "d2-text-tool", rotate: "d2-rotate", scale: "d2-scale" }[kind] || ""; input.type = "text"; input.size = kind === "text" ? 12 : 7; input.autocomplete = "off"; input.spellcheck = false; input.maxLength = kind === "atom" ? 3 : 200;
  input.title = t(`draw2.tool.${kind}.title`); input.placeholder = t(`draw2.tool.${kind}.hint`);
  if (kind === "label") {
    const list = document.createElement("datalist");
    list.id = "d2-labels"; input.setAttribute("list", list.id);
    for (const name of ed.labels()) { const o = document.createElement("option"); o.value = name; list.append(o); }
    out.push(list);
  }
  const arrange = kind === "rotate" || kind === "scale";       // a command on the selection: the module says what it did, or why not
  const pick = () => {
    const v = kind === "text" ? input.value : input.value.trim();
    if (!v.trim()) return;
    if (after(ed.command(kind + ":" + v)) && !(arrange && JSON.parse(ed.state()).error)) { input.removeAttribute("aria-invalid"); if (!arrange) $("d2-live").textContent = t(`draw2.say.${kind}Tool`, { what: v }); open(input.closest(".fly")?.getAttribute("data-fly") || "", false); cv.focus({ preventScroll: true }); }
    // a refused entry stays to be corrected, marked as not valid and selected: it is never shown as if it were the tool
    else { input.setAttribute("aria-invalid", "true"); input.select(); $("d2-live").textContent = t(arrange ? JSON.parse(ed.state()).error || `error.draw2.${kind}` : `error.draw2.${kind}`); }
  };
  input.addEventListener("input", () => input.removeAttribute("aria-invalid"));
  if (!arrange) input.addEventListener("change", pick);      // (a typed angle is applied by Enter only: a turn is not idempotent)
  input.addEventListener("keydown", e => { if (e.key === "Enter") { e.preventDefault(); pick(); } else if (e.key === "Escape") cv.focus({ preventScroll: true }); });
  return out;
}

// bit 8: Alt (Option); bit 4: the eraser end or eraser button of a pen (button 5, buttons bit 32)
const mods = (/** @type {MouseEvent | KeyboardEvent} */ e) => (e.shiftKey ? 1 : 0) | (e.ctrlKey || e.metaKey ? 2 : 0) | (e.altKey ? 8 : 0) | (e.button === 2 || ("buttons" in e && e.buttons & 2) ? 16 : 0) | (e.button === 1 || ("buttons" in e && e.buttons & 4) ? 32 : 0) | ("buttons" in e && (e.buttons & 32 || e.button === 5) ? 4 : 0);
const kind = (/** @type {PointerEvent} */ e) => (e.pointerType === "pen" ? 1 : e.pointerType === "touch" ? 2 : 0);

/** the table of hover keys, as the module gives it: one row per key (the module returns keys and parameters, the texts are the page's) */
function hotkeyHelp() {
  const table = $("d2-hotkeys");
  table.replaceChildren(...JSON.parse(ed.hotkeys()).map((/** @type {any} */ h) => {
    const tr = document.createElement("tr"), k = document.createElement("kbd");
    k.textContent = (h.alt ? t("draw2.hot.alt") : "") + (h.shift ? t("draw2.hot.shift") : "") + h.key.toUpperCase();
    for (const [i, x] of [k, t("draw2.hot.target." + h.target + (h.target === "atom" && !h.focus ? "Hover" : "")), t("draw2.hot." + h.cmd, h)].entries()) {
      const td = document.createElement(i === 0 ? "th" : "td"); td.append(x); tr.append(td);
    }
    tr.dataset.testid = `d2-hot-${h.target}-${h.alt ? "alt-" : ""}${h.shift ? "shift-" : ""}${h.key}`;
    return tr;
  }));
}

/** the key as the layout names it, except a digit pressed with Shift or Alt and a letter pressed with Alt: the physical key (Shift+6 types ^ on one layout, Alt+6 or Alt+M a symbol on another) */
const keyName = (/** @type {KeyboardEvent} */ e) => {
  if (e.ctrlKey || e.metaKey) return e.key;
  if ((e.shiftKey || e.altKey) && /^Digit[0-9]$/.test(e.code)) return e.code.slice(5);
  return e.altKey && /^Key[A-Z]$/.test(e.code) ? e.code.slice(3).toLowerCase() : e.key;
};

function events() {
  hotkeyHelp();
  const at = (/** @type {PointerEvent | WheelEvent} */ e) => { const r = cv.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
  // every pointer goes to Rust with its id, its buttons and its time stamp: which finger is a palm, what two fingers do, what a long
  // press means, what the middle and the secondary button do (pan, menu) and what the barrel button of a pen does is decided there
  const send = (/** @type {number} */ phase, /** @type {PointerEvent} */ e) => { const [x, y] = at(e); return ed.pointer(phase, x, y, kind(e), mods(e), e.pointerId, e.timeStamp); };
  /** the flag MENU: the module asks for the context menu at the point of the event @param {number} f @param {PointerEvent} e */
  const ask = (f, e) => { if (f & MENU) { const [x, y] = at(e); menu.open(x, y, kind(e)); } };
  cv.addEventListener("pointerdown", e => {
    cv.focus();
    try { cv.setPointerCapture(e.pointerId); } catch { /* a pointer that is already gone cannot be captured: the event still counts */ }
    const f = send(0, e);
    after(f);
    if (f & HANDLED) e.preventDefault();                     // a button that is not the main one: no autoscroll, no selection
    ask(f, e);                                               // the barrel button of a pen asks at the press
  });
  cv.addEventListener("pointermove", e => { after(send(1, e)); });
  cv.addEventListener("pointerup", e => {
    const f = send(2, e);
    after(f | CHANGED);                                       // a release may have changed the selection alone
    ask(f, e);                                                // a finger or a pen held still, the secondary button released in place
  });
  cv.addEventListener("pointercancel", e => { after(send(3, e)); });       // taken away by the system: nothing is committed
  // the pointer is off the canvas: the module forgets what was under it; only the highlight can change, so only a repaint follows
  cv.addEventListener("pointerleave", e => { if (send(4, e) & REPAINT) paint(); });
  // no menu of the browser on the canvas or on our menu: the event is cancelled and nothing else is decided here
  cv.addEventListener("contextmenu", e => e.preventDefault());
  cv.addEventListener("wheel", e => { e.preventDefault(); const [x, y] = at(e); after(ed.zoom(x, y, e.deltaY < 0 ? 1.1 : 1 / 1.1)); }, { passive: false });
  // the text being edited has its own focus (a field that takes no look, for input methods and the keyboards of phones): its keys go to the module like the canvas's
  const key = (/** @type {KeyboardEvent} */ e) => {
    const f = ed.key(e.currentTarget === cv ? keyName(e) : e.key, mods(e), e.timeStamp);   // the field that takes the typed text keeps the character typed
    if (after(f ? f | CHANGED : 0) & HANDLED) e.preventDefault();
    if (f & MENU) menu.openAtAnchor();
    if (f & (ASK_LABEL | ASK_TEXT)) { open(f & ASK_LABEL ? "charges" : "text", true); const l = /** @type {HTMLInputElement} */ ($(f & ASK_LABEL ? "d2-label" : "d2-text-tool")); l.focus(); l.select(); }
  };
  cv.addEventListener("keydown", key);
  $("d2-text-input").addEventListener("keydown", key);
  cv.addEventListener("dblclick", e => { const [x, y] = at(e); after(ed.text_double(x, y) | CHANGED); });
  // the key that hides every palette also works from a palette button or a handle (the canvas forwards its own keys above); the
  // module decides what the key does, a text field keeps its own keys
  document.addEventListener("keydown", e => {
    const n = e.target;
    if (e.key !== "\\" || e.defaultPrevented || n === cv || e.ctrlKey || e.metaKey || e.altKey) return;
    if (n instanceof HTMLElement && (n.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(n.tagName))) return;
    if (after(ed.key(e.key, mods(e), e.timeStamp)) & HANDLED) e.preventDefault();
  });
  addEventListener("resize", () => { menu.close(); layout(); });
  // the theme changes softly (fade.js): the old canvas fades out over the new one while the colours of the page cross-fade in CSS
  const fade = themeFade(cv), recolour = () => { fade.change(); paint(); };
  beforeTheme = fade.before;
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", recolour);
  // a host page may set the theme on the root (data-theme="light|dark"): the canvas is painted again in its colours
  new MutationObserver(recolour).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
}

/** adds a structure text, or the bytes of a file, to the drawing and says how it went @param {string | Uint8Array} text */
function add(text) {
  const note = $("d2-note");
  try {
    ed.set_status_words(t("draw2.status.tentative"), t("draw2.status.notDetected"));   // the words of the page's language for a pathway model
    const info = JSON.parse(typeof text === "string" ? ed.add(text) : ed.add_bytes(text));
    note.textContent = info.notes.map((/** @type {[string, number]} */ [key, n]) => t(key, { n })).join(" ");
    after(ed.fit(cv.clientWidth, cv.clientHeight) | CHANGED);
  } catch (e) { note.textContent = I.err(JSON.parse(String(e))).message; }
}

/** one click on Save: the default format of the settings (`export.default`) @returns {boolean | Promise<boolean>} whether the file was written */
function saveDefault() {
  const what = JSON.parse(ed.export_settings()).default;
  return what === "png" ? savePng() : what === "pdf" ? savePdf() : save(what, ...FILES[what]);
}

/** downloads a text as a file; the module is told the drawing was saved @param {string} what @param {string} name @param {string} type @returns {boolean} whether it was written */
function save(what, name, type) {
  const note = $("d2-ex-note"); note.textContent = "";
  try {
    download(ed.save(what), name, type); after(ed.mark_saved(what));
    const lost = ed.maps_lost(what);   // the module says what the format cannot hold; nothing is dropped in silence
    // the TP table says what it left empty (cells with no engine, no adduct, no name...), each with its text
    const left = what.startsWith("tptable") ? JSON.parse(ed.save_notes()).map((/** @type {[string, number]} */ [key, n]) => t(key, { n })) : [];
    const dim = ed.colours_lost(what);
    if (dim) left.unshift(t("draw2.export.coloursLost", { n: dim }));
    const caps = ed.captions_lost(what);
    if (caps) left.unshift(t("draw2.export.captionsLost", { n: caps }));
    if (what === "svg") left.push(...JSON.parse(ed.cip_notes()).map((/** @type {[string, number]} */ [key, n]) => t(key, { n })));
    if (lost) left.unshift(t("draw2.export.mapsLost", { n: lost }));
    if (left.length) { note.textContent = left.join(" "); $("d2-live").textContent = note.textContent; } else open("saveas", false);
    return true;
  } catch (e) { note.textContent = I.err(JSON.parse(String(e))).message; return false; }
}

/** @param {BlobPart} data @param {string} name @param {string} type */
function download(data, name, type) {
  const a = document.createElement("a"), url = URL.createObjectURL(new Blob([data], { type }));
  a.href = url; a.download = name; document.body.append(a); a.click(); a.remove();
  URL.revokeObjectURL(url);
}

/** the PNG a plan asks for: its SVG drawn on a canvas of the size the module gives, on its paper colour @param {any} plan @returns {Promise<Blob>} */
async function drawPng(plan) {
  const img = new Image(), url = URL.createObjectURL(new Blob([plan.svg], { type: "image/svg+xml" }));
  await new Promise((ok, no) => { img.onload = ok; img.onerror = no; img.src = url; });
  const c = document.createElement("canvas"); c.width = plan.width; c.height = plan.height;
  const x = /** @type {CanvasRenderingContext2D} */ (c.getContext("2d"));
  x.fillStyle = plan.paper; x.fillRect(0, 0, c.width, c.height); x.drawImage(img, 0, 0, c.width, c.height);
  URL.revokeObjectURL(url);
  return /** @type {Blob} */ (await new Promise(ok => c.toBlob(ok, "image/png")));
}

/** downloads the PDF the module writes (bytes, not text) @returns {boolean} whether it was written */
function savePdf() {
  const note = $("d2-ex-note"); note.textContent = "";
  try { download(ed.save_pdf(), "drawing.pdf", "application/pdf"); after(ed.mark_saved("pdf")); open("saveas", false); return true; } catch (e) { note.textContent = I.err(JSON.parse(String(e))).message; return false; }
}

/** saves a PNG: the SVG the module writes is drawn on a canvas of the size the module asks for; the module finishes the file @returns {Promise<boolean>} whether it was written */
async function savePng() {
  const note = $("d2-ex-note"); note.textContent = "";
  try {
    const blob = await drawPng(JSON.parse(ed.png_plan()));
    download(ed.png_finish(new Uint8Array(await blob.arrayBuffer())), "drawing.png", "image/png"); after(ed.mark_saved("png")); open("saveas", false);
    return true;
  } catch (e) { note.textContent = I.err(JSON.parse(String(e))).message; return false; }
}

/** The unsaved-changes guard. The module says whether to ask (`unsaved_guard`) and what each answer does (`unsaved_choice`: `save`, `go`,
 * `stop`); this only shows the question and forwards the answer. `go(discard)` is the action that replaces the drawing; it is run
 * after a Save (the drawing is then clean) or after "Don't save" (with `discard` true), never after Cancel. @param {(discard: boolean) => void} go */
async function guarded(go) {
  if (unsavedOpen()) return;   // one question at a time: a second action asked for while it is open is refused
  if (ed.unsaved_guard() === "go") { go(false); return; }
  const answer = await unsavedDialog({ t, fallback: () => cv.focus({ preventScroll: true }) });
  const does = ed.unsaved_choice(answer);
  if (does === "stop") { $("d2-live").textContent = t("draw2.unsaved.cancelled"); return; }
  // Save writes the native document (the module names it): the only file that holds everything, so the only one that is a saved point
  if (does === "save") { const kind = ed.unsaved_format(); if (!save(kind, ...FILES[kind])) return; }   // a refused save keeps the drawing and says why in the export note
  go(does === "go");
}

/** a new drawing: the command `new` of the module, after the guard; the old drawing can be brought back with Undo */
function newDrawing() {
  return guarded(discard => { try { after(ed.new_drawing(discard) | CHANGED); } catch (e) { $("d2-live").textContent = I.err(JSON.parse(String(e))).message; } });
}

/** copies the selection as a PNG (the context menu): drawn as above, finished by the module with the selection inside, given to the clipboard */
async function copyPng() {
  const blob = await drawPng(JSON.parse(ed.context_png_plan()));
  const png = ed.context_png_finish(new Uint8Array(await blob.arrayBuffer()));
  await navigator.clipboard.write([new ClipboardItem({ "image/png": new Blob([png], { type: "image/png" }) })]);
}

/** the style: the presets and the fields the module's schema names; a choice changes the screen and the saved pictures, not the
 * document. The settings file the module writes for the style is kept in the browser (OPFS) and given back to the module on the
 * next visit; it can be saved as a file and a settings file can be opened. The module judges every value and every file. */
/** keeps the settings file the module writes (the style, the layout of the palettes, the export defaults) in the browser (OPFS),
 * half a second after the last change; without storage they last for this visit */
let keeping = 0;
function keep() {
  clearTimeout(keeping);
  keeping = setTimeout(async () => {
    try {
      const w = await (await (await navigator.storage.getDirectory()).getFileHandle(NAMES.settings, { create: true })).createWritable();
      await w.write(ed.style()); await w.close();
      document.documentElement.dataset.d2Style = String(Number(document.documentElement.dataset.d2Style || 0) + 1);
    } catch { /* no storage: the settings last for this visit */ }
  }, 500);
}

/** shows the adducts the module holds in the checkboxes of the style panel (set by `styles`) @type {() => void} */
let box_sync = () => {};
/** shows what the module holds in the Preferences panel (set by `preferences`) @type {() => void} */
let prefsSync = () => {};
/** shows what the module holds in the style panel (set by `styles`) @type {() => void} */
let restyle = () => {};

async function styles() {
  const sel = /** @type {HTMLSelectElement} */ ($("d2-style")), note = $("d2-style-note"), NAME = NAMES.settings;
  const schema = JSON.parse(ed.settings_schema()), box = $("d2-style-fields");
  /** @type {Record<string, HTMLInputElement | HTMLSelectElement>} */ const inputs = {};
  /** the settings that take a word (the schema's `choices`): their value is asked of the module, which knows the default @type {Record<string, true>} */ const words = {};
  for (const name of schema.presets) { const o = document.createElement("option"); o.value = name; o.textContent = t(`draw2.style.${name}`); sel.append(o); }
  /** shows the style the module holds: the preset it was made from and every value */
  const show = () => {
    const style = JSON.parse(ed.style()).style;
    sel.value = style.preset; if (sel.selectedIndex < 0) sel.selectedIndex = 0;
    for (const [key, input] of Object.entries(inputs)) { input.value = key in words ? ed.choice(key) : String(style[key]); input.removeAttribute("aria-invalid"); }
    box_sync(); prefsSync(); applyTheme(ed, beforeTheme);
  };
  /** one change asked of the module; a refusal is said in words, the field is marked and nothing changes */
  const ask = (/** @type {() => number} */ change, /** @type {string} */ said, /** @type {Element | null} */ field) => {
    try { after(change() | CHANGED); show(); note.textContent = said; $("d2-live").textContent = t("draw2.say.style", { what: sel.selectedOptions[0].textContent || "" }); keep(); }
    catch (e) { note.textContent = I.err(JSON.parse(String(e))).message; field?.setAttribute("aria-invalid", "true"); }
  };
  const row = (/** @type {string} */ key, /** @type {HTMLInputElement | HTMLSelectElement} */ input, /** @type {string} */ unit, /** @type {string} */ setting = `style.${key}`, /** @type {HTMLElement} */ into = box) => {
    const label = document.createElement("label"), name = document.createElement("span");
    label.className = "field"; name.textContent = t(`draw2.style.field.${key}`);
    input.id = `d2-style-${key}`; inputs[key] = input;
    input.addEventListener("change", () => ask(() => ed.set(`${setting}=${input.value}`), t("draw2.style.custom.note"), input));
    label.append(name, input, unit); into.append(label);
  };
  for (const f of schema.fields) {
    const input = document.createElement("input");
    input.type = "number"; input.min = String(f.min); input.max = String(f.max); input.step = "any"; input.inputMode = "decimal";
    row(f.key, input, t(`draw2.style.unit.${f.unit}`));
  }
  // the keys that take a word (the direction and the order of the pathway): the words and the default come from the schema
  for (const c of schema.choices) {
    const input = document.createElement("select");
    for (const v of c.values) { const o = document.createElement("option"); o.value = v; o.textContent = t(`draw2.style.choice.${c.key}.${v}`); input.append(o); }
    words[c.key] = true;
    row(c.key, input, "", c.key);
  }
  // what is drawn under each structure, and the adducts whose m/z is calculated (the words and the names come from the schema)
  const under = document.createElement("select");
  for (const v of schema.display.values) { const o = document.createElement("option"); o.value = v; o.textContent = t(`draw2.style.choice.display.values.${v}`); under.append(o); }
  words["display.values"] = true;
  const display = $("d2-style-display");
  row("display.values", under, "", "display.values", display);
  const adducts = document.createElement("fieldset"), legend = document.createElement("legend");
  adducts.id = "d2-style-adducts"; legend.textContent = t("draw2.style.field.display.adducts"); adducts.append(legend);
  for (const a of schema.display.adducts) {
    const label = document.createElement("label"), box = document.createElement("input");
    box.type = "checkbox"; box.value = a; box.dataset.adduct = a;
    box.addEventListener("change", () => ask(() => ed.set(`display.adducts=${[...adducts.querySelectorAll("input:checked")].map(b => /** @type {HTMLInputElement} */ (b).value).join(",")}`), t("draw2.style.custom.note"), adducts));
    label.append(box, " " + a); adducts.append(label);
  }
  box_sync = () => { const on = JSON.parse(ed.state()).values.adducts; for (const b of adducts.querySelectorAll("input")) /** @type {HTMLInputElement} */ (b).checked = on.includes(/** @type {HTMLInputElement} */ (b).value); };
  display.append(adducts);
  // the display words of the module (the diff lens): a choice like the two above, its words from the schema's `display`
  { const input = document.createElement("select");
    for (const v of schema.display.lens) { const o = document.createElement("option"); o.value = v; o.textContent = t(`draw2.style.choice.display.lens.${v}`); input.append(o); }
    words["display.lens"] = true;
    row("display.lens", input, "", "display.lens"); }
  const colour = document.createElement("select");
  for (const c of schema.colours) { const o = document.createElement("option"); o.value = c; o.textContent = t(`draw2.style.colour.${c}`); colour.append(o); }
  row("colour", colour, "");
  sel.addEventListener("change", () => ask(() => ed.set_style(sel.value), t(`draw2.style.${sel.value}.note`), null));
  $("d2-style-save").addEventListener("click", () => download(ed.style(), NAMES.settings, "application/json"));
  $("d2-style-open").addEventListener("click", () => $("d2-style-file").click());
  $("d2-style-file").addEventListener("change", async e => {
    const f = /** @type {HTMLInputElement} */ (e.target).files?.[0];
    if (f) { const text = await f.text(); ask(() => ed.set_style(text), t("draw2.style.opened.note"), null); }
    /** @type {HTMLInputElement} */ (e.target).value = "";
  });
  let stored = "";       // what the module dropped of the stored settings, in words
  for (const name of [NAME, ...NAMES.settingsOld]) {       // the file of the name in use, else one an earlier name wrote
    let text = "";
    try { text = await (await (await navigator.storage.getDirectory()).getFileHandle(name)).getFile().then(f => f.text()); } catch { continue; }       // nothing kept, or no storage
    try { const r = JSON.parse(ed.set_style_stored(text)); if ((r.notes || []).length) stored = r.notes.map((/** @type {string} */ n) => t(n)).join(" "); break; } catch { /* a file the module refuses */ }
  }
  restyle = show;
  show();
  note.textContent = stored || t(`draw2.style.${sel.value}.note`);
}

/** the Preferences panel (prefs.js), a flyout of the File palette: its rows come from the module's schema; a change is one `set` (or a reset of a group)
 * asked of the module, then the screen, the style panel and the stored settings follow */
function preferences() {
  const note = () => $("d2-prefs-note");
  prefsSync = buildPrefs($("d2-fly-prefs"), { ed, t, close: () => { open("prefs", false); /** @type {HTMLElement} */ (document.querySelector('[data-testid="d2-prefs"]')).focus(); },
    change: (/** @type {() => number} */ fn, /** @type {string} */ said, /** @type {Element | null} */ field) => {
      try { after(fn() | CHANGED); prefsSync(); applyTheme(ed, beforeTheme); restyle(); keep(); note().textContent = said; $("d2-live").textContent = said; }
      catch (e) { note().textContent = I.err(JSON.parse(String(e))).message; field?.setAttribute("aria-invalid", "true"); }
    } });
  prefsSync(); applyTheme(ed, beforeTheme);
}

function panels() {
  $("d2-std-list").addEventListener("click", e => {
    const b = /** @type {HTMLElement} */ (e.target).closest("button");
    if (!b) return;
    after(ed.select_check(b.dataset.key || "")); refresh();
    $("d2-live").textContent = t("draw2.std.selected", { n: JSON.parse(ed.state()).selected });
  });
  $("d2-add").addEventListener("click", () => add(/** @type {HTMLTextAreaElement} */ ($("d2-text")).value));
  $("d2-open").addEventListener("click", () => $("d2-file").click());
  $("d2-file").addEventListener("change", async e => { const f = /** @type {HTMLInputElement} */ (e.target).files?.[0]; if (f) add(new Uint8Array(await f.arrayBuffer())); });
  for (const [id, what] of [["molfile", "molfile"], ["v3000", "molfile-v3000"], ["sdf", "sdf"], ["smiles", "smiles"], ["ket", "ket"], ["cdxml", "cdxml"], ["cml", "cml"], ["rxn", "rxn"], ["trasf", "trasf"], ["tptable", "tptable"], ["tptable-csv", "tptable-csv"], ["svg", "svg"], ["doc", NAMES.slug]])
    $(`d2-ex-${id}`).addEventListener("click", () => save(what, ...FILES[what]));
  $("d2-ex-png").addEventListener("click", savePng);
  $("d2-ex-pdf").addEventListener("click", savePdf);
}

I.apply(document);
document.title = t("draw2.name");
try {
  ed = await load();
  /** @type {any} */ (window)[NAMES.global] = ed;
  build({ ed, t, run, field, focusCanvas: () => cv.focus({ preventScroll: true }), saveDefault, keep, area: place, say: (/** @type {string} */ s) => { $("d2-live").textContent = s; } });
  mapField(); colourField(); propsField(); $("d2-props").addEventListener("toggle", () => propsState(JSON.parse(ed.state()))); proposalEvents(); stepEvents(); historyEvents(); feedbackBoxes({ ed, t, focusCanvas: () => cv.focus({ preventScroll: true }), menu: (show) => open("prefs", show) });
  menu = contextMenu({ ed, t, cv, after, saveDefault, copyPng, say: (/** @type {string} */ s) => { $("d2-live").textContent = s; },
    pick: (/** @type {string} */ palette, /** @type {string} */ id) => { open(palette, true); const l = /** @type {HTMLInputElement} */ ($(id)); l.focus(); l.select(); } });
  events(); clipboardEvents(); panels(); await styles(); preferences(); layout(); refresh();
  document.addEventListener("visibilitychange", () => { if (document.hidden) autosave.flush(); });
  // closing or reloading the tab with unsaved work: the browser's own prompt, only when the module says there is something to lose
  window.addEventListener("beforeunload", e => { if (ed.unsaved_guard() === "ask") { e.preventDefault(); e.returnValue = ""; } });
  await autosave.offer();
  document.documentElement.dataset.d2Ready = "1";
} catch (e) {
  $("d2-status").textContent = t("draw2.unavailable");
  document.documentElement.dataset.d2Ready = "0";
}

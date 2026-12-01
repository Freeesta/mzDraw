# `scale:<f>`: scale the selection by a factor (the follow-up of arch-cd-15), built

(`crates/mzdraw/src/arrange.rs` `Cmd::Scale`; the page: the field "Scale by" of the Arrange flyout, `web/palettes.js`, `web/mzdraw.js`, the texts. `docs/built/arch-cd-15-align-distribute.md` left it out until `atoms.xy` was an operation, which it is since arch-std-15.)

**Command.** `scale:<f>` joins `align`, `distribute`, `rotate` and `nudge`: in a replay request `"commands":["scale:1.5"]`, or `{"command":"scale:0.5","args":{"atoms":[1,2,3]}}`; on the page the field "Scale by" (a factor, Enter), which acts on the selection, or on everything when nothing is selected.

- Acts on exactly the atoms named, as `rotate` does, about the centre of their box: each atom goes to the centre plus `f` times its distance from it, rounded to the 4 decimals of the document. The centre of the box stays where it is.
- One operation, `atoms.xy`, with the atoms whose place changes (no new operation); one undo step; the arrows anchored to a structure that changes follow it (`following`), and the stereo guard speaks as after any geometry step (a scale of a whole structure changes no configuration; a scale of a part may).
- `f` is a number from 0.01 to 100. Zero, a negative number, a word, a number out of that range or one that is not finite is `error.draw2.arrangeScale`, and nothing changes.
- A factor of 1, or atoms that stand on one point (one atom alone), changes nothing, adds no undo step and says so (`draw2.say.arrangedSame`). Only objects named is `error.draw2.arrangeAtoms` (a text, a plus sign and a free arrow are not scaled and never move); an empty drawing is `error.draw2.arrangeNone`; an atom that is not there `error.draw2.noAtom`; a scale that would put an atom out of the range of coordinates refuses the step whole (`error.draw2.coordinate`).
- Deterministic: the ids given are sorted and each kept once, so the order or the repeats of the names change nothing.
- CLI route (rule 15): the command of the replay request above; its result is `atoms.xy`, which the pinned engine of mzLab reads too (pin bump 5), so the log of a scale replays there.

**Changed expectations, wanted.** `tests/arrange.rs` and the recorded refusal of `tests/data/log/arrange.json` said that `scale:2` is no command (true while it waited for `atoms.xy`): they now say it is one, and keep an unknown command of that shape (`stretch:2`, `scale` without a factor) refused as before.

**Tests.** `crates/mzdraw/tests/arrange_scale.rs`: everything scaled by 2 about the centre of its box (every distance doubled, every bond two bond lengths), one `atoms.xy`, one exact undo and redo, the log replaying, half as large again back to one bond length; only the named structure scaled, the other exactly in place, the SMILES of a chiral structure kept, the order of the names without effect, the page's selection giving the same bytes and log; a factor of 1 and one atom alone adding no step; eight texts that are no factor; objects alone, an empty drawing, an unknown atom, a place out of range, a text that never moves; the request route giving the editor's bytes, a dry run writing nothing. Golden `tests/data/log/arrange.json`: two cases and two refusals appended, wasm == native in `tests/parity.mjs`. e2e: two steps (keyboard and mouse: the factor typed in the field, the live line, the refusal in words of three bad factors, undo; tablet: a pen tap and a finger tap on the field). Screenshots at deviceScaleFactor 2: `docs/shots/arrange-scale.png` (the field with a factor typed), `arrange-scale-after.png` (the drawing scaled, fitted to the view), `arrange-scale-touch.png` (the field on a tablet); written by the e2e steps.

**Not built.**
- A scale along one axis only, a scale to a given bond length ("make the bonds one bond length": the command `clean` lays a structure out again instead), handles to scale by dragging.
- Objects are not scaled: an arrow that is not anchored keeps its ends, a text its place and size.
- The centre is the centre of the box of the atoms named; a scale about another point (a chosen atom, the centre of the view) is not offered.

# `scale:x:<f>` and `scale:y:<f>`: a scale along one axis, built

(`crates/mzdraw/src/arrange.rs` `Cmd::Scale(fx, fy)`; the page: the same field "Scale by" of the Arrange flyout, which now reads `x:2` or `y:0.5` as well as a plain factor; the texts only, no new JavaScript. Follow-up of `docs/built/arrange-scale.md`, which listed it under "Not built".)

**Command.** `scale:x:<f>` scales along x only, `scale:y:<f>` along y only; `scale:<f>` is unchanged and scales both. In a replay request `"commands":["scale:x:2"]` or `{"command":"scale:y:0.5","args":{"atoms":[1,2,3]}}`; on the page the field takes `x:2` (Enter).

- Everything else is as for `scale:<f>`: the atoms named (or the whole drawing), the centre of their box, the free points of the objects, anchored arrows routed again, one `atoms.xy`, one undo step, exact undo, the stereo guard, the same factor range (0.01 to 100), the same refusals.
- The other axis is not touched: a coordinate on it stays exactly as it was. Bonds that are not parallel to the axis change length and angle (that is what the command is for); nothing lays the structure out again.
- A factor of 1 on the axis, or atoms that stand on one point, change nothing, add no undo step and say so (`draw2.say.arrangedSame`).
- A word before the factor that is not `x` or `y` (`z:2`, `X:2`), a missing factor (`x:`) or a factor out of range is `error.draw2.arrangeScale`, and nothing changes.
- CLI route (rule 15): the command of the replay request; the result is `atoms.xy` (and the object operations), which the pinned engine of mzLab reads as it reads those of `scale:<f>`.

**Tests.** `crates/mzdraw/tests/arrange_scale.rs`: two tests added (one axis scaled about the centre of the box with the other coordinate exact, one `atoms.xy`, one exact undo and redo, the log replaying; a factor of 1 adding no step; `x:` then `y:` with the same factor equal to the uniform scale; seven refusals; the free objects of a scheme scaled along x only). Golden `tests/data/log/arrange.json`: two cases (`scale:x:2` on the whole drawing, `scale:y:0.5` on the named atoms) and five refusals appended, and the schema row of `scale:<f>` (`tests/data/log/edit-schema.json`, `docs/mzdraw.md`) says the axis form; all re-blessed by the command, nothing recorded before changed. wasm == native in `tests/parity.mjs`. e2e: the step of the scale field gains the keyboard `x:2` (the bytes of the golden case, one undo step) and two more refusals (`z:2`, `x:`); the tablet step gains a finger tap with `x:2`. Screenshot at deviceScaleFactor 2: `docs/shots/arrange-scale-axis.png` (the field with `x:2` typed).

**Not built.**
- A mirror (a negative factor): a separate slice, because a flip turns wedges over.
- A scale to a given bond length, handles to scale by dragging, a scale about another point (as in `arrange-scale.md`).
- A scale along a direction that is not x or y (a structure turned first with `rotate` can be scaled and turned back).

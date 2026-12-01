# arch-std-20, closing check: what a CXSMILES tail holds and is not read is said, built

(`crates/mzdraw/src/io.rs` `cx_unread`, `Imported::cx_radicals`, `Imported::cx_fields`; the texts `draw2.import.cxRadicals`, `draw2.import.cxFields`.)

**The check.** The prompt `docs/prompts/arch-std-20-enhanced-stereo-cxsmiles.md` was compared with what `main` holds:

| Item of the prompt | State |
|---|---|
| Read `a:`, `&n:`, `on:` into `stg` | built (`docs/built/enhanced-stereo-groups.md`) |
| Write them on SMILES output | built there: the tail `\|a:..,&1:..,o1:..\|` of `formats::stg_tail`, a number being the rank of the group in its kind |
| List them as lost where a format cannot hold them | built there: the loss row `atom.stereoGroup` |
| Tests: each kind, the loss, a replay importing a CXSMILES, e2e by keyboard and touch with the labels | built there (`tests/stereo_groups.rs`, `tests/data/log/stereo-groups.json`, the e2e step "enhanced-stereo groups") |
| `docs/mzdraw-formats.md`, the SMILES/CXSMILES row | was stale (it said the tail is not written and the positions are placeholders): made true here |
| `"out":"cxsmiles"` with the coordinates | not built: `mzlab-mol` at the pin has no CXSMILES writer (its `cxsmiles.rs` reads the groups only), and the prompt keeps a writer of our own out |

**The gap the check found, closed here.** Every field of a tail other than the stereo groups was dropped on import without a word: `CC |^1:0|` was read as ethane and nothing was said. Now the import says it (rule: a loss is always reported):

- `draw2.import.cxRadicals`, n = the atoms the tail marks as radicals (`^1:0,2` is two; every `^n:` field counted). They are drawn without that radical.
- `draw2.import.cxFields`, n = the other fields not read: the coordinates block `(x,y,z;...)`, the labels `$...$` (and `$_AV:...$`), and any field with a head (`c:`, `t:`, `m:` and the like), one each.
- The stereo groups are read and are not counted; a tail of groups alone says nothing. A name after the SMILES (no `|`) is no tail. The tail of a reaction line keeps its own note (`draw2.import.reactionTail`), unchanged.
- The fields are told apart without reading them: commas split the tail outside the brackets of the coordinates and the dollars of the labels; a piece that opens no field goes on with the list before it.
- CLI route (rule 15): the items are in `imported` of `draw-result/1` (`{"key":"draw2.import.cxRadicals","n":1}`) for a request with `"report":true`, the same bytes native and wasm; on the page they are lines of the note under the field Add a structure.

No operation, no document field, no output changes: nothing else moves, and no golden output of another area changed.

**Tests.** Unit, `io.rs`: `what_a_cxsmiles_tail_holds_and_is_not_read_is_counted` (groups alone, no tail, a name with commas and a colon, radicals over fields, coordinates and labels with commas and colons inside, all together, the notes of an import). Golden `tests/data/log/cxsmiles-tail.json` (five results: radicals, coordinates and labels, groups kept with the rest said, groups alone, a SMILES file of three lines), wasm == native in `tests/parity.mjs`. e2e: one step (keyboard, touch, pen: the note with the counts of the command, the SMILES written equal to the golden, a tail of groups alone silent). Screenshot at deviceScaleFactor 2: `docs/shots/arch-std-20-cxsmiles-tail.png` (written by the e2e step).

**Not built.**
- Reading the radicals, the coordinates or the labels of a tail: the reader of the tail is `mzlab-mol`'s, which reads the groups only; reading more belongs there. Here they are said, not kept.
- `"out":"cxsmiles"` (a tail with coordinates): needs a CXSMILES writer in `mzlab-mol`; reported to the coordinator as a request for mzLab.
- The count by kind of the other fields (coordinates apart from labels): one number for all of them.

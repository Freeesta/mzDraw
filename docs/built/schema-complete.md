# `"out":"schema"` lists every command and every setting (audit follow-up 3)

The audit found that the schema omitted accepted commands (`move`, `rotate`, `flip`, `scheme:row`, `grid`, `scheme:orient`, `lonepairs`, `align:*`, `distribute:*`, `rotate:<deg>`, `nudge`, `redo:N`, `jump:N`) and listed the `set` keys only in part (no `style.*`, no `export.*`, no `layout.*`, no numbers). Re-checked: true. The table now adds 14 rows of the section `command` (the 13 named, and `scale:<f>`, which `arrange` gained meanwhile, and `tp:table` and `clean`, which main added to the old list: they are in `commands::TABLE` too; the ones with a long hand-written row keep it) and 30 of the section `set`.

**Commands.** `commands::TABLE` is now the one table: name as the schema writes it, an example that must be accepted, the test of a written name, `args` and a sentence. `commands::known` (the gate of `check` and `run`) is `TABLE.iter().any(matches)`, so a command that runs is a row and a row is a command. The long hand-written rows of `schema::REQUEST` (`pathway:*`, `tp:*`, `new`, `open`, `save`, `group:<name>`, `undo:N`) keep their place and text; the rows of the table that have none are generated after them.

**Settings.** The rows of the section `set` come from `prefs::all()` (the table the Preferences panel and `Editor::reset_commands` are built from: the words, the numbers of `settings::FIELDS` with unit and bounds, the adducts) plus `schema::EXTRA_SETS` (`style.carbon_labels`, `style.hydrogens`, `style.hash_style`, `layout`, `layout.preset`, `layout.snap`, `layout.reset`, `layout.heads.<group>`); a setting that already has a hand-written row keeps it. `schema::request_rows` merges them; `schema::json` writes the merge.

**Tests** (`crates/mzdraw/src/schema.rs`): every entry of `TABLE` is known by its example and is a row, no row is a command that does not exist, the 13 names of the audit are listed, names that are no command stay unknown; every setting of `prefs::all()` and of `EXTRA_SETS` is a row and every row that names one setting is accepted by `Editor::set` with a value it can have. Goldens re-blessed: `tests/data/log/edit-schema.json` (45 rows added, and exactly one row rewritten: `expect` `lossless` now names `pdf`) and the section "Edit language" of `docs/mzdraw.md`.

Not drawn from one table: the arms of `Editor::set` and of `Style::set_display` are code, not data. The reverse direction (a key `set` takes that no table lists) is held by the probe above for what is listed, not proved for what is not.

## `loss:pdf` answers

`out: loss:pdf` and `expect: [{"lossless":"pdf"}]` were refused (`error.draw2.request`, `error.draw2.expect`) while `svg` answered. A PDF written by the editor embeds the document as a file, as an SVG does, so it carries what the SVG carries: `loss::ALIASES` maps `pdf` to the column of `svg` (`loss::is_format`, `loss::carry`), and `loss/1` says `"target":"pdf"` with no items. The refused cases of `tests/data/log/loss.json` and the test `an_unknown_format_and_a_refusing_writer_are_errors` now use `png` (still no column) and the golden has a `pdf` case. `png` stays refused: PNG export from the CLI is gated, not built here.

A head added to `arrange::HEADS` with no row in `commands::TABLE` fails a test (`scale:` did, when main added it while this was open).

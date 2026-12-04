# History of a replay: the start is named, and the first operation keeps its name (QA, CLI bug hunt)

**The bug.** In a request, the step made by the start (`import`, `import_base64`) was not offered a name before the log ran. The naming looks at every step not named yet, so the first operation of the log shared its naming with the start: with `{"import":"CCO","log":[{"op":"atom.set",...}],"out":"history"}` both steps were the plain `draw2.history.step` (the operation lost its name `atom.set`), and an operation that changed nothing (a chain drawn over atoms that are there) gave its name to the step of the import. The page was not affected: its bridge names the steps after every action.

**The fix.** `replay::replay_carrying` calls `Editor::name_steps` after each start, as the page does after an import: that step reads `draw2.say.imported` with the number of atoms, the words of the live line. Each operation then names only its own step. No operation, no document and no other output changes.

**Tests.** `crates/mzdraw/tests/history.rs` (`the_import_of_a_request_is_named_and_leaves_the_names_of_the_log_alone`; it failed before the fix). Golden parity wasm == native: one new case in the section `histories` of `tests/data/log/history.json`, blessed by command (additive: no recorded output changed).

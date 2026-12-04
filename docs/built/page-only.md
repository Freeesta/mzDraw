# The page and the request route: what each call of the bridge reaches (audit follow-up 5)

Rule 15: a feature without a CLI route and a test that replays it natively is incomplete. This note goes through every call of the bridge (`crates/mzdraw-wasm/src/lib.rs`, 90 `#[wasm_bindgen]` functions) and says how a request reaches it, proved by a test where the route is not a field of its own. A guard test (`crates/mzdraw-wasm/tests/page_only_doc.rs`) fails when a call of the bridge is not named in this file, so a new call must be classified here.

Routes: **field** (a request field, a `commands` item, an `out`), **ops** (the page emits operations of `draw_edit/1`; the call is the editor's way to write them), **events** (`events` and `keys`: the same pointer and key protocol the page forwards), **page-only** (see the reason).

## Built in this slice: `view`

`zoom`, `pan` and `fit` had no route: the wheel and the buttons are DOM events and no key does them. A request field `view` now carries them, `"view":[{"zoom":[x,y,factor]},{"pan":[dx,dy]},{"fit":[w,h]}]`, run in order after `canvas` and before `paste` and `events`. The value for an agent: the view decides which pixel an event or a paste means, so a recorded page session that was zoomed could not be replayed without it. A step that is none is `error.draw2.request`. Tests: `crates/mzdraw/tests/page_only.rs` (a context target and an erase click move with a pan, a zoom and a fit; bad steps), golden `tests/data/log/view.json` (four cases, wasm == native), schema row `view`.

## The calls

| call | route | note |
|---|---|---|
| `replay`, `replay_glue` | the door itself | |
| `pointer`, `key` | events | `["pointer",phase,id,x,y,kind,mods,t]`, `["key",key,mods,t]` |
| `command` | events, commands | `undo` / `redo`: keys Ctrl+Z and Ctrl+Y (test), commands `undo:N`, `redo:N`; `all` and `delete`: Ctrl+A and Delete (test); `clear`: command `new`; `copy`, `cut`: the system clipboard, page-only; `paste`: field `paste` |
| `history` | field | `out: history` |
| `clipboard`, `context_copy_as` | page-only | they hand text to the system clipboard; the same text is `out` of the selection's format (`mzdraw`, `molfile`, `smiles`, `svg`) |
| `paste`, `add`, `add_bytes`, `open`, `open_drawing`, `new_drawing`, `set_status_words` | field | `paste`, `import`, `import_base64`, commands `open` and `new`; the words of a tentative node are the `words` of `pathway:build` |
| `canvas` | field | `canvas` |
| `zoom`, `pan`, `fit` | field | `view` (this slice) |
| `wheel`, `view_command`, `page` | field | the steps `{"wheel":[x,y,delta]}` and `{"command":[NAME]}` of `view` (slice js-5c: the module chooses the factors and the centre); `out` `page` answers `page/1` |
| `typed` | page-only | the reading of a typed entry (blanks around it, blanks alone) before the tool or the command it asks for: a request has no typing; the rule is `page::typed_value`, tested natively (`crates/mzdraw/tests/page.rs`); what the entry then does is the tool (a key of `events`, or the operations it draws) or the commands `rotate` and `scale` |
| `global_key` | field | the chords it answers for are `global_keys` of `out` `page` (a view of the shortcut table, command `palettes.hide`); the key itself goes through `events` or `keys` like any key |
| `save`, `save_pdf` | field | `out`, `out: pdf` |
| `save_notes`, `cip_notes`, `maps_lost`, `colours_lost`, `captions_lost` | field | the `lost` list of `draw-result/1`, `out: loss:FORMAT` |
| `png_plan`, `png_finish`, `context_png_plan`, `context_png_finish` | page-only | a PNG is rasterised by the browser; PNG from the CLI is gated and not built here |
| `styles`, `set_style`, `set_style_stored`, `style` | field | `style`, `out: settings` |
| `set`, `get`, `reset_group`, `choice`, `export_settings`, `theme_attr`, `settings_schema`, `shortcuts` | field | `set`, `out: settings`, `out: shortcuts` (the commands and the chords that reach them now), the `set` rows of `out: schema` (every setting, with its words, bounds and default) |
| `props`, `copy_values`, `toggle_line`, `set_lines` | field, ops | `props` (also with `text`), op `atom.cap` |
| `set_colour`, `set_map`, `set_data`, `annotate`, `text_style` | ops | `colour`, `atom.set`, `atom.data`, `atom.ann`, `obj.set` with `runs` |
| `colour_palette`, `labels`, `hotkeys`, `ann_schema`, `ann_levels` | page-only | static lists the page paints (picker, label tool, help, the fields of an annotation). `ann_schema` and `ann_levels` have value for an agent that annotates (the scales and levels `atom.ann` accepts): not built here, a candidate for an `out` of its own |
| `version`, `name`, `about` | page-only | the About box; `brand.toml` and the package say the same |
| `feedback` | field | `feedback` |
| `propose`, `proposal` | field | `propose`, `accept` |
| `tooltip` | field | `out: tooltip` with `args` `{"text"}` (the tooltip of a button with the keys the settings moved) |
| `context_menu` | field | `out: context:<x>,<y>` |
| `context_run`, `context_valid`, `context_anchor`, `context_close`, `context_ask` | page-only | the menu is a page of shortcuts; each item is one operation or editor command, which has its own route (the table above), and the anchor and the validity depend on the pixel layout (`out: context-state:<w>,<h>` reports them) |
| `context_place` | field | where the menu stands in the window, beside the point and never over it (`context::place`): `out: context-place:<x>,<y>,<off>,<w>,<h>,<win w>,<win h>` answers the same `[left, top, max height]` |
| `select_check` | page-only | selects what a finding is about; the findings and their ids are `out: std` |
| `step_field`, `step_text`, `step_pick`, `step_derive`, `step_close` | field | the step field lists the sites of a step and its Derive button runs `tp:derive`: `out: sites` and `out: steps` list them, the command `tp:derive` with `step` and `site` runs it (test; goldens `tests/data/log/step-field.json`). The typed filter and the row picked are page-only |
| `text_edit`, `text_input`, `text_editing`, `text_selected`, `text_cut` | events | Ctrl+A, Enter, the characters, Escape edit a text in place (test); the clipboard half (`text_selected`, `text_cut`) is page-only |
| `text_double` | page-only | the double click is a DOM `dblclick`, which the pointer protocol does not carry; Enter on a selected text reaches the same editing (test) |
| `palettes`, `palette`, `pressed_groups` | field | what stays of the layout is a setting: `set` `layout.preset`, `layout.snap`, `layout.heads.<group>`, `layout=<json>`, read with `out: settings` (test). The measuring of the palettes in a viewport and their dragging need the sizes the DOM measured, so page-only |
| `scene`, `strings`, `state` | page-only | the display list and the panel state the page paints; the picture is `out: svg`, the outline `out: digest`, the checks `out: std` |
| `unsaved_guard`, `unsaved_choice`, `mark_saved`, `unsaved_format` | field | `dirty` of `draw-result/1`, the command `save`; the question "Save changes?" is page-only |
| `save_plan`, `save_plans`, `export_notes` | field | `out` `save-plans` answers the same plans (`save-plans/1`: format, how, file name, media type, the default of one click, the clipboard text); what an export leaves out is `lost` of `draw-result/1`; handing the file to the browser is page-only |
| `buttons` | field | `out` `buttons` answers the same document (`buttons/1`: what the command palettes hold, the buttons pressed and disabled now); golden `tests/data/log/buttons.json` |
| `saved_summary` | page-only | what an autosaved document holds, asked once at start by the page |

## Not done

PNG from the CLI (gated); an `out` for the annotation scales (`ann_schema`, `ann_levels`); the double click.

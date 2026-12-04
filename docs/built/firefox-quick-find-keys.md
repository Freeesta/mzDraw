# The quick find keys of Firefox are kept from the browser on the drawing (bug fix)

Found by the Firefox check of the page (Firefox, headed, on a runner).

## The fault
With the keyboard focus on the drawing, `'` or `/` did nothing in the editor, so the page let the key through. Firefox takes the two keys for its quick find: its bar opens and has the keyboard. Seen in Firefox: after `'` the focus is no longer on the canvas. Every key typed next (a tool key, a hover key, Delete) goes to the find field and not to the drawing, until the person presses Escape and clicks the drawing again. On an Italian keyboard `'` is the key beside `0`, a neighbour of the digit keys the hover keys use. Other browsers have no such keys, so nothing showed there.

## What is built
- **The rule, in Rust**: `shortcuts::browser_find_key(key, mods)` names the two keys (not with Ctrl or Alt). The bridge function `key` adds `HANDLED` to its answer for such a key when it comes from the drawing (the press carries a `code`; a field sends none), and the page cancels a handled key as it always did. No line of the page changed.
- A field keeps the two characters: the text tool, the element and label fields, the step field and a text being edited send no code, and what is typed there is text.

## Tests
- Unit: `key_name_tests::the_quick_find_keys_of_a_browser_are_kept_from_it_on_the_drawing` (core), `tests::a_quick_find_key_is_handled_on_the_drawing_and_left_alone_in_a_field` (bridge).
- e2e (Chromium): one step added, by keyboard: `'` and `/` on the drawing are cancelled and change nothing, `?` is not; typed in the text field of the text tool they are text.
- Golden parity: no case. The two keys change no document and no command log (they did nothing before and do nothing now); what changed is one flag of the bridge that tells the page to cancel the browser's own action, which has no native twin.

## Not built
- The setting of Firefox "search for text when you start typing" (off by default) makes every printable key a find key. A key the drawing has no use for still reaches the browser then.

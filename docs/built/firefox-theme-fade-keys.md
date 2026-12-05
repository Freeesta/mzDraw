# The soft change of theme also fades the page when the theme is chosen with the keyboard in Firefox (bug fix)

Found by the Firefox check of the page: the e2e step "theme fade by keyboard" run in Firefox (headed, on a runner).

## The fault
`web/fade.js` put the class `d2-fading` (which carries the transitions of `mzdraw.css`) on the root in `change`, which runs after the theme attribute is already on the root, and counted on the browser not having computed the new colours yet. In Firefox, with the theme chosen by the arrow keys in the list of the preferences, the new colours were computed first: the samples of the step show the page at the colour of the new theme from the first millisecond, while the old canvas faded over 300 ms as it should. The page jumped and the drawing faded. With the mouse and with a finger the order was the other one and the fade was whole; Chromium was whole in the three ways.

## What is built
- `themeFade(...).before`, which the page calls just before it puts a new theme on the root (it copies the canvas there), now also puts `d2-fading` on the root. The transitions are in force while the root still has the old theme, so the change starts them whenever the browser computes the new colours.
- With no change of theme after `before`, the class comes off after a second, with the copy (as the copy already did). A person who asked for less motion gets no class, as before.
- `change` is as it was for a theme the host or the system set (it has no `before`): it still puts the class on itself.
- Interface only: no decision moved, nothing in Rust, no command, so no CLI route and no golden case.

## Tests
- The existing e2e steps of the fade (by mouse, by keyboard, by a finger, reduced motion) are unchanged and pass in Chromium.
- In Firefox, on a runner, the unchanged step "theme fade by keyboard" failed before this change and passes with it. Firefox is not part of the CI of the repository, so that run is not repeated by a PR check.

## Not built
- A CI job that runs the e2e file in Firefox (most pen and touch steps drive Chromium's own input protocol).

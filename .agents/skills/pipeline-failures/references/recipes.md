# CI failure recipes

One entry per cause, ordered by the first time this repository met it. Search by the symptom: the heading is the exact line or step name from the failing job.

## Contents

- [`.rumdl.toml was edited by hand since the last render`](#rumdltoml-was-edited-by-hand-since-the-last-render)
- [`left: N, right: 0` from pin_update_chain](#left-n-right-0-from-pin_update_chain)

## `.rumdl.toml was edited by hand since the last render`

- **Where:** `Scaffold check`, step "Check that the scaffold files match the render"; also the `Test` step of `Build, test, lint`, which renders and diffs.
- **Error:** `drift in 1 of 39 owned file(s):` / `.rumdl.toml: different`, or `refused 1 file(s), nothing was written: .rumdl.toml: was edited by hand since the last render (use --force to overwrite)`.
- **Cause:** `.rumdl.toml` is rendered from `pkl/Builtins/rumdl/`. Editing the file directly changes a file the scaffold owns, so `check` reports drift and the pin-update test's re-render refuses to overwrite it.
- **Fix:** change the template `pkl/Builtins/rumdl/assets/rumdl.toml.j2` (or the builtin's context) and render, or make the Markdown the linter complains about lint-clean instead of excluding it. A change that alters what every repository renders also needs the frozen baseline refreshed in the same commit.
- **Verify:** `cargo run -q -p scaffold-cli --locked -- check scaffold.pkl --allow-local-package pkl` reports no drift; `mise x -- cargo test -p scaffold-package-tests --test pin_update_chain` passes.
- **Seen:** 04-12-2026, #213.

## `left: N, right: 0` from pin_update_chain

- **Where:** `Build, test, lint`, `Test` step, `-p scaffold-package-tests --test pin_update_chain`.
- **Error:** `a_pin_update_goes_through_the_scripts_and_gives_back_exactly_the_files_of_main` fails with `left: 3` and `right: 0`, after the same run prints `refused 1 file(s), nothing was written`.
- **Cause:** the same hand edit as above. The test runs a pin update, which renders every owned file; a rendered file whose disk copy differs from the render is refused, so the "changed files" count is not zero and the equality against `main` fails. The `refused` line above the assertion is the real error; the count is its symptom.
- **Fix:** revert the hand edit and change the builtin, as in the recipe above. Do not weaken the assertion: it is what makes a pin update provably touch only pins.
- **Verify:** rerun the same test; it passes with `right: 0` and no `refused` line.
- **Seen:** 04-12-2026, #213.

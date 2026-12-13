# CI scripts

A `run:` block in a workflow holds at most 15 lines of code, blank and comment lines not counted. Longer logic goes in a Shell script under `.github/scripts/`, and the step calls it. A block that must stay long opts out with a `# inline-ok: <reason>` line inside it. `.github/scripts/check-inline-scripts.sh` enforces this.

Every script under `.github/scripts/` has a bats test file, `tests/shell/<script-name>.bats`, with at least its success path and its main failure path; add it in the same commit as the script. `mise run test:shell` runs the suite, and the `Shell tests` required check runs it in CI. [tests/shell/README.md](../../tests/shell/README.md) says how to write one.

The scripts also run under the **bash 3.2 that macOS ships**, because the suite invokes them with `/bin/bash` on a developer's machine while CI has bash 5. Avoid what 3.2 lacks: no `mapfile` or `readarray` (read into the array with a `while IFS= read -r` loop), no associative arrays, no `${var,,}` or `${var^^}`. Two traps wait under `set -u`: expanding an empty array as `"${arr[@]}"` is an unbound variable (write `${arr[@]+"${arr[@]}"}`), and a quoted replacement in `${text//pat/rep}` keeps its quotes in the result before bash 4.4 (leave the replacement unquoted).

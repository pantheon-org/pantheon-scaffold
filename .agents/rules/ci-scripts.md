# CI scripts

A `run:` block in a workflow holds at most 15 lines of code, blank and comment lines not counted. Longer logic goes in a Shell script under `.github/scripts/`, and the step calls it. A block that must stay long opts out with a `# inline-ok: <reason>` line inside it. `.github/scripts/check-inline-scripts.sh` enforces this.

Every script under `.github/scripts/` has a bats test file, `tests/shell/<script-name>.bats`, with at least its success path and its main failure path; add it in the same commit as the script. `mise run test:shell` runs the suite, and the `Shell tests` required check runs it in CI. [tests/shell/README.md](../../tests/shell/README.md) says how to write one.

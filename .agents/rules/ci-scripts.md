# CI scripts

A `run:` block in a workflow holds at most 15 lines of code, blank and comment lines not counted. Longer logic goes in a Shell script under `.github/scripts/`, and the step calls it. A block that must stay long opts out with a `# inline-ok: <reason>` line inside it. `.github/scripts/check-inline-scripts.sh` enforces this.

# Documentation

`README.md` and `docs/` are part of the repository, not a changelog: they describe what the code does now. `AGENTS.md` is part of the same set: it is the common instruction file every agent reads, so a change to the layout, commands or rules updates it in the same commit. A change that alters behaviour, options, commands, file layout, workflow shape or validation updates the pages that describe it in the same commit.

- Update `README.md` when the status, the "Where to read" table, or anything it says about a command, option or feature changes.
- Update the matching `docs/*.md` page and every page that links to it. Remove sentences the change made false, and keep examples, file names, anchors and counts in step with the code.
- Update a subproject README (for example `features/README.md` or `crates/scaffold-release/baseline/README.md`) when its own table or explanation changes.
- Add an ADR when a change makes or reverses an architectural decision, and supersede rather than rewrite an accepted one ([adr.md](adr.md)).
- Historical records keep their wording: `archive/`, dated design documents and release notes describe a past state. A correction there is a separate note, not a rewrite.
- Run `rumdl check` on the Markdown you touched, and `bash .github/scripts/check-links.sh` for its links and anchors. The `Markdown` job of CI runs the same check offline on every pull request and fails on a link to a file or heading that does not exist; the links to other sites are checked weekly by `.github/workflows/links.yml`, so open an external link you added yourself.

A change with stale documentation is incomplete, the same way a change without its test or its rendered file is.

Ordered instructions for a person to follow — a runbook, a setup guide, a walkthrough — follow [instructions.md](instructions.md): assume no prior knowledge, and say where to start, exactly what to click or type, what success looks like and what each failure means.

CI checks part of this. The `Docs drift` job fails a pull request that changes the source a page describes without touching the page, using the map in `.github/docs-map.txt` ([docs/docs-drift.md](../../docs/docs-drift.md)). When you add a page that describes code, add it to the map. When a change really needs no documentation (a refactor, a rename, a test-only change), say so in a commit message with a `Docs-Not-Needed: <reason>` line instead of making a throwaway edit.

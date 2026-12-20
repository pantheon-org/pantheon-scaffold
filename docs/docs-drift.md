# The docs drift check

[`.agents/rules/docs.md`](../.agents/rules/docs.md) says a change that alters behaviour updates the pages that describe it in the same pull request. The `Docs drift` job of `ci.yml` checks the part of that rule a script can: a pull request that changes the source a page describes must touch the page.

It is local to this repository and not a Builtin, because the map of pages to source is this repository's own. A consumer's docs are laid out differently.

## What it checks

`.github/scripts/check-docs-drift.sh <base-sha>` reads `.github/docs-map.txt`. Each line is a page, then the source globs it describes, separated by spaces:

```text
docs/init.md crates/scaffold-core/src/init.rs
```

For each page, the script lists the files that the pull request changed (`git diff --name-only <base>...HEAD`). If the page is among them, the page passes. If not, and any changed file matches one of its globs, the job fails and names the page and the files.

- **Only the pull request's own diff is judged.** A page that is already stale on `main` never blocks a pull request that does not touch its source.
- **Globs:** `*` and `?` stop at a slash, `**` crosses slashes, and `**/` also matches no folder (`src/**/x.rs` matches `src/x.rs`). A `.` is a dot.
- **A broken map fails whatever the pull request says.** A page that does not exist, or a line with no glob, is an error, so a renamed page cannot make the check pass by not being found. A push with no base commit only validates the map.

Map only pages that describe current behaviour. Dated design pages and `archive/` keep their wording ([docs rule](../.agents/rules/docs.md)), so they are not mapped. To add a page, add a line to the map; the tests in `crates/scaffold-package-tests/tests/docs_drift.rs` read the real map and fail if a page in it is missing.

## Opting out

A refactor, a rename or a test-only change does not need a throwaway docs edit. A pull request opts out in either of two ways:

- **A trailer:** a line at the start of a line in any commit message of the pull request, `Docs-Not-Needed: <reason>`. The reason is required: a trailer without one does not opt out, and the failure says so. The words inside a sentence are not a trailer.
- **The label:** `docs-not-needed` on the pull request. The job reads the labels from the API when it runs, so after adding the label, re-run the job. The label has to exist in the repository; create it once with `gh label create docs-not-needed`.

A pull request opened by Dependabot is skipped without either. It only moves a version or a pin, which no page describes, and a commit or a label on its branch would stop Dependabot from rebasing it. The job passes the author to the script as `PR_AUTHOR`.

The job prints the pages it skipped and the reason, so an opt-out is visible in the log. Neither way hides a broken map.

## Known limits

- Source that no line maps is not checked.
- Any touch of the page, even a typo, satisfies the check, so a map with too many entries teaches people to make trivial edits. Keep the map small.
- It proves a page was touched, not that it is true. `README.md` is not in the map at all, and the claims its Status section makes about the repositories that use the scaffold — which ones, and which release each is on — are checked by the `README adoption` workflow on a push to `main`, every Monday and by hand ([`.github/scripts/check-readme-adoption.sh`](../.github/scripts/check-readme-adoption.sh)). That check warns and never fails, because a release and another repository's commit are not a pull request's to fix.
- It is not a required check of `.github/rulesets/protect-main.json` yet. It becomes one after it has reported cleanly on a few pull requests ([.github/rulesets/README.md](../.github/rulesets/README.md) says how to update an applied ruleset).

## Running it before the push

The `hk` pre-push step `docs-drift` runs `check-docs-drift.sh` against `git merge-base origin/main HEAD`, so the verdict is the one CI gives. The script reads the committed diff, so commit first: a page edited but not yet committed does not count, and a mapped change not yet committed is not seen. A `Docs-Not-Needed: <reason>` line in a commit message opts out. The step passes on `main` (the merge base is `HEAD`) and prints that it is skipping when there is no `origin/main` to compare with. To run it by hand:

```bash
bash .github/scripts/check-docs-drift.sh "$(git merge-base origin/main HEAD)"
```

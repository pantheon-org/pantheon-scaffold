# Review one release

One page after a minor release: did the last round work, did the release before this one reach the consumers, what broke, and what comes next. It reads only what it needs for those four questions. Judging shape, health and quality is the full report's work.

## 1. Fix the release and the last report

Set `GH_REPO` and `reports` as in step 1 of [SKILL.md](../SKILL.md). Review only a published release, not a draft or a pre-release.

```bash
version=0.13.0
gh release view "v$version" --json publishedAt,isDraft,isPrerelease
git fetch origin main --tags && git rev-list -n 1 "v$version"
ls "$reports" | grep -E -- '-(retrospective|release-review-.*)\.yaml$'
```

The **last report** is the newest file of either kind. `release.previous` is the minor release before this one, so 0.12.0 for 0.13.0, whatever patches came between.

Verify: `isDraft` and `isPrerelease` are false, and you can name the last report.

## 2. Start the file

```bash
last="$reports/<newest file>"
review="$reports/$(date +%Y-%m-%d)-release-review-$version.yaml"
scripts/open-actions.sh "$last" > "$work/open.json"
scripts/consumer-versions.sh <owner/repo>... > "$work/consumers.json"
yq -o=json '.' assets/templates/release-review.yaml |
  jq --arg last "$(basename "$last")" --slurpfile open "$work/open.json" --slurpfile c "$work/consumers.json" \
    '.last_round = {report: $last, actions: $open[0]} | .consumers = $c[0]' |
  yq -p=json -o=yaml '.' > "$review"
```

Keep the date and the kind in the name: the validator finds a newer report by them. It cannot order two reports of one day, so name the later one yourself. Leave delivered reports as they are, because the next one is checked against them.

Verify: `last_round.actions` holds every open action, with its text unchanged.

## 3. Answer the four questions

1. **The last round.** Read the live state of each action. `done` needs evidence that it had its effect, not only that its issue closed. `dropped` is the owner's word: a comment, an issue closed as not planned, or an answer to you. Without it the action stays `open`, and you ask.
2. **The consumers.** Take the versions as the script gives them. The page works out who has the previous release.
3. **What broke.** Look at what the release fixed that an earlier one shipped (`git log v<previous>..v<version> --grep '^fix'`), the bugs opened since the previous release, the failed runs of the release workflow and of `ci.yml` on the main branch, and patch releases. For each, name the check that should have caught it. An empty list means that you looked; say under `limits` what you did not look at.
4. **The next round.** Start from the open actions and the Backlog page, not from new ideas. At most five items, at most three of them new. Copy the text of an action that is carried over, so the next review counts it once. Search open and closed issues before you call one new, and write that search down. `priority` is what you propose.

## 4. Validate, recheck, render

```bash
scripts/validate-retrospective.sh "$review"
scripts/recheck-issues.sh "$review"
scripts/render-retrospective.sh "$review" > "${review%.yaml}.md"
```

Read it once from top to bottom, because the template's example values are valid too. If it is much longer than a page, shorten the sentences, never the account of the last round.

Verify: `valid`, and the recheck exited 0 after the last edit.

## 5. Ask, then act

Show the owner the page and ask about each item of the next round, and about each action you would drop. Until they answer, file nothing and change no field. An item without an answer stays `proposed`, and the next review accounts for it.

After the answer, for the approved items only:

1. Set each `decision`. Give a dropped action its `reason`.
2. File each new issue with the `issue` skill, and write its number in the review before you file the next one, so a run that stops halfway files nothing twice. Keep `search`.
3. Change `Priority` on the existing issues. The Backlog page takes its order from it, so keep no second list.
4. Repeat step 4.

The issues are public and the review is not: write each issue without what the review says about open security gaps.

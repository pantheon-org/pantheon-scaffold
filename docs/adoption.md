# Consumer adoption history

How the scaffold learns which repositories use it, and over time. It replaces the hand-written [consumer census](consumer-census.md), which went stale and cost a session each time it was extended.

**Consumers push; the scaffold never polls.** Nothing here searches GitHub, reads a consumer's files, or holds a secret to read a private repository. A repository that has not opted in is not seen, and the page says so. That is the price of not polling, and it is accepted.

## The flow

1. A consumer that opted in (the `telemetry` Builtin, [#532](https://github.com/pantheon-org/pantheon-scaffold/issues/532)) posts one comment, a fenced `json` block, on the pinned "Adoption reports" issue here.
2. A receiver workflow here hands the comment body to `scaffold-release adoption receive`, which validates it as data and keeps it as `<data>/<owner>__<name>/<date>.json` on a data branch. The comment is then deleted.
3. `scaffold-release adoption render` prints the page from the kept files, and `scaffold-release adoption stale` names a consumer that reported and then went silent.

The App that carries the reports is set up by [the reporter App guide](guides/create-reporter-github-app.md).

The consumer side is the `telemetry` Builtin ([workflow-layer.md](workflow-layer.md#the-telemetry-builtin)). The receiver is `.github/workflows/adoption-receiver.yml` here, from `presets/adoption-receiver.pkl`: it runs only for the reporter App's comments on the issue titled "Adoption reports", keeps each valid report on the `adoption-data` branch with the rendered page in its `README.md`, deletes every comment, and every Monday fails when a consumer has gone silent. The decision is [ADR-0044](adr/0044-report-consumer-adoption-through-a-dedicated-github-app.md).

```bash
cargo run -q -p scaffold-release -- adoption --data <dir> --today 2026-12-17 receive --body comment.md
cargo run -q -p scaffold-release -- adoption --data <dir> --today 2026-12-17 render --latest 0.6.0
cargo run -q -p scaffold-release -- adoption --data <dir> --today 2026-12-17 stale --weeks 6
```

The flags are in the [release reference](release-reference.md#scaffold-release-adoption). `--today` is given, never read from the clock, so a run is reproducible.

## What a report holds

Only what `doctor --json` and the manifest already hold: the repository name, package and runner version, ecosystem, option values, the Builtins present and left out (with the reason when there is one), the Preset file names, the count of drifted files, the tools detected and whether `check` passes. No file contents, secrets, commit data or author names. [adoption-report.schema.json](adoption-report.schema.json) is the shape, version 1; a test keeps it in step with the `Report` type.

## What the receiver refuses

| Refused | Why |
|---|---|
| A body over 4096 bytes | Nothing legitimate is that large |
| No `json` block, or more than one, or one never closed | The body is data with one place to look |
| A field the schema does not name, or one of the wrong type | `deny_unknown_fields`: the payload cannot grow without a package change |
| A repository that is not `owner/name` in GitHub's characters, `.` or `..` | The name becomes a folder name |
| Text over 200 characters or with a control character, a list over 100 entries | Bounds what a forged report can carry |
| A second report from one repository on one day | One accepted report per repository per day bounds spam |

The body is parsed and never run, never interpolated into a shell or an expression.

## What a record means

The date is the day the receiver kept the report, not a day the report claims. Every record says `verified: false`: one key serves every consumer, so a repository name in a report is a claim, not a proof. Nothing gates on the history; it is read, not enforced.

## What the page shows

1. The latest report per consumer, and its age.
2. The package versions in use on each date a report arrived, and how many consumers are behind the latest release.
3. The options and Builtins left out, counted over the latest reports. A difference several consumers share is demand; one that a single consumer has is a choice.
4. The drifted-file count of each consumer over time.

## The staleness check

`adoption stale` exits 1 and names every consumer whose newest report is more than `--weeks` old (six by default). A consumer that reported and then went silent has detached, broken its workflow or lost its key, and that is a finding. It cannot name a repository that never reported: without polling the scaffold cannot know it exists.

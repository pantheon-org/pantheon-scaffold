# Consumer adoption history

How the scaffold learns which repositories use it, and over time. It replaces the hand-written [consumer census](consumer-census.md), which went stale and cost a session each time it was extended.

**Consumers push; the scaffold never polls.** Nothing here searches GitHub, reads a consumer's files, or holds a secret to read a private repository. A repository that has not opted in is not seen, and the page says so. That is the price of not polling, and it is accepted.

## The flow

1. A consumer that opted in (the `telemetry` Builtin, [#532](https://github.com/pantheon-org/pantheon-scaffold/issues/532)) sends its report with its job's GitHub OIDC token to the verifier, a Cloudflare Worker. The consumer holds no secret.
2. The verifier checks the token and the report, then posts the report as one comment, a fenced `json` block, on the pinned "Adoption reports" issue here, under the reporter App.
3. A receiver workflow here hands the comment body to `scaffold-release adoption receive`, which validates it as data and keeps it as `<data>/<owner>__<name>/<date>.json` on a data branch. The comment is then deleted.
4. `scaffold-release adoption render` prints the page from the kept files, and `scaffold-release adoption stale` names a consumer that reported and then went silent.

The App that posts the reports is set up by [the reporter App guide](guides/create-reporter-github-app.md), and the verifier that holds its key is deployed by [the verifier guide](guides/deploy-the-adoption-verifier.md). The code is `crates/scaffold-reporter-verify` (the checks, tested natively) and `crates/scaffold-reporter-worker` (the Worker, glue only). The Worker is its own cargo workspace with its own `Cargo.lock`; the required Cargo Deny job checks that lockfile against `deny.toml` too (`presets/reporter-worker-deny.pkl`).

The consumer side is the `telemetry` Builtin ([workflow-layer.md](workflow-layer.md#the-telemetry-builtin)). The receiver is `.github/workflows/repo-adoption-receiver.yml` here, from `presets/adoption-receiver.pkl`: it runs only for the reporter App's comments on the issue titled "Adoption reports", keeps each valid report on the `adoption-data` branch with the rendered page in its `README.md`, writes the same page into the body of the "Adoption reports" issue (cut at 60000 characters, so it stays under GitHub's limit; a failed update warns and does not stop the rest), deletes every comment, and every Monday fails when a consumer has gone silent. Consumers report at the same time, so its concurrency group says `queue: max`: each run waits its turn instead of replacing the one already waiting. The decision is [ADR-0045](adr/0045-verify-adoption-reports-with-github-oidc-in-a-worker.md).

```bash
cargo run -q -p scaffold-release -- adoption --data <dir> --today 2026-12-17 receive --body comment.md
cargo run -q -p scaffold-release -- adoption --data <dir> --today 2026-12-17 render --latest 0.6.0
cargo run -q -p scaffold-release -- adoption --data <dir> --today 2026-12-17 stale --weeks 6
```

The flags are in the [release reference](release-reference.md#scaffold-release-adoption). `--today` is given, never read from the clock, so a run is reproducible.

## Other projects

The verifier also serves other projects ([ADR-0104](adr/0104-serve-several-projects-from-one-verifier-chosen-by-token-audience.md)). The audience of a job's token selects the project, and the report goes to that project's own "Adoption reports" issue, never to this one. `crates/scaffold-reporter-verify/src/project.rs` lists them. Each project has its own report schema, receiver and page; the rest of this page is about the scaffold's.

| Project | Audience | Who may report |
|---|---|---|
| `pantheon-org/pantheon-scaffold` | `pantheon-scaffold-adoption` | Repositories of `pantheon-org` and `thoroc` |
| `pantheon-org/pantheon-skill-auditor` | `pantheon-skill-auditor-adoption` | Any repository, once a day. One that is not public must say `"name_private_repository": true` in its report |

## What a report holds

Only what `doctor --json` and the manifest already hold: the repository name, package and runner version, ecosystem, option values, the Builtins present (loaded) and left out (with the reason when there is one), and which of the present ones render at least one file (`builtins_rendered`), the Preset file names, the count of drifted files, the tools detected and whether `check` passes. No file contents, secrets, commit data or author names. [adoption-report.schema.json](adoption-report.schema.json) is the shape, version 1; a test keeps it in step with the `Report` type.

`builtins_present` is every Builtin the render did not leave out. Some of those render nothing, because the option that switches them is off: `rust-idioms` with `rustIdioms = false`, `scaffold-first` with `scaffoldFirst = false`, `audit-skill` with `skills = false`, `rulesets` with `rulesets = false`. `bdd`, like `biome` and `markdownlint`, is left out while its option is off, so it is not in the loaded list either. `builtins_rendered` is the subset that owns at least one file in the manifest: the package names the Builtin behind each file, `render` records it in the manifest ([ADR-0051](adr/0051-record-the-builtin-behind-each-file-in-the-manifest.md)), and the report script reads it from there. The adoption page counts `builtins_rendered`, not the loaded list. The field is optional: a report sent before it existed, or from a manifest that does not record the Builtins yet, lacks it, and the page leaves that consumer out of the count rather than reading its absence as none. `check` and `doctor` warn on such a manifest; `pantheon-scaffold render` fills it in and changes no file.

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

The date is the day the receiver kept the report, not a day the report claims. A record says `verified: true` when it came through the verifier, which proved the repository named in the report with that run's GitHub OIDC token; only the verifier holds the App's key, so no other comment is kept as verified by mistake. `verified: false` is a claim (a record kept by hand with `adoption receive` and no `--verified`). Nothing gates on the history; it is read, not enforced.

## What the page shows

1. The latest report per consumer, and its age.
2. The package versions in use on each date a report arrived, and how many consumers are behind the latest release.
3. The options and Builtins left out, counted over the latest reports. A difference several consumers share is demand; one that a single consumer has is a choice.
4. The drifted-file count of each consumer over time.

## The staleness check

`adoption stale` exits 1 and names every consumer whose newest report is more than `--weeks` old (six by default). A consumer that reported and then went silent has detached, broken its workflow or lost its key, and that is a finding. It cannot name a repository that never reported: without polling the scaffold cannot know it exists.

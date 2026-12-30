# Issues

This repository files issues through the forms in
[`.github/ISSUE_TEMPLATE/`](../.github/ISSUE_TEMPLATE/), so a person opening an issue in the
web UI is asked for the same shape every time. The forms are rendered by the `issue-forms`
Builtin, so this repository and every consumer of the package get the same five. They apply
to the web UI only; an issue created with `gh issue create` or the API writes the body
itself, and [the issue skill](../.agents/skills/issue/SKILL.md) says which headings it uses.

Each form sets the issue's native **type**, which is what the tracker filters on. The two
values that decide what to do next are the `Priority` and `Effort` issue fields, and no form
can set a field: the sidebar, the API or the command under
[Setting the fields](#setting-the-fields) does.

## The five forms

| Form | File | For | Type | Required fields |
|---|---|---|---|---|
| Bug report | `bug_report.yml` | Something that should work does not | `Bug` | What is broken, steps to reproduce, expected behaviour, actual behaviour, consumer impact, acceptance criteria, conditions of satisfaction, version, environment |
| Enhancement or gap | `enhancement.yml` | A missing capability, or a gap in what the package or the runner does | `Feature` | Gap, evidence, proposed change, consumer impact, acceptance criteria, conditions of satisfaction |
| Spike or investigation | `spike.yml` | A question that needs evidence before a decision | `Spike` | What, why, questions to answer, scope |
| Documentation | `documentation.yml` | A page that is wrong, stale or missing | `Documentation` | Where, what is wrong or missing |
| Question | `question.yml` | How something works, when it is not a bug or a change | `Question` | Question, context |

`config.yml` sets `blank_issues_enabled` from `options.blankIssues`, `false` by default:
the web UI offers the five forms and no blank issue, so an issue cannot be opened without a
shape. An agent, a script or a person who needs a body the forms do not fit opens one
through the API, with the issue skill's headings.

`config.yml` also adds a link, **Propose a Builtin for pantheon-scaffold**, to the "New issue" page of
every consumer. It opens a sixth form that only this repository has,
[`propose-builtin.yml`](../.github/ISSUE_TEMPLATE/propose-builtin.yml): the need, the repositories that
would use it, what was looked at first and an optional link to a local version
([presets.md](presets.md#preset-builtin-or-a-file-of-your-own)). It sets the type `Question`, so
`backlog check` asks it for no consumer impact or acceptance criteria. To accept a proposal, set its type to
`Feature` and add those sections; to refuse it, close it as not planned with the entry of
`docs/not-doing.yaml`, as [triage.md](../.agents/rules/triage.md) says.

`Bug`, `Feature` and `Task` exist in every account. `Spike`, `Documentation`, `Question` and
`Dashboard` are this account's own, declared in [`.github/issue-types/types.json`](../.github/issue-types/types.json)
with the steps to create them in that folder's [README](../.github/issue-types/README.md).
An account without them gets no type from those three forms; a repository that stays on the
defaults types a spike as `Task`, a documentation issue as `Task` and a question as `Task`.
`Dashboard` has no form: it marks generated pages such as the published Backlog and Renovate's
Dependency Dashboard.

`options.issueComponents` adds an **Affected part** dropdown to every form, with one option
per entry. This repository sets the eight parts of its own map; a repository that sets
nothing gets the five forms without a dropdown. A component with a double quote, a
backslash or a newline, an empty entry, or the same entry twice stops the render with an
error that names `options.issueComponents`. `options.without { "issue-forms" }` leaves the
builtin out, and setting either option while it is left out is an error.

A repository that is not Rust gets the same forms with one difference: the bug form asks
for "the version of the language runtime or toolchain" instead of "the Rust version".

## The house shape

The enhancement form is the house shape, and the other forms keep its discipline:

- **Gap**: what is missing or wrong, and the consequence. Name the failure, not the
  missing file.
- **Evidence**: the paths, line numbers, quoted lines and commits that prove it, and what
  is here instead. A quote survives a refactor; a paraphrase does not.
- **Proposed change**: what to build, in enough detail to estimate. Then the cost, and what
  it deliberately does not do. In this repository the field also asks how the repository and its
  consumers will each use the feature
  ([consumer-impact.md](../.agents/rules/consumer-impact.md#design-a-feature-for-this-repository-and-for-consumers)).
- **Consumer impact**: whether the change reaches anyone outside the repository, and if it
  does, how it is enforced, how someone on the old behaviour is warned, and how they migrate.
  `None` and the reason is an answer. In this repository `backlog check` fails an open `Bug`,
  `Feature` or `Task` without the section ([consumer-impact.md](../.agents/rules/consumer-impact.md)).
- **Acceptance criteria**: a checkbox list of binary, testable criteria that decides when the
  issue can be closed. It is the definition of "fixed" a pull request is checked against; at
  least one `- [ ]` or `- [x]` item is required. In a repository with `options.bdd`, the bug
  and enhancement forms ask for each item as a Given/When/Then scenario
  (`- [ ] Given … When … Then …`), which the repository then runs from `features/`
  ([workflow-layer.md](workflow-layer.md#the-bdd-builtin)).
- **Conditions of satisfaction**: one sentence naming the observable outcome, plus only the
  issue-specific gates beyond the repository's standing rules (validation commands, docs
  drift, frozen baseline, ADR rule, consumer impact). Never copy the standing rules into an
  issue.

`Acceptance criteria` and `Conditions of satisfaction` are required on `Bug`, `Feature` and
`Task` issues, both in the forms and in `gh`-filed bodies. `Spike`, `Documentation` and
`Question` do not carry them: a spike is done when its questions are answered and its
deliverables exist, and the other two are prose. In this repository `backlog check` fails an
open `Bug`, `Feature` or `Task` without an acceptance checkbox list or a
conditions-of-satisfaction answer.

A bug report adds the steps that reproduce it and the expected and actual behaviour. A
spike adds the questions to answer and its scope, and the scope names its deliverable: an ADR
for a decision taken, a new `Bug`, `Feature` or `Task` issue for the work the decision calls
for, both, or a `docs/not-doing.yaml` entry when the answer is no. A spike never ships the
change itself. A documentation issue names the page and quotes the sentence that is wrong.

## Filing an issue with `gh`

Not every finding gets an issue: [new-issues.md](../.agents/rules/new-issues.md) says which do.

The forms are not read by `gh issue create`, the REST API or the GraphQL API. Write the
body to a file, so the shell does not touch it, and pass it with `--body-file`:

```bash
cat > /tmp/issue.md <<'EOF'
## Gap

The runner renders a ruleset check for a workflow that has a path filter, and never says
the check can stay pending.

## Evidence

- `pkl/Builtins/commit-types/Builtin.pkl:24`, which is the only builtin that carries the
  warning.
- `crates/scaffold-package-tests/tests/rulesets.rs:107`, which cannot see a filter.

## Proposed change

Warn from the rulesets check, and add a shell test for the warning. Cost: one check branch
and one bats file; no rendered file changes.

## Consumer impact

None: a check in this repository's own tooling; nothing under `pkl/` or the runner changes.

## Acceptance criteria

- [ ] The rulesets check warns when a required check comes from a filtered workflow
- [ ] A shell test covers the warning and the clean case

## Conditions of satisfaction

The filtered workflow is named in the check output and a repository author can see why it
can stay pending.
EOF

gh issue create --type Feature --title "Warn when a required check comes from a filtered workflow" \
  --blocked-by 123 --body-file /tmp/issue.md
```

`--type` sets the native issue type, which the forms now also do (`Bug`, `Feature`, `Spike`,
`Documentation`, `Question`, `Dashboard`, or `Task`). `--blocked-by` records what must land first; both
are separate from the labels and from the fields. The
[issue skill](../.agents/skills/issue/SKILL.md) is the agent-facing procedure for filing, and
it says which fields to fill and what each one is for.

Before filing, search open issues, closed issues and merged pull requests; an issue whose work
already shipped is closed as completed with a link to the pull request. A `Feature` is the full
story of a capability, and its implementation is filed as `Task` or `Bug` sub-issues
(`--parent`), each one a single concern that one pull request finishes with `Closes #N`. The
`Feature` is closed once its story is complete.

## Working an issue

The [work-issue skill](../.agents/skills/work-issue/SKILL.md) is the agent-facing flow for an
open issue, from pick-up to resolution. It validates the issue against the current
`origin/main` before any code is changed. An unclear, incomplete, blocked or contradicted issue
goes back to the user with its findings and the `needs-human` label, and no branch or pull
request is opened. A validated issue is recorded and marked ready, then implemented on a branch
named after the issue and closed by a pull request saying `Closes #N`, or closed without a pull
request as completed for an answered question or a spike concluded with new issues only, or as
not planned with a `Not-doing:` or `Superseded-by:` marker. A spike whose deliverable is an ADR
or a not-doing entry is closed by the pull request that adds it, with the ADR set to `Accepted`
there. The new issues a spike's decision calls for are filed before it closes, each with
`Refs #<spike>`, and listed in that pull request's Notes or the closing comment; they are not
sub-issues of the spike.

Status is read from those native signals — the issue's native Status (`Backlog`, `Todo`, `In
progress`), the label, `blockedBy`, the linked pull request and the close reason — not from a
separate issue field or board column. A validated issue is moved to `Todo`, and the backlog
page ranks only issues at a planned or started Status
([ADR-0072](adr/0072-gate-the-backlog-page-on-the-native-issue-status.md)). Use `Refs #N` or `Closes
#N` only in a pull request, as [pull-requests.md](../.agents/rules/pull-requests.md) says.

## Setting the fields

`gh` has no flag for an issue field, so the two axes are set over GraphQL. The field and
option ids are account settings; read them once:

```bash
gh api graphql -f query='
{ organization(login: "pantheon-org") { issueFields(first: 10) { nodes {
  ... on IssueFieldSingleSelect { id name options { id name } } } } } }'
```

Then set one value per call, with the issue's node id from `gh issue view <number> --json id --jq .id`:

```bash
issue="$(gh issue view 340 --json id --jq .id)"

gh api graphql -f query='
mutation($issue: ID!, $field: ID!, $option: ID!) {
  createIssueFieldValue(input: {issueId: $issue, issueField: {fieldId: $field, singleSelectOptionId: $option}}) {
    issue { number }
  }
}' -f issue="$issue" -f field="<Priority field id>" -f option="<option id>"
```

Run it again for `Effort`. A value that already exists is changed with
`updateIssueFieldValue` and the same input, and removed with `deleteIssueFieldValue`. The
values are `Urgent`, `High`, `Medium` and `Low` for `Priority`, and `High`, `Medium` and
`Low` for `Effort`; [triage.md](../.agents/rules/triage.md) says what each one means.

Read them back, since `gh issue view --json` cannot:

```bash
gh api graphql -f query='
{ repository(owner: "pantheon-org", name: "pantheon-scaffold") { issue(number: 340) {
  issueType { name }
  issueFieldValues(first: 10) { nodes {
    ... on IssueFieldSingleSelectValue { field { ... on IssueFieldSingleSelect { name } } value } } }
} } }'
```

## Labels

A form no longer applies a label. The labels the package manages are the ones an app applies:
`dependencies`, `github-actions` and `rust` from Dependabot, and they are declared in
`.github/labels.txt`, which the `Sync Labels` workflow creates and updates. `governance-drift`
belongs to the rulesets check, and `needs-human` is added by `options.backlogIssue` or `options.issueReview`.

`.github/labels.retired.txt` lists the ten labels the type and the fields replaced — `bug`,
`enhancement`, `documentation`, `question`, `priority: now|next|later` and
`effort: small|half-day|days`. `Sync Labels` deletes each one it finds, so a repository stops
offering a second place to record the same fact. Create a label only for something the type
and the fields cannot say. A label every consumer should get belongs in the `sync-labels`
Builtin's asset, `pkl/Builtins/sync-labels/assets/labels.txt` (or `labels.non-rust.txt`), which
renders `.github/labels.txt` for every repository; editing only the rendered file would fail
`check` on the next render. This repository's own `tech-debt` label — work that makes the
project easier to maintain with no change in behaviour — is added by `presets/labels.pkl` to
this repository's rendered `.github/labels.txt`, so `Sync Labels` creates it here and no
consumer gets it. A tech-debt issue carries that label and is filed as a sub-issue of the
umbrella issue (#451) ([issue skill](../.agents/skills/issue/SKILL.md)).

After changing `labels.txt`, push to `main` (the workflow runs on a change to that file) or
run it by hand from **Actions**, **Sync Labels**, **Run workflow**.

## Rating an issue

The native type and the two fields order the open issues, and [the triage
rule](../.agents/rules/triage.md) makes them part of reading an issue: `Bug`, `Feature`,
`Task`, `Spike`, `Documentation`, `Question` or `Dashboard`; `Priority` `Urgent`, `High`, `Medium` or
`Low`; `Effort` `Low`, `Medium` or `High`. The forms ask for the evidence and the cost; the
type and the fields carry the verdict.

`cargo run -p scaffold-release -- backlog render` (or `pantheon-scaffold backlog render`) prints the
open issues in that order from the tracker, and `backlog check` fails while an open issue has no type
or is missing either field, still carries a retired label, or — for `Bug`, `Feature` and `Task` —
lacks a `## Consumer impact` section, an `## Acceptance criteria` checkbox list or a
`## Conditions of satisfaction` answer. `Spike`, `Documentation` and `Question` are exempt from
those three body sections. Both commands read the tracker over GraphQL by default, or a saved
payload with `--issues <file>`. An open issue with a remote branch named `<type>/<issue>-<slug>`
is listed as in progress even before its pull request opens. An open issue that looks finished (a merged `Refs` pull request for a non-Feature with no `Remaining:` line, every acceptance box ticked, or every sub-issue of a Feature closed) is listed under "Possibly shipped" for a person to close, and `backlog check` prints it without failing. The pinned Backlog issue carries the same page,
rewritten by the `backlog-issue` workflow when an issue changes and nightly
([workflow-layer.md](workflow-layer.md#the-backlog-issue-builtin)). Neither that issue nor Renovate's pinned Dependency
Dashboard is work, and any issue of type `Dashboard` is left out the same way; the marker and
Renovate's title/body match remain as fallbacks for older payloads. So the page and
`backlog check` leave them all out.

## Changing a form

The forms are owned files: the runner refuses a hand edit. A change to the Builtin reaches every
consumer. Wording that is only for this repository goes in `presets/issue-forms.pkl` instead,
which adds a sentence to the enhancement form's **Proposed change** field; then follow steps 4 to 6.

To change the form for everyone, change it in the Builtin and render:

1. Edit the form's function in `pkl/Builtins/issue-forms/Builtin.pkl`. The six files are
   generated as `content` in Pkl, with no `.yml.j2` asset: `config.yml` from `options.blankIssues`,
   the dropdown from `options.issueComponents`, and the bug report's environment wording from
   `options.ecosystem`.

2. Keep every `id` stable: each one names an answer, and renaming it starts a new one.

3. Keep the `name`, `description`, `type` and `body` keys, and give every `input`,
   `textarea` and `dropdown` an `id` and `validations.required`.

4. Render and commit the Builtin and the rendered files together:

   ```bash
   cargo run -p scaffold-cli -- render .scaffold.pkl --allow-local-package pkl
   cargo run -q -p scaffold-cli --locked -- check .scaffold.pkl --allow-local-package pkl
   ```

5. Parse the rendered file with a YAML parser before committing. GitHub ignores a
   malformed form without an error, so a broken file looks like a form that never appears.

6. Open **Issues**, **New issue** and choose the form. GitHub reads the templates from the
   default branch, so a form added on a branch appears there only after that branch reaches
   `main`.

`name` is the button label, in the order GitHub sorts it; `description` is the sentence under
it; `type` is the issue type the new issue starts with; `body` is the list of fields. A
`markdown` field holds guidance and is not part of the issue body.

## What success looks like

- **Issues**, **New issue** lists the five forms and no **Open a blank issue** link.
- Choosing a form shows every field, and **Submit new issue** stays disabled until the
  required ones are filled.
- The created issue carries the form's type, and its body has one heading per field.
- The issue has no label applied by the form; a label on it means something added one by hand,
  such as the `tech-debt` label.

## When it does not work

- **A form is missing from the list.** The file is not on the default branch, the YAML is
  invalid, or its `name` is duplicated.
- **A blank issue can still be opened.** `options.blankIssues` is `true`, or the rendered
  `config.yml` was hand-edited.
- **The issue has no type.** The account does not define the type the form names; create it
  from [`.github/issue-types/types.json`](../.github/issue-types/types.json), or change the
  form to `Task`.
- **A required answer is not enforced.** The field has no `validations.required: true`.
- **The render refuses `.github/ISSUE_TEMPLATE/`.** The file is owned: change the form
  in `pkl/Builtins/issue-forms/Builtin.pkl`, or in `presets/issue-forms.pkl` when the change is
  only for this repository, and render. A Preset that changed one with
  `Presets.amendContext` must use `Presets.amendFile` instead.

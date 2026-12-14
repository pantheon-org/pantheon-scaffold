# Issues

This repository files issues through the forms in
[`.github/ISSUE_TEMPLATE/`](../.github/ISSUE_TEMPLATE/), so a person opening an issue in the
web UI is asked for the same shape every time. The forms are rendered by the `issue-forms`
Builtin, so this repository and every consumer of the package get the same five. They apply
to the web UI only; an issue created with `gh issue create` or the API writes the body
itself, and [the issues rule](../.agents/rules/issues.md) says which headings it uses.

## The five forms

| Form | File | For | Label | Required fields |
|---|---|---|---|---|
| Bug report | `bug_report.yml` | Something that should work does not | `bug` | What is broken, steps to reproduce, expected behaviour, actual behaviour, version, environment |
| Enhancement or gap | `enhancement.yml` | A missing capability, or a gap in what the package or the runner does | `enhancement` | Gap, evidence, proposed change |
| Spike or investigation | `spike.yml` | A question that needs evidence before a decision | `enhancement` | What, why, questions to answer, scope |
| Documentation | `documentation.yml` | A page that is wrong, stale or missing | `documentation` | Where, what is wrong or missing |
| Question | `question.yml` | How something works, when it is not a bug or a change | `question` | Question, context |

`config.yml` sets `blank_issues_enabled` from `options.blankIssues`, `false` by default:
the web UI offers the five forms and no blank issue, so an issue cannot be opened without a
shape. An agent, a script or a person who needs a body the forms do not fit opens one
through the API, with the rule's headings.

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
  it deliberately does not do.

A bug report adds the steps that reproduce it and the expected and actual behaviour. A
spike adds the questions to answer and its scope. A documentation issue names the page and
quotes the sentence that is wrong.

## Filing an issue with `gh`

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
EOF

gh issue create --type Feature --title "Warn when a required check comes from a filtered workflow" \
  --label enhancement --label "priority: next" --label "effort: small" \
  --blocked-by 123 --body-file /tmp/issue.md
```

`--type` sets the native issue type, which the forms cannot (`Bug`, `Feature` or `Task`), and
`--blocked-by` records what must land first; both are separate from the labels. The
[issue skill](../.agents/skills/issue/SKILL.md) is the agent-facing procedure, and it says which
fields to fill and what each one is for.

Use `Refs #N` or `Closes #N` only in a pull request, as
[pull-requests.md](../.agents/rules/pull-requests.md) says.

## Labels

A form's `labels:` entry is added only when the label exists. `.github/labels.txt` is the
list the `Sync Labels` workflow creates and updates, and it holds `bug`, `enhancement`,
`documentation` and `question`, the four a form uses. The last two are the package's
addition to the pantheon-adr copy, because the documentation and question forms need them.
After changing `labels.txt`, push to `main` (the workflow runs on a change to that file) or
run it by hand from **Actions**, **Sync Labels**, **Run workflow**. A form whose label is
missing still opens; the issue arrives without that label, and the label is added when the
name reaches the repository.

## Rating an issue

Two labels order the open issues, and [the triage rule](../.agents/rules/triage.md) makes them
part of reading an issue: `priority: now`, `priority: next` or `priority: later`, and
`effort: small`, `effort: half-day` or `effort: days`. The forms ask for the evidence and the
cost; the labels carry the verdict.

`cargo run -p scaffold-release -- backlog render --write` writes
[backlog.md](backlog.md) from the tracker, and `backlog check` fails while an open issue carries
neither label. Both read `gh issue list --state all` by default, or a saved payload with
`--issues <file>`; `render` writes the open issues and `check` reads the closed ones too.

## Closing an issue as not planned

An issue has two exits ([the triage rule](../.agents/rules/triage.md)): it stays open with both
labels, or it closes as not planned naming which of two things it was. A close that is not doing
the work names an entry in [not-doing.yaml](not-doing.yaml):

```bash
$EDITOR docs/not-doing.yaml
cargo run -p scaffold-release -- not-doing render
gh issue edit 123 --body-file /tmp/issue.md   # body ends with: Not-doing: no-codeql-for-rust
gh issue close 123 --reason "not planned"
```

A close that hands the work to another issue names that issue instead, and needs no entry, because a
duplicate is not a decision:

```bash
gh issue edit 123 --body-file /tmp/issue.md   # body ends with: Superseded-by: #124
gh issue close 123 --reason "not planned"
```

Either marker goes in the issue **body**. `backlog check` reads the body, so a closing comment alone
does not satisfy it, and the record and the issue name each other. Check the result:

```bash
cargo run -p scaffold-release -- backlog check
```

`not-doing render` rewrites [not-doing.md](not-doing.md) and fails on an invalid entry. `backlog
check` fails a not-planned close that names neither marker, or names an entry the record does not
have. A close as completed needs neither, because the work is its own record.

## Changing a form

The forms are owned files: the runner refuses a hand edit. Change the asset and render:

1. Edit the form's asset under `pkl/Builtins/issue-forms/assets/`. The file name keeps the
   `.yml.j2` suffix, because the runner renders every structured asset as a Jinja template.

2. Keep every `id` stable: each one names an answer, and renaming it starts a new one.

3. Keep the `name`, `description`, `labels` and `body` keys, and give every `input`,
   `textarea` and `dropdown` an `id` and `validations.required`.

4. Render and commit the asset and the rendered files together:

   ```bash
   cargo run -p scaffold-cli -- render scaffold.pkl --allow-local-package pkl
   cargo run -q -p scaffold-cli --locked -- check scaffold.pkl --allow-local-package pkl
   ```

5. Parse the rendered file with a YAML parser before committing. GitHub ignores a
   malformed form without an error, so a broken file looks like a form that never appears.

6. Open **Issues**, **New issue** and choose the form. GitHub reads the templates from the
   default branch, so a form added on a branch appears there only after that branch reaches
   `main`.

`name` is the button label, in the order GitHub sorts it; `description` is the sentence under
it; `labels` are the labels the issue starts with; `body` is the list of fields. A
`markdown` field holds guidance and is not part of the issue body.

## What success looks like

- **Issues**, **New issue** lists the five forms and no **Open a blank issue** link.
- Choosing a form shows every field, and **Submit new issue** stays disabled until the
  required ones are filled.
- The created issue carries the form's label, and its body has one heading per field.

## When it does not work

- **A form is missing from the list.** The file is not on the default branch, the YAML is
  invalid, or its `name` is duplicated.
- **A blank issue can still be opened.** `options.blankIssues` is `true`, or the rendered
  `config.yml` was hand-edited.
- **The issue has no label.** The label is not in `.github/labels.txt`, or `Sync Labels` has
  not run since it was added.
- **A required answer is not enforced.** The field has no `validations.required: true`.
- **The render refuses `.github/ISSUE_TEMPLATE/`.** The file is owned: change the asset
  under `pkl/Builtins/issue-forms/assets/` and render.

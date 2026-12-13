# Verifying a finding or a claim

Read the premise before the consequence. Almost every wrong finding is wrong about what the code is, not about what would follow if it were.

## Per source: what to check

| Source | What it usually claims | What decides it |
|---|---|---|
| PR-Agent | A compilation break, a security pattern, a ticket's requirements | Does the crate/package build where it says? Does the claimed ticket appear in the description? |
| plumber | Code-scanning findings by severity | The alert, not the summary table: `gh api repos/{owner}/{repo}/code-scanning/alerts` |
| zizmor | A workflow permission, a dangerous trigger | `zizmor --offline --min-severity high .github/workflows` on the head |
| agnix | An error the pull request introduced | The annotation's path and line; the "already on main" count |
| betterleaks / kingfisher | A leaked credential | Whether the value is live, and whether the history holds it |
| Scorecard | A practice score | The check it names, on the default branch |
| A person | A behaviour, a missing test, a wrong default | The code at `path:line`, and the test that would catch it |

## Commands worth reaching for

```bash
# The head, and only the files this pull request touched
gh pr diff "$N" --name-only
git log --oneline "origin/main..HEAD"

# Inline review comments with their resolution state
gh api "repos/{owner}/{repo}/pulls/$N/comments" --paginate \
  --jq '.[] | {path, line, author: .user.login, body}'

# Whether each thread was resolved (the JSON view does not say)
gh api graphql -f query='
  query($owner: String!, $repo: String!, $n: Int!) {
    repository(owner: $owner, name: $repo) {
      pullRequest(number: $n) {
        reviewThreads(first: 100) {
          nodes { isResolved path line comments(first: 1) { nodes { body } } }
        }
      }
    }
  }' -F owner=OWNER -F repo=REPO -F n="$N"

# Does the finding's command actually fail?
cargo test -p the-crate --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
actionlint .github/workflows
zizmor --offline --min-severity high .github/workflows

# Does the new test fail without the fix?
git stash push -- crates/path/to/production.rs
cargo test -p the-crate the_new_test_name --locked
git stash pop

# Rust: which mutants does the diff leave alive?
git diff main > /tmp/pr.diff && cargo mutants --in-diff /tmp/pr.diff

# Documentation claims: who actually uses the module a sentence names, and does
# the command a page prints still run from the directory the page says?
rg -n "use crate::equality|equality::" crates/scaffold-core/src
cargo run -q -p scaffold-cli -- --help
```

`git stash push -- <path>` reverts one file, which is usually enough: revert the fix, keep the test, run the test. Reverting the test instead answers a different question.

## Worked examples

### A platform finding whose premise is false

A pull request added a test that calls `std::os::unix::fs::symlink`, and the review bot reported a compilation error on Windows with a suggested `#[cfg(unix)]`.

- The premise: "this crate compiles on Windows, and this line breaks it."
- What decided it: `crates/scaffold-release/src/baseline/snapshot.rs:184` reads `PermissionsExt::mode()` in **production** code, and two older tests do the same without a gate. A Windows build stops at the production line and never reaches the test.
- Verdict: invalid. The suggested change hides the test from a platform that cannot build the crate and leaves the older tests as they are. A reply on the pull request is the resolution; a gate would belong on the whole test module if Windows ever returns to scope.

The reusable move: search the crate for the same API without a gate before believing that one new use breaks a build.

### A resolution whose mechanism was never reached

A pull request limited YAML nesting depth in the JSON converter and called the crash fixed.

- The claim: "a deeply nested document now returns an error."
- What decided it: the parser itself recurses once per level and aborted at 8,000 levels on a test thread, before the converter ran. The guard was correct and unreachable.
- Verdict: contradicted as written, and the finding behind it valid. The fix that worked counted depth from the parser's event stream, which keeps an explicit stack, before the parse; the converter kept its own guard for the one path that can still nest deeper than the events (an alias copies its anchor's subtree in).
- The reusable move: run the reported input, not just the test. A passing test at a level the parser survives says nothing about the level the report named.

### Evidence that could not have caught the bug

A pull request reported "frozen baseline compares with 0 differences" as proof that a path bug was fixed.

- What the check covers: the recorded exit codes, file list, modes and hashes.
- What it does not cover: the recorded messages. The bug was in a message, so the compare could not see it either way.
- Verdict: the statement is true and is not evidence. The unit tests that failed before and pass after are.

The reusable move: read what the check records before counting it as proof, and say in the review what it does not cover.

### A sentence about another command

`docs/migrate.md` said a `.yml` file "is compared as YAML (the rule `check` uses)", and the module doc of `migrate.rs` said the same.

- The claim: `check` applies the equality rule.
- What decided it: `crates/scaffold-core/src/check.rs:61` compares the text it read with the text it expects, and `equality` is imported in one file only — `migrate.rs`. One grep settles it:

```bash
rg -n "use crate::equality|equality::" crates/scaffold-core/src
```

- Verdict: false. Both sentences were fixed to name `equality.rs` and to say that `check` compares the text.
- Why it survived: every mechanical check was satisfied. The page is in the docs map, so a change to `migrate.rs` forces a touch; the links resolve; the prose parses. Nothing measured whether the sentence was true, and no pull request had a reason to re-read it.
- The reusable move: when a sentence names a rule or a command, find who imports or calls it. A rule named by another module is the commonest stale claim in prose, because the rename or the move only shows up where the import is.

### A ticket that the description invented

A description thanked an unrelated issue by number. The review bot read every number in the description as part of this pull request's scope and reported that issue as not compliant.

- The finding is an artefact of the description, not of the diff.
- The resolution is to name the unrelated work by title, or by URL, and keep `Closes #N` for the one issue this pull request finishes.
- The reusable move: when a compliance table lists a ticket nobody mentioned in the title, read the description's numbers before reading the code.

## Reporting a verdict

One line per finding, with the evidence a reader can re-run:

```text
<source>: <the finding, in its own terms>   <valid|invalid|unverifiable|out of scope>   <path:line, command, or "cannot run here">
```

Say what you could not run. "Unverifiable here because it needs a Windows machine" is a usable answer; silence is not.

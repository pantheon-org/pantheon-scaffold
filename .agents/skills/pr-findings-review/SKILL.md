---
name: pr-findings-review
description: >-
  Adjudicate a pull request's findings and the resolutions it claims, and tell a reviewer which of them are real. Use when asked to review a pull request's findings, to decide whether a bot's or a person's review comment is valid (PR-Agent, plumber, zizmor, agnix, betterleaks, Scorecard, CodeQL), to audit a description that says "fixes #N", "tests added" or "baseline refreshed", or before merging a pull request whose body claims the issue is done. Use it too when asked whether documentation is still accurate — the README, AGENTS.md or a page under docs/ that names a command, a path, a count or a behaviour. It returns a verdict and the evidence for each finding, not a fix. Not for writing the change, driving an open PR to green (use pr-review-loop), gating a completed Spike or its evidence bundle (use spike-review), general code review with no findings to adjudicate, or diagnosing a red CI job (use pipeline-failures).
---

# Pull request finding review

A review finding is a hypothesis, and a pull request's description is a claim about itself. Both are often right and sometimes wrong, and the difference is always a command someone ran. This skill turns a pile of review comments and a confident description into a short table: for each finding, **valid**, **invalid** or **unverifiable**, with what decided it; for each claimed fix, **proven**, **unproven** or **contradicted**, with what would fail without the change.

The deliverable is the table and the commands behind it, reported in chat or as a review comment. It is not a patch. A valid finding becomes work for the author, a follow-up issue or a line in the Notes; a wrong finding becomes a reply on the pull request, because leaving it unaddressed is how a false positive gets "fixed" by adding code that hides it.

## When to use

Use it when the question is "is this review comment right?" or "did this pull request actually do what it says?": a bot posted a finding, a reviewer left a comment you are unsure about, a description claims a fix or a test, or you are the last reader before a merge. It is also the right skill when a review bot's compliance table, severity label or green check is the only thing standing between a pull request and a decision.

## When not to use

Do not use it to write the fix, to perform a first-pass code review with no findings yet, or to make a style judgement the repository has no rule for. Do not use it on a red CI run: find the failing step first with the `pipeline-failures` skill, whose references hold the recipe book, and review findings after the run is green. Do not use it to drive an open pull request through checks, fixes, pushes and replies — that queue and loop belong to `pr-review-loop`. Do not use it to gate a completed Spike or its evidence bundle — that decision belongs to `spike-review`. And do not let it become a vote: a finding is not valid because two bots agree, and not invalid because the author disagrees.

This skill changes nothing: it does not edit, commit, push or resolve threads. When a verdict calls for a change on an open pull request, `pr-review-loop` carries it out.

## 1. Pin what you are reviewing

Every verdict names the commit it was reached on, because a finding is true or false only at one head.

```bash
gh pr view "$N" --json number,title,body,headRefOid,baseRefOid,closingIssuesReferences
gh pr checkout "$N" && git rev-parse --short HEAD
```

Read the issue it closes as well as the description. The issue's acceptance criteria are what "fixed" means; the description is the author's summary of them. A pull request can meet its own description and miss the issue.

## 2. Collect every finding and every claim

Findings are not only the review comments: a bot's summary table, an inline comment, a "recommended focus area", a severity badge and a compliance table are all claims someone may act on. Collect all of them, and collect the description's claims — "fixes", "test added", "baseline refreshed", "no behaviour change" — in the same list. A claim nobody checks is a finding that was never reviewed.

```bash
gh pr view "$N" --json comments,reviews --jq '.comments[], .reviews[] | {author: .author.login, body}'
gh api "repos/{owner}/{repo}/pulls/$N/comments" --paginate \
  --jq '.[] | {path, line, author: .user.login, body}'
```

Inline threads carry a resolution flag that the JSON view does not, and an unresolved thread is a finding the author has not answered even when the summary looks clean. Ask for it by GraphQL, which the reference gives as a copy-paste query (`reviewThreads { isResolved }`).

## 3. Decide each finding against the head

A finding has a premise and a consequence. Check both: the code at the cited line is what the finding says it is, and the consequence happens. Three verdicts, and no others:

- **Valid**: the premise holds at the head and the consequence follows. Cite `path:line` and the command that showed it.
- **Invalid**: the premise is false, and say why in the repository's terms — the platform is excluded, the crate already requires the API, the option does not exist, the claim describes code that is not there.
- **Unverifiable**: you cannot run what would decide it here (another OS, a live service, a key). Say so. An unverifiable finding is not a valid one and not a shrug; it is a named gap a maintainer can decide about.
- A fourth outcome is worth stating separately: **valid but out of scope**. The finding is real but not what the pull request set out to do. Under an hour of work, it is still fixed here, in its own commit. Larger, it does not belong here: it becomes a follow-up issue only for a consumer bug or a misleading check; otherwise a line in the Notes.

Run the command the finding implies before you trust it:

```bash
cargo test -p the-crate --locked          # does it really fail, or really pass?
cargo clippy --workspace --all-targets --locked -- -D warnings
```

The most common invalid finding is a platform or scope claim: "this breaks Windows", when the crate reads file modes through `std::os::unix` in production code and does not build on Windows at all. Adding a conditional to silence it hides the test from a platform that cannot build the crate and changes nothing else. Wrong findings of that shape are all premise errors, so check the premise before the consequence (worked examples in [references/verifying-a-claim.md](references/verifying-a-claim.md)).

## 4. Verify each claimed resolution

A resolution is proven when the change makes the finding or the issue untrue **and** something fails without it. Three questions, in order:

1. **Is the fix reachable?** A guard, limit or check that a caller aborts before reaching fixes nothing. Run the case the fix is for and show the new path was taken, not merely that the test passes.
2. **Does a test fail without the change?** Revert only the production change and run the new test. If it still passes, the test is not the evidence it claims to be. On a branch: `git stash` the test, not the fix; or `cargo mutants --in-diff` when the change is Rust.
3. **Does the evidence show what it claims?** A green CI run proves the checks passed. A baseline compare of `0 differences` proves only the recorded fields agree — if that file omits the field the bug lived in, the compare cannot see it. Say what a check covers, not just that it passed.

A description claim is **proven** when all three hold, **unproven** when the artefact is missing or the test passes without the fix, and **contradicted** when the code says the opposite of the sentence.

## 5. A document is the same question, asked of prose

A page in `docs/`, a README or an `AGENTS.md` makes claims of four kinds, and each has its own evidence. A page needs no review of its style; it needs its claims checked, one at a time, with the same verdicts.

| Claim | Example | What decides it |
|---|---|---|
| A command | "Run `cargo run -p scaffold-cli -- render …`" | Run it. A command that no longer runs is the documentation form of an unproven fix. |
| A path or a symbol | "the rule lives in `crates/scaffold-core/src/equality.rs`" | Resolve it, then read the code and check the role it is given, not just that it exists. |
| A fact about behaviour | "`check` compares a YAML file by the equality rule" | Find the code that would have to do it, and show it does — or show it does not. |
| A count or a set | "61 configurations", "three release targets" | Recount it from the source the number comes from. |

Pin the page to the commit you are reading, list its claims, and decide each: **true**, **false**, **unverifiable** (needs a service or a machine you do not have), or **out of date** (true when written, and the code has moved). Running one named command is the cheapest and the most likely to be stale, so start there.

Relevance is a different question from accuracy, and no claim-by-claim pass answers it: *does this page still describe what the code does, for the reader it names?* Answer it against the page's subject — the command or module it documents — and say when a page has become a history lesson that belongs in a dated design record instead. A check that the page was **touched** is not a check that it is **true**, which is why a page can satisfy every mapping and drift rule while its sentences are wrong.

The stale claim that survives every mechanical check is the sentence copied from an older design and never re-read: it parses, links resolve, the page was edited for something else, and the rule it names belongs to another command. The reference has a worked example of exactly that, and the grep that settles it.

## 6. Report, and separate the two questions

Give one table for findings and one for claims, each row naming the source, the verdict and one line of evidence:

```text
Finding                                          Verdict    Evidence
PR-Agent: std::os::unix breaks Windows           invalid    snapshot.rs:184 uses PermissionsExt in production
plumber: no Critical, nothing blocks             valid      run 151042255008
Description: "test fails without the fix"        proven     reverted equality.rs guard, test aborts
docs/migrate.md: "the rule check uses"           false      check.rs:61 compares text; equality is imported only by migrate
```

Then say what a reviewer should do next: reply to the wrong finding with the premise, open a follow-up for the out-of-scope one, ask for the test that fails without the fix, or merge. Do not silently drop a finding you decided was invalid — the next reader will raise it again.

## Anti-patterns

Each of these has passed review here and been wrong. WHY: they all look like diligence, and the cost lands on the next reader.

- **Never trust the badge.** A "Compilation Error" heading or a severity is the bot's classification, not evidence; check the premise it rests on. BAD: "the bot marked it a compilation error, so the build is broken." GOOD: "the crate reads file modes through unix-only APIs in production, so it does not build on Windows at all, and nothing new broke."
- **Never read green as fixed.** A passing run shows the checks passed at that commit, not that the sentence above them is true. BAD: "CI is green and a regression test was added, so the crash is fixed." GOOD: "with the new guard reverted the reported document still aborts, so the guard is not what fixes it."
- **Never accept a test that cannot fail.** A test written with a fix proves nothing until it has been seen failing without it. BAD: "a test now covers the case." GOOD: "reverting the production change and keeping the test makes it fail, which is what makes the test the evidence."
- **Never resolve out of scope in silence.** A real finding that does not belong in this diff is a decision worth writing down, or the next reader raises it again. BAD: "that is unrelated, resolving the thread." GOOD: "real, but not this diff: filed as an issue, linked here", or, where no issue is due, "noted under Notes".
- **Never obey compliance by association.** A bot reads every issue number in a description as the pull request's scope. BAD: "the bot says the other issue is not compliant, so I will do that work here." GOOD: "the description named it, so the table lists it; name it by title and keep the one closing reference."
- **Never silence a wrong finding with code.** It looks like compliance and behaves like concealment: it hides the branch or test the finding was wrong about, and teaches the next reviewer that the finding was right. BAD: "added the conditional the bot asked for, so the check is quiet." GOOD: "replied with the premise; a gate belongs on the whole module if the platform ever returns."
- **Never judge a finding you did not run.** If it needs a platform or a service you do not have, the verdict is unverifiable, said out loud; silence reads as agreement.

## References

- [Verifying a claim](references/verifying-a-claim.md): the commands per source, the reachability test, and worked examples from this repository's pull requests.

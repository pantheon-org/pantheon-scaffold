# ADR-0034: Default releaseAutomerge to always, and pin existing consumers to variable on upgrade

- **Status:** Proposed
- **Date:** 2026-12-15
- **Provenance:** Recommended in issue #305, which thoroc picked for work in the project thread on 2026-12-15. The owner has not ruled on it; the issue's acceptance is that this ADR is `Proposed` and the owner accepts it or does not. Nothing in the code changes until then.

## Context

`options.releaseAutomerge` decides whether the Monday schedule of `release-automerge.yml` merges the release-please pull request on its own. Its default has been `variable` since 0.4.0 (pull request 133): the schedule runs only when the repository variable `RELEASE_AUTOMERGE_SCHEDULE` is `true`, so a release is merged by hand unless the repository switches the schedule on. Pull request 133 records the change and its upgrade note, but not why `variable` was chosen over `always`.

All four shipped consumers set `releaseAutomerge = "always"`, each with the same comment: "The Monday merge of the release PR stays on, as it was before the adoption (the package default is manual)." The consumer census reads four of four as the shape of a wrong default ([consumer-census.md](../consumer-census.md#the-two-options-the-four-do-set)). Since 0.4.0 the merge has also gained two gates of its own: it waits for the release pull request's checks and merges only when every one passed ([ADR-0024](0024-gate-the-release-automerge-on-the-release-pull-requests-checks.md)), and it refuses a release pull request that changes a file release-please does not write (#383). The risk an unattended merge carried when the default was set is smaller than it was.

The issue weighs two readings of the four-of-four:

1. **The default is wrong.** A pantheon repository releases on a schedule, and every repository that has had to choose chose `always`.
2. **The four copied one another.** They were adopted together, and their `scaffold.pkl` files are one document with different names ([consumer-census.md](../consumer-census.md)), so four settings are one observation.

The comment in each file supports the first: each repository kept the behaviour it had before adoption, rather than copying a value. It does not prove that a new repository wants the Monday merge; it shows that no existing one wanted it off.

## Decision

The default of `options.releaseAutomerge` becomes `always`. A consumer that does not set the option gets the unconditional Monday merge of the release pull request, still behind the checks gate and the file allowance.

Because a release is a publication and cannot be taken back, an existing consumer is never switched on by an upgrade. The change ships with the three parts [consumer-impact.md](../../.agents/rules/consumer-impact.md) requires:

- **Migrate.** `upgrade` writes `releaseAutomerge = "variable"` into the `options` block of a `scaffold.pkl` that does not set the option, before it renders, and says that it did. An existing consumer keeps exactly the file it had, and only a new one (`init`, `migrate`) gets `always`. This repository's own `scaffold.pkl` sets neither value today, so the same upgrade writes `variable` into it, or it chooses explicitly in the change that carries out this decision.
- **Warn.** For the release that changes the default and the one after it, `render` and `upgrade` print a notice when `scaffold.pkl` does not set `releaseAutomerge`: that the default changed, that the Monday schedule will now merge and so release, and the line that keeps the old behaviour (`releaseAutomerge = "variable"`). Under `--strict` the notice is a failure.
- **Enforce.** `release-automerge.yml` is an owned file, so `check` already fails when it differs from what the option renders. No new check is needed: the rendered header and the presence of the `gate` step say which mode a repository is on.

The change also updates the option's comment in `pkl/Config.pkl`, its row in [adopting.md](../adopting.md#releasing-with-release-please), [feature-toggles.md](../feature-toggles.md) and [release-process.md](../release-process.md), adds an Upgrading entry to `docs/adopting.md`, carries a `!` in its pull request title, and refreshes the frozen baseline for the configurations that leave the option unset.

## Alternatives considered

- **Keep `variable` as the default.** Safe for a repository that has not thought about releasing, and the variable lets one switch the schedule on without a re-render. It loses because every repository that has chosen so far chose the other value, and each carries a comment to undo the default. It stays the better choice if the next consumers (#314, #315, #337) set `variable`, or set the repository variable, as often as `always`.
- **Flip the default with no migration.** Cheapest, and the four shipped consumers would not notice, because they set the option. It loses because this repository and any consumer that left the option unset would start merging release pull requests, and so publishing, on the next Monday after an upgrade, which the consumer-impact rule forbids.
- **Make the option required, with no default.** Every consumer would have to choose, and no default could be wrong. It loses because it fails every existing `scaffold.pkl` that leaves the option out, which is a breaking change with no benefit over writing `variable` for them on upgrade.

## Consequences

A new consumer releases every Monday once it has releasable commits, without a setting. An existing consumer keeps what it has, and its `scaffold.pkl` says so in a line instead of inheriting it. The four shipped consumers can delete their `releaseAutomerge = "always"` line and its comment, which is now the default.

`upgrade` gains a write to `scaffold.pkl` beyond the amends URI and its checksum, which it has not had before. That edit needs a test for a config with an `options` block, one without, and one that already sets the option (left alone).

The flip reverses the 0.4.0 change, so a reader of the 0.4.0 upgrade note in `docs/adopting.md` sees the default move twice. The Upgrading entry says which one is current. The decision on its own proves nothing: changing a default moves no existing consumer, so the evidence that `always` is right arrives only as new repositories adopt and keep it.

## Evidence

- Issue #305
- `pkl/Config.pkl` (`releaseAutomerge`) and `pkl/Builtins/release-automerge/Builtin.pkl`
- [consumer-census.md](../consumer-census.md#the-two-options-the-four-do-set)
- [ADR-0024](0024-gate-the-release-automerge-on-the-release-pull-requests-checks.md) and #383, the two gates on the merge
- [adopting.md](../adopting.md), the 0.4.0 upgrade note that made the merge manual (pull request 133)

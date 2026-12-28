# Consumer impact

A consumer is a repository that renders this package: it receives the Builtins' files and runs the runner. A change
**reaches consumers** when, after their next `upgrade`, something they have behaves differently. That covers:

- a rendered file that moves, is renamed or is removed, or that changes class (owned, seed, external);
- an option or a Builtin that is renamed or removed;
- a default that changes what renders, including a new Builtin, because every Builtin is on unless `options.without`
  names it (`pkl/Presence.pkl`);
- a new check, hook step or gate that can fail on a consumer's existing content;
- a runner command, flag or exit code that changes.

A change that reaches consumers ships with all three of these, in the same release:

1. **Enforcement.** `check`, or another required gate, keeps the consumer on the new shape, so the old shape cannot
   come back unnoticed.
2. **A warning.** The runner tells a consumer still on the old shape what is not compliant, why it matters, and the
   command that fixes it. Under `--strict` the warning is a failure.
3. **A migration path.** A command (`render`, `upgrade` or `migrate`) moves an existing consumer to the new shape and
   keeps their edits. The change also gets an entry under Upgrading in `docs/adopting.md`, and a `!` in the pull
   request title when it is breaking.

A change that is purely additive and off by default (it renders nothing until a consumer opts in) needs none of
the three. It still answers the question.

## Design a feature for this repository and for consumers

A new feature is designed as a Builtin that this repository switches on in its own scaffold config and a consumer can
switch on too. What is specific to one repository goes in a Preset there. The Builtin is off by default, unless its
issue says why not. A feature that cannot be a Builtin, such as a runner command, or that serves only one repository,
such as release tooling, says why in its issue.

## Where the answer is written

- **Every `Bug`, `Feature` and `Task` issue** has a `## Consumer impact` section. It either says how the three are
  met, or reads `None: <reason>`. `cargo run -p scaffold-release -- backlog check` fails an open issue without it
  ([triage.md](triage.md)). The issue skill's bodies and the enhancement and bug forms carry the section.
- **Every pull request that changes `pkl/`, `crates/scaffold-core/src` or `crates/scaffold-cli/src`** has a
  `Consumer-Impact:` line in its description: the issue whose section covers it (`Consumer-Impact: #394`), or
  `Consumer-Impact: none: <reason>`. The `Consumer impact` job in `ci.yml` fails it otherwise
  (`.github/scripts/check-consumer-impact.sh`).

The checks see that the question was answered, not whether the answer is right. A reviewer checks the answer
against the diff: a `none` on a change that moves a rendered file is a finding.

The mechanism for moving a file is [#394](https://github.com/pantheon-org/pantheon-scaffold/issues/394). Until it
lands, a change that moves a seed file cannot meet the third point and waits for it.
[ADR-0033](../../docs/adr/0033-require-a-consumer-impact-answer-on-issues-and-pull-requests.md) records the decision.

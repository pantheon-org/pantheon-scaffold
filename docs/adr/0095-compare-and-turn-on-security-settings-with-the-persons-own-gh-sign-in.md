# ADR-0095: Compare and turn on security settings with the person's own gh sign-in

- **Status:** Accepted
- **Date:** 2026-12-28
- **Provenance:** Proposed in the change that adds this file (#1000), and accepted by the owner on 2026-12-28 before it was opened as a pull request

## Context

The `security` Builtin gives every repository a `SECURITY.md` that sends reporters to GitHub's private vulnerability reporting, and nothing tells the owner to turn that feature on. The same goes for secret scanning, push protection and Dependabot alerts. They are settings of the repository on GitHub, not files, so `render` and `check` cannot see them. Reading three of the four, and changing any of them, needs administrator rights, which the `GITHUB_TOKEN` of a workflow never has.

## Decision

The package declares the wanted settings in `options.securitySettings`, all four on by default, and writes them into the contract. The runner compares and changes them, with the `gh` sign-in of the person who runs it:

- `settings check` reads the settings of the repository the `origin` remote names, changes nothing, and passes only when every wanted setting is on.
- `settings apply` lists what it would turn on, and does it only with `--write`.

No code path turns a setting off. `false` in the option means the repository does not ask for the setting, so it is neither compared nor changed. An answer the runner does not recognise is reported as "cannot tell" and fails, because GitHub answers "Not Found" both for "off" and for "you may not see this". Both commands refuse to run in a GitHub Actions job, unless it is a private repository's own job, because the log of a public one is public. `init`, `migrate` and the render that an `upgrade` runs name `settings check` in their last line, and make no call.

## Alternatives considered

- **A scheduled workflow, like the one for rulesets.** It needs a stored token with administrator rights, and on a public repository its log would publish which protections are missing.
- **Part of `check`.** `check` works offline, without a sign-in and in CI. It would fail for everyone who is not an administrator.
- **Read the option on its own, without a contract field.** An older runner would keep working with the newer package. But the option would bypass the schema that guards everything else the runner reads, and `upgrade` moves the package and the runner together anyway.
- **An organisation-wide security configuration.** It does not cover a repository outside the organisation.

## Consequences

- An administrator brings a repository to the declared state with one command, and sees the list first.
- Nothing in CI notices a setting that is turned off later, or never turned on: somebody has to run `settings check`. This is accepted, because the alternative publishes the gap.
- The runner now changes a repository's settings. It is limited to the four settings, to one direction and to `--write`.
- The contract gains the optional `securitySettings`, which the package always writes, so an older runner refuses the new package. The `schemaVersion` stays 4.
- "The alerts are off" is recognised by the text of GitHub's message. If GitHub changes it, the command says "cannot tell" until the runner is updated.
- The tests use a fake `gh`. No test calls GitHub, so a change in GitHub's answers is not caught by CI.

## Evidence

- `crates/scaffold-core/src/settings.rs`, `crates/scaffold-core/src/settings/tests.rs`, `crates/scaffold-cli/tests/settings.rs`
- `crates/scaffold-package-tests/tests/security_settings.rs`
- [adopting.md](../adopting.md#the-github-security-settings), [contract-drift.md](../contract-drift.md)
- GitHub's REST API: [repositories](https://docs.github.com/en/rest/repos/repos)

# Security Policy

## Supported versions

This repository releases the pkl package and the `pantheon-scaffold` runner together, under one version. Security fixes land on `main` and ship in the next release; move to the latest stable release with `pantheon-scaffold upgrade` before reporting an issue. A release starts as a pre-release and becomes stable once its checks have passed ([release process](docs/release-process.md)).

| Version | Supported |
| ------- | --------- |
| Latest stable release | Yes |
| Pre-releases | No |
| Older releases | No |

## Reporting a vulnerability

Please do not open a public issue for security vulnerabilities.

Report privately through GitHub's built-in advisory workflow:

1. Go to the **Security** tab of this repository.
2. Select **Report a vulnerability** (Private vulnerability reporting).
3. Provide a clear description, affected paths or commands, reproduction steps,
   and any suggested remediation.

If private reporting is unavailable to you, contact the maintainers through the
repository's stated contact channel rather than a public issue.

## What to expect

- Acknowledgement of your report within 5 working days.
- An initial assessment and severity triage shortly after.
- Coordinated disclosure once a fix is available. We will credit reporters who
  wish to be named.

## Scope

In scope:

- The pkl package under `pkl/`, including the workflows, hooks, scripts and
  configuration it renders into other repositories.
- The `pantheon-scaffold` runner under `crates/`, notably path handling, file
  writes and deletes, and the checks `upgrade` makes on a release.
- The released runner binaries, package and checksums, and the release workflow
  that builds and attests them.
- CI/CD workflows under `.github/workflows/`.

Out of scope:

- Vulnerabilities in third-party dependencies (report those upstream; we track
  them through Dependabot).
- Findings that require a compromised developer machine or maintainer account.

## Handling of sensitive data

Do not include credentials, tokens, personal data, or other sensitive material
in a report. If a reproduction requires such data, use synthetic placeholders
and note that in your report.

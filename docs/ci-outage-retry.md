# Retrying a run that an outage failed

A run can go red because a service it downloads from failed, with nothing wrong in the change. `.github/workflows/repo-retry-runnerless.yml` handles that for this repository's check and `main` workflows ([ADR-0086](adr/0086-retry-an-outage-once-and-offer-a-re-run-from-the-pull-request.md)). Release workflows are never re-run for it.

## What counts

`.github/scripts/ci-outage.sh classify` reads the log of every job that ended `failure` or `timed_out`, and looks only at the 30 lines up to the job's first error. Each of them has to match, or the run is treated as a real failure. A log that cannot be read is a warning on the retry run and counts as `other`.

| Verdict | Matches | Retried once | Comment |
|---|---|---|---|
| `outage` | a download answered with 500 to 504 (`mise`, `curl`, `git`, an action download), a `curl` timeout, npm `E50x`, `ETIMEDOUT` or `ECONNRESET` | yes | yes, if still red |
| `transient` | npm 404 for a `registry.npmjs.org` tarball, which can also be a real mistake | yes | no |
| `other` | anything else | no | no |

To recognise another error, add a pattern anchored to the start of the line in `ci-outage.sh`, with a case in `tests/shell/ci-outage.bats`.

## The comment and its checkbox

When a pull request is still red from an outage after the retry, it gets one comment that says so, links the runs and has a **Re-run the failed jobs** checkbox. Ticking it starts `.github/workflows/repo-rerun-checkbox.yml`, which re-runs the failed jobs of the current commit's outage runs and rewrites the comment. If they fail on an outage again, the checkbox comes back, up to attempt 4. After that, use **Re-run failed jobs** on the run's page.

- Only a person with write access can tick it.
- The workflows run from `main`, so a change to them takes effect once merged.
- A red run of `ci`, `mutation` or `features-macos` on `main` still files a Bug issue, after the retry.

# Sorting the open issues

## Define clean first

Propose this definition and let the owner change it:

1. No known bug reaches consumers.
2. No check passes or fails wrongly.
3. The repositories the project owns are on the current release.

## The groups

| Group | What goes in it | How to tell |
|---|---|---|
| Ship: upgrades | Moving owned consumers to the current release | An adoption Feature and its Tasks |
| Ship: checks that mislead | Green when nothing ran, red for no fault, a gate that lets the case through | The body shows the wrong verdict |
| Ship: consumer bugs | A `Bug` whose `## Consumer impact` is not `None` | Read the section, not the title |
| Close now | Finished, or its condition now holds | A merged pull request or a passing run you opened |
| Dashboards | Type `Dashboard` | Not work, never parked |
| Park | Everything else | By theme, each with a reopen event |

A bug in this repository's own tests or tooling is parked, unless it makes a check mislead.

## Park by theme

Name five to eight themes from the titles, such as a new site, onboarding, new options, spikes, agent tooling or
refactors. Each theme has one reopen event that someone would notice: "a consumer asks", "an onboarding needs it", "it causes
a failure". "Later" is not an event.

List the High ones parked in a sentence of their own, with one line on what each loses.

## Why the list grows

Give the counts, then the sources you can see in the titles and bodies: findings turned into issues, Features started while
others are open, workflows that file on their own, no exit except doing or refusing. Say it is a reading, not a measured
cause.

Propose at most three rules. A rule must say what is no longer filed.

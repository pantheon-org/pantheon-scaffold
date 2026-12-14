# Backlog

The open issues, ordered by priority, then effort, then age. Rendered on 2026-12-14 from the
tracker by `cargo run -p scaffold-release -- backlog render --write`. The labels on the issues
are the source of truth: edit an issue, then render this page again. 37 open,
0 missing a label. An issue closed as not planned names either a `Not-doing: <id>`
entry in [the not-doing record](not-doing.md) or a `Superseded-by: #<issue>`, and `backlog check`
fails one that names neither.

## priority: now (6)

| Issue | Effort | Opened | Title |
|---|---|---|---|
| [#304](https://github.com/pantheon-org/pantheon-scaffold/issues/304) | effort: small | 2026-12-14 | feat(package): publish a release that has options.ecosystem |
| [#331](https://github.com/pantheon-org/pantheon-scaffold/issues/331) | effort: small | 2026-12-14 | feat(agents): make telling the other live sessions part of the flow |
| [#303](https://github.com/pantheon-org/pantheon-scaffold/issues/303) | effort: half-day | 2026-12-14 | fix(doctor): say the verdict is unknown instead of false when the package predates the runner |
| [#330](https://github.com/pantheon-org/pantheon-scaffold/issues/330) | effort: half-day | 2026-12-14 | feat(triage): give a finding a second exit, closed as not planned with a not-doing entry |
| [#211](https://github.com/pantheon-org/pantheon-scaffold/issues/211) | effort: days | 2026-12-04 | audit-skill Builtin: fail only when the pull request makes the skill worse |
| [#332](https://github.com/pantheon-org/pantheon-scaffold/issues/332) | effort: days | 2026-12-14 | feat(handover): keep an interrupted session's work in a note the next session can pick up |

## priority: next (8)

| Issue | Effort | Opened | Title |
|---|---|---|---|
| [#209](https://github.com/pantheon-org/pantheon-scaffold/issues/209) | effort: half-day | 2026-12-04 | Add a no-cache-files Builtin that fails when a cache folder is tracked |
| [#228](https://github.com/pantheon-org/pantheon-scaffold/issues/228) | effort: half-day | 2026-12-06 | Enforce the B floor on this repository's own .agents/skills in a hook and in CI |
| [#269](https://github.com/pantheon-org/pantheon-scaffold/issues/269) | effort: half-day | 2026-12-07 | test(core): add property-based tests with quickcheck |
| [#305](https://github.com/pantheon-org/pantheon-scaffold/issues/305) | effort: half-day | 2026-12-14 | docs(adr): default releaseAutomerge to always |
| [#306](https://github.com/pantheon-org/pantheon-scaffold/issues/306) | effort: half-day | 2026-12-14 | docs(adr): decide action pinning between gh actions-lock and the package's SHA pins |
| [#325](https://github.com/pantheon-org/pantheon-scaffold/issues/325) | effort: half-day | 2026-12-14 | feat(agents): add an issue skill that sets the type, priority and effort at filing time |
| [#206](https://github.com/pantheon-org/pantheon-scaffold/issues/206) | effort: days | 2026-12-03 | Trigger each workflow from the files it can be affected by, not from every pull request |
| [#327](https://github.com/pantheon-org/pantheon-scaffold/issues/327) | effort: days | 2026-12-14 | Require a pull request to name an issue, in the description and in the branch |

## priority: later (23)

| Issue | Effort | Opened | Title |
|---|---|---|---|
| [#240](https://github.com/pantheon-org/pantheon-scaffold/issues/240) | effort: small | 2026-12-06 | Add a secrets Builtin that scans staged and pushed commits for committed credentials with betterleaks and kingfisher |
| [#310](https://github.com/pantheon-org/pantheon-scaffold/issues/310) | effort: small | 2026-12-14 | fix(builtin): add the gitignore entries every repository adds by hand |
| [#311](https://github.com/pantheon-org/pantheon-scaffold/issues/311) | effort: small | 2026-12-14 | fix(builtin): carry the rust-toolchain.toml comment that explains the pin |
| [#313](https://github.com/pantheon-org/pantheon-scaffold/issues/313) | effort: small | 2026-12-14 | docs: record why .agnix.toml stays a Preset |
| [#190](https://github.com/pantheon-org/pantheon-scaffold/issues/190) | effort: half-day | 2026-12-03 | release-please under another workflow file name breaks the Dependabot exclusion and Presets |
| [#237](https://github.com/pantheon-org/pantheon-scaffold/issues/237) | effort: half-day | 2026-12-06 | spike: what Mode::Executable means on Windows |
| [#309](https://github.com/pantheon-org/pantheon-scaffold/issues/309) | effort: half-day | 2026-12-14 | fix(builtin): render plumber.yaml's trusted sources from the ecosystem |
| [#312](https://github.com/pantheon-org/pantheon-scaffold/issues/312) | effort: half-day | 2026-12-14 | docs(adr): decide whether the release-please and release split is the Builtin's shape |
| [#318](https://github.com/pantheon-org/pantheon-scaffold/issues/318) | effort: half-day | 2026-12-14 | docs: add the runbook for setting up the pantheon-org/estate Project |
| [#187](https://github.com/pantheon-org/pantheon-scaffold/issues/187) | effort: days | 2026-12-03 | Support Renovate as the dependency updater |
| [#188](https://github.com/pantheon-org/pantheon-scaffold/issues/188) | effort: days | 2026-12-03 | Support gh actions-lock: a verify workflow, and regenerate the lock on upgrade |
| [#212](https://github.com/pantheon-org/pantheon-scaffold/issues/212) | effort: days | 2026-12-04 | Add a CodeQL Builtin for the TypeScript and Python ecosystems |
| [#229](https://github.com/pantheon-org/pantheon-scaffold/issues/229) | effort: days | 2026-12-06 | Add a scorecard Builtin that runs OpenSSF Scorecard on a schedule |
| [#235](https://github.com/pantheon-org/pantheon-scaffold/issues/235) | effort: days | 2026-12-06 | release Builtin has no Windows target, so Windows binaries need a hand-written release.yml |
| [#236](https://github.com/pantheon-org/pantheon-scaffold/issues/236) | effort: days | 2026-12-06 | The runner has no Windows build, and its permission code does not compile there |
| [#291](https://github.com/pantheon-org/pantheon-scaffold/issues/291) | effort: days | 2026-12-13 | spike: enforce readability with clippy complexity lints and the complexity crate |
| [#292](https://github.com/pantheon-org/pantheon-scaffold/issues/292) | effort: days | 2026-12-13 | spike: enforce crate layering with ArchUnitRust |
| [#301](https://github.com/pantheon-org/pantheon-scaffold/issues/301) | effort: days | 2026-12-14 | spike: consumer census of the six repositories, and the changes it asks for |
| [#307](https://github.com/pantheon-org/pantheon-scaffold/issues/307) | effort: days | 2026-12-14 | feat(options): choose dependency updates instead of rendering dependabot unconditionally |
| [#308](https://github.com/pantheon-org/pantheon-scaffold/issues/308) | effort: days | 2026-12-14 | feat(builtin): add a mutation testing Builtin for Rust and TypeScript |
| [#314](https://github.com/pantheon-org/pantheon-scaffold/issues/314) | effort: days | 2026-12-14 | feat(init): onboard thoroc/git-mirror |
| [#315](https://github.com/pantheon-org/pantheon-scaffold/issues/315) | effort: days | 2026-12-14 | feat(init): onboard thoroc/all-lights-green |
| [#317](https://github.com/pantheon-org/pantheon-scaffold/issues/317) | effort: days | 2026-12-14 | feat: publish the consumer report as a Pages site from this repository |

# Backlog

The open issues, ordered by priority, then effort, then age. Rendered on 2026-12-14 from the
tracker by `cargo run -p scaffold-release -- backlog render --write`. The `Priority` and `Effort`
fields on the issues are the source of truth: edit an issue, then render this page again.
47 open, 0 missing a field.

## Urgent (4)

| Issue | Type | Effort | Opened | Title |
|---|---|---|---|---|
| [#304](https://github.com/pantheon-org/pantheon-scaffold/issues/304) | Feature | Low | 2026-12-14 | feat(package): publish a release that has options.ecosystem |
| [#352](https://github.com/pantheon-org/pantheon-scaffold/issues/352) | Feature | Low | 2026-12-14 | feat(issue-types): create the three custom types and type the issues that map to them |
| [#211](https://github.com/pantheon-org/pantheon-scaffold/issues/211) | Feature | High | 2026-12-04 | audit-skill Builtin: fail only when the pull request makes the skill worse |
| [#340](https://github.com/pantheon-org/pantheon-scaffold/issues/340) | Feature | High | 2026-12-14 | feat(triage): record kind, priority and effort in native issue types and fields |

## High (18)

| Issue | Type | Effort | Opened | Title |
|---|---|---|---|---|
| [#342](https://github.com/pantheon-org/pantheon-scaffold/issues/342) | Feature | Low | 2026-12-14 | Cache the cargo-deny binary instead of compiling it on every run |
| [#346](https://github.com/pantheon-org/pantheon-scaffold/issues/346) | Feature | Low | 2026-12-14 | Drop the stored backlog page and keep the check |
| [#350](https://github.com/pantheon-org/pantheon-scaffold/issues/350) | Feature | Low | 2026-12-14 | Make an agent start from the fetched origin/main and ask before an irreversible action |
| [#209](https://github.com/pantheon-org/pantheon-scaffold/issues/209) | Feature | Medium | 2026-12-04 | Add a no-cache-files Builtin that fails when a cache folder is tracked |
| [#228](https://github.com/pantheon-org/pantheon-scaffold/issues/228) | Feature | Medium | 2026-12-06 | Enforce the B floor on this repository's own .agents/skills in a hook and in CI |
| [#269](https://github.com/pantheon-org/pantheon-scaffold/issues/269) | Task | Medium | 2026-12-07 | test(core): add property-based tests with quickcheck |
| [#305](https://github.com/pantheon-org/pantheon-scaffold/issues/305) | Task | Medium | 2026-12-14 | docs(adr): default releaseAutomerge to always |
| [#306](https://github.com/pantheon-org/pantheon-scaffold/issues/306) | — | Medium | 2026-12-14 | docs(adr): decide action pinning between gh actions-lock and the package's SHA pins |
| [#325](https://github.com/pantheon-org/pantheon-scaffold/issues/325) | Feature | Medium | 2026-12-14 | feat(agents): add an issue skill that sets the type, priority and effort at filing time |
| [#335](https://github.com/pantheon-org/pantheon-scaffold/issues/335) | Feature | Medium | 2026-12-14 | spike: gate a pull request on meeting the ticket it closes |
| [#337](https://github.com/pantheon-org/pantheon-scaffold/issues/337) | Feature | Medium | 2026-12-14 | feat(init): onboard pantheon-org/claude-code-personalities |
| [#341](https://github.com/pantheon-org/pantheon-scaffold/issues/341) | Feature | Medium | 2026-12-14 | fix(release): merge a rebased release PR in the same run instead of a week later |
| [#344](https://github.com/pantheon-org/pantheon-scaffold/issues/344) | Feature | Medium | 2026-12-14 | Block a push when origin/main changed a file this branch also touches |
| [#347](https://github.com/pantheon-org/pantheon-scaffold/issues/347) | Feature | Medium | 2026-12-14 | Add a link check that fails on a broken link in the docs |
| [#348](https://github.com/pantheon-org/pantheon-scaffold/issues/348) | Feature | Medium | 2026-12-14 | Gate the auto-merged release pull request on the files it changes |
| [#349](https://github.com/pantheon-org/pantheon-scaffold/issues/349) | Feature | Medium | 2026-12-14 | Check the pull request template's sections, not only the issue line |
| [#206](https://github.com/pantheon-org/pantheon-scaffold/issues/206) | Feature | High | 2026-12-03 | Trigger each workflow from the files it can be affected by, not from every pull request |
| [#336](https://github.com/pantheon-org/pantheon-scaffold/issues/336) | Feature | High | 2026-12-14 | refactor(handover): bring the plugin into line with the TypeScript standards |

## Low (25)

| Issue | Type | Effort | Opened | Title |
|---|---|---|---|---|
| [#240](https://github.com/pantheon-org/pantheon-scaffold/issues/240) | Feature | Low | 2026-12-06 | Add a secrets Builtin that scans staged and pushed commits for committed credentials with betterleaks and kingfisher |
| [#310](https://github.com/pantheon-org/pantheon-scaffold/issues/310) | Bug | Low | 2026-12-14 | fix(builtin): add the gitignore entries every repository adds by hand |
| [#311](https://github.com/pantheon-org/pantheon-scaffold/issues/311) | Bug | Low | 2026-12-14 | fix(builtin): carry the rust-toolchain.toml comment that explains the pin |
| [#313](https://github.com/pantheon-org/pantheon-scaffold/issues/313) | — | Low | 2026-12-14 | docs: record why .agnix.toml stays a Preset |
| [#190](https://github.com/pantheon-org/pantheon-scaffold/issues/190) | Feature | Medium | 2026-12-03 | release-please under another workflow file name breaks the Dependabot exclusion and Presets |
| [#237](https://github.com/pantheon-org/pantheon-scaffold/issues/237) | — | Medium | 2026-12-06 | spike: what Mode::Executable means on Windows |
| [#309](https://github.com/pantheon-org/pantheon-scaffold/issues/309) | Bug | Medium | 2026-12-14 | fix(builtin): render plumber.yaml's trusted sources from the ecosystem |
| [#312](https://github.com/pantheon-org/pantheon-scaffold/issues/312) | — | Medium | 2026-12-14 | docs(adr): decide whether the release-please and release split is the Builtin's shape |
| [#318](https://github.com/pantheon-org/pantheon-scaffold/issues/318) | — | Medium | 2026-12-14 | docs: add the runbook for setting up the pantheon-org/estate Project |
| [#345](https://github.com/pantheon-org/pantheon-scaffold/issues/345) | Feature | Medium | 2026-12-14 | Record a repeated review finding as a clippy ban with a witness test |
| [#187](https://github.com/pantheon-org/pantheon-scaffold/issues/187) | Feature | High | 2026-12-03 | Support Renovate as the dependency updater |
| [#188](https://github.com/pantheon-org/pantheon-scaffold/issues/188) | Feature | High | 2026-12-03 | Support gh actions-lock: a verify workflow, and regenerate the lock on upgrade |
| [#212](https://github.com/pantheon-org/pantheon-scaffold/issues/212) | Feature | High | 2026-12-04 | Add a CodeQL Builtin for the TypeScript and Python ecosystems |
| [#229](https://github.com/pantheon-org/pantheon-scaffold/issues/229) | Feature | High | 2026-12-06 | Add a scorecard Builtin that runs OpenSSF Scorecard on a schedule |
| [#235](https://github.com/pantheon-org/pantheon-scaffold/issues/235) | Feature | High | 2026-12-06 | release Builtin has no Windows target, so Windows binaries need a hand-written release.yml |
| [#236](https://github.com/pantheon-org/pantheon-scaffold/issues/236) | Feature | High | 2026-12-06 | The runner has no Windows build, and its permission code does not compile there |
| [#291](https://github.com/pantheon-org/pantheon-scaffold/issues/291) | — | High | 2026-12-13 | spike: enforce readability with clippy complexity lints and the complexity crate |
| [#292](https://github.com/pantheon-org/pantheon-scaffold/issues/292) | — | High | 2026-12-13 | spike: enforce crate layering with ArchUnitRust |
| [#301](https://github.com/pantheon-org/pantheon-scaffold/issues/301) | Task | High | 2026-12-14 | spike: consumer census of the six repositories, and the changes it asks for |
| [#307](https://github.com/pantheon-org/pantheon-scaffold/issues/307) | Feature | High | 2026-12-14 | feat(options): choose dependency updates instead of rendering dependabot unconditionally |
| [#308](https://github.com/pantheon-org/pantheon-scaffold/issues/308) | Feature | High | 2026-12-14 | feat(builtin): add a mutation testing Builtin for Rust and TypeScript |
| [#314](https://github.com/pantheon-org/pantheon-scaffold/issues/314) | Feature | High | 2026-12-14 | feat(init): onboard thoroc/git-mirror |
| [#315](https://github.com/pantheon-org/pantheon-scaffold/issues/315) | Feature | High | 2026-12-14 | feat(init): onboard thoroc/all-lights-green |
| [#317](https://github.com/pantheon-org/pantheon-scaffold/issues/317) | Feature | High | 2026-12-14 | feat: publish the consumer report as a Pages site from this repository |
| [#343](https://github.com/pantheon-org/pantheon-scaffold/issues/343) | Feature | High | 2026-12-14 | Add a file-size ratchet Builtin that fails when a changed file grows past its limit |

# Changelog

## [0.9.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.8.0...v0.9.0) (2026-12-21)


### ⚠ BREAKING CHANGES

* **pkl:** run betterleaks as a pre-commit step and add secretScanners ([#666](https://github.com/pantheon-org/pantheon-scaffold/issues/666))

### Features

* **backlog:** list issues with a matching remote branch as in progress ([#662](https://github.com/pantheon-org/pantheon-scaffold/issues/662)) ([0eded4a](https://github.com/pantheon-org/pantheon-scaffold/commit/0eded4a28391412b360feb1d5c941632559051b3))
* **bdd:** run acceptance criteria as Gherkin scenarios in an opt-in builtin ([#670](https://github.com/pantheon-org/pantheon-scaffold/issues/670)) ([c44715a](https://github.com/pantheon-org/pantheon-scaffold/commit/c44715a7e90d5b6a32b3502c9fc36e8678b6bdee)), refs [#663](https://github.com/pantheon-org/pantheon-scaffold/issues/663)
* **migrate:** report the files a replaced workflow leaves orphaned ([#673](https://github.com/pantheon-org/pantheon-scaffold/issues/673)) ([5a0e316](https://github.com/pantheon-org/pantheon-scaffold/commit/5a0e316d50c57313761bc41d42ccd32b40395eeb))
* **migrate:** seed the release files from the repository's release history ([#665](https://github.com/pantheon-org/pantheon-scaffold/issues/665)) ([cb0ce0e](https://github.com/pantheon-org/pantheon-scaffold/commit/cb0ce0e92104f37155e4a5677af2f3cc58e94483))
* **pkl:** add an opt-in codeql builtin for typescript, python and go ([#667](https://github.com/pantheon-org/pantheon-scaffold/issues/667)) ([a3bd5cf](https://github.com/pantheon-org/pantheon-scaffold/commit/a3bd5cf397978bc1b1ce781fe41211cfc5904628))
* **pkl:** run betterleaks as a pre-commit step and add secretScanners ([#666](https://github.com/pantheon-org/pantheon-scaffold/issues/666)) ([eb14ed0](https://github.com/pantheon-org/pantheon-scaffold/commit/eb14ed0f486cf372d5d6feb0812fb7988c70771f))

## [0.8.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.7.0...v0.8.0) (2026-12-20)


### ⚠ BREAKING CHANGES

* **release:** dry-run the release build on the release pull request in a repository with a binary ([#647](https://github.com/pantheon-org/pantheon-scaffold/issues/647))
* **renovate:** run renovate in full mode and pin its dependency dashboard ([#601](https://github.com/pantheon-org/pantheon-scaffold/issues/601))

### Features

* **ci:** comment the audit grade and eval state of each skill a pull request changes ([#642](https://github.com/pantheon-org/pantheon-scaffold/issues/642)) ([6154dbe](https://github.com/pantheon-org/pantheon-scaffold/commit/6154dbe550a7c1a2d9db97115cf663c9e917985c))
* **hooks:** run the docs drift check before the push ([#654](https://github.com/pantheon-org/pantheon-scaffold/issues/654)) ([0e14eb7](https://github.com/pantheon-org/pantheon-scaffold/commit/0e14eb73c4964883ea4da8d61b75f7ecfe9f53b5))
* **issue-forms:** say that a spike concludes in an ADR, a follow-up issue, or both ([#633](https://github.com/pantheon-org/pantheon-scaffold/issues/633)) ([2855221](https://github.com/pantheon-org/pantheon-scaffold/commit/2855221e1347368e777b9fa43ac51cc3ef4ceadd)), refs [#632](https://github.com/pantheon-org/pantheon-scaffold/issues/632)
* **mise:** lock windows-x64 when options.windows is on ([#653](https://github.com/pantheon-org/pantheon-scaffold/issues/653)) ([4a2d9ae](https://github.com/pantheon-org/pantheon-scaffold/commit/4a2d9ae064d55bd5d341149323eaa1a9bf359e04))
* **pr-agent:** add OpenCode Go as the primary LLM provider ([#600](https://github.com/pantheon-org/pantheon-scaffold/issues/600)) ([88d3bd5](https://github.com/pantheon-org/pantheon-scaffold/commit/88d3bd5b9c93c9beee83d300fbd865042ccdcc84)), refs [#588](https://github.com/pantheon-org/pantheon-scaffold/issues/588)
* **pr-agent:** print the model and provider that wrote each comment ([#652](https://github.com/pantheon-org/pantheon-scaffold/issues/652)) ([70fbb0e](https://github.com/pantheon-org/pantheon-scaffold/commit/70fbb0ebef32ea83669f16a6fbef38a1cc2d48ae))
* **pr-agent:** set the model from the PR_AGENT_MODEL variable ([#608](https://github.com/pantheon-org/pantheon-scaffold/issues/608)) ([6dc214e](https://github.com/pantheon-org/pantheon-scaffold/commit/6dc214e9c3ca756eae4d901b0b1882205de20e25))
* **release-bump:** re-run a cancelled check once before leaving the bump pull request open ([#603](https://github.com/pantheon-org/pantheon-scaffold/issues/603)) ([e91307b](https://github.com/pantheon-org/pantheon-scaffold/commit/e91307b85340543eba7e0efe48381898019dfe8d)), refs [#602](https://github.com/pantheon-org/pantheon-scaffold/issues/602)
* **release:** build a Windows binary in the release when options.windowsBinary is on ([#655](https://github.com/pantheon-org/pantheon-scaffold/issues/655)) ([7ea5064](https://github.com/pantheon-org/pantheon-scaffold/commit/7ea5064aa4b526f2abc33dbed1e9fc710d59feb0))
* **release:** build and smoke-test windows-x64 in the release matrix ([#651](https://github.com/pantheon-org/pantheon-scaffold/issues/651)) ([a9d47c5](https://github.com/pantheon-org/pantheon-scaffold/commit/a9d47c5eeaeabde25e8ff16b4d2993bec48cbfa6))
* **release:** dry-run the release build on the release pull request in a repository with a binary ([#647](https://github.com/pantheon-org/pantheon-scaffold/issues/647)) ([04a0cf8](https://github.com/pantheon-org/pantheon-scaffold/commit/04a0cf8788bef14e15e195b5a0e02a7c09527645))
* **render:** warn about a file with the wrong index mode ([#648](https://github.com/pantheon-org/pantheon-scaffold/issues/648)) ([001e1b2](https://github.com/pantheon-org/pantheon-scaffold/commit/001e1b2676e84ab33364b3718639b94f243d3c77))
* **renovate:** run renovate in full mode and pin its dependency dashboard ([#601](https://github.com/pantheon-org/pantheon-scaffold/issues/601)) ([9cb2ec3](https://github.com/pantheon-org/pantheon-scaffold/commit/9cb2ec31f0537b0564cf93ca1926e6066defab02)), refs [#435](https://github.com/pantheon-org/pantheon-scaffold/issues/435)


### Bug Fixes

* **check:** read CRLF as LF when comparing owned files on Windows ([#650](https://github.com/pantheon-org/pantheon-scaffold/issues/650)) ([b9dd173](https://github.com/pantheon-org/pantheon-scaffold/commit/b9dd17380c4f69633558ad51366f4a841569d24b))

## [0.7.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.6.1...v0.7.0) (2026-12-18)


### ⚠ BREAKING CHANGES

* **options:** default releaseAutomerge to always and pin existing consumers on upgrade ([#538](https://github.com/pantheon-org/pantheon-scaffold/issues/538))
* **workflows:** gate required checks on changed paths ([#562](https://github.com/pantheon-org/pantheon-scaffold/issues/562))

### Features

* **adoption:** show the rendered page on the adoption reports issue ([#565](https://github.com/pantheon-org/pantheon-scaffold/issues/565)) ([d3a00c0](https://github.com/pantheon-org/pantheon-scaffold/commit/d3a00c0de48631b304d9ae762967d1b6bb53cdca))
* **backlog:** show type and effort as coloured pills ([#573](https://github.com/pantheon-org/pantheon-scaffold/issues/573)) ([221a7c1](https://github.com/pantheon-org/pantheon-scaffold/commit/221a7c1ad8b93e566719ccb5c021b5521be50cc0))
* **manifest:** record which Builtin renders each file ([#587](https://github.com/pantheon-org/pantheon-scaffold/issues/587)) ([65eaf8a](https://github.com/pantheon-org/pantheon-scaffold/commit/65eaf8a2ae75f4d2e3454f8ac6c81fe87f2b49e7))
* **options:** default releaseAutomerge to always and pin existing consumers on upgrade ([#538](https://github.com/pantheon-org/pantheon-scaffold/issues/538)) ([96da6a8](https://github.com/pantheon-org/pantheon-scaffold/commit/96da6a81d260595d22c7d7bbe1395f97345d59bb))
* **pkl:** add the rust-complexity builtin and adopt its limits ([#566](https://github.com/pantheon-org/pantheon-scaffold/issues/566)) ([d069538](https://github.com/pantheon-org/pantheon-scaffold/commit/d069538191960e0e384f7416a6d09970ea30eaa9))
* **pkl:** label pull requests that have a merge conflict ([#575](https://github.com/pantheon-org/pantheon-scaffold/issues/575)) ([d6df158](https://github.com/pantheon-org/pantheon-scaffold/commit/d6df1583291bf81261660fe2d8f3d72aed55410c))
* **release:** promote a release automatically once its verify jobs pass ([#560](https://github.com/pantheon-org/pantheon-scaffold/issues/560)) ([d097ebe](https://github.com/pantheon-org/pantheon-scaffold/commit/d097ebeae83f81a6e608b2c11a179c89edb292d2)), refs [#528](https://github.com/pantheon-org/pantheon-scaffold/issues/528)
* **workflows:** gate required checks on changed paths ([#562](https://github.com/pantheon-org/pantheon-scaffold/issues/562)) ([fbedaba](https://github.com/pantheon-org/pantheon-scaffold/commit/fbedaba9a16a0b3f8f56fcbd0b85ec4de7e371a3))


### Bug Fixes

* **adoption:** report which Builtins render, not only which are loaded ([#581](https://github.com/pantheon-org/pantheon-scaffold/issues/581)) ([ba0abc7](https://github.com/pantheon-org/pantheon-scaffold/commit/ba0abc7ef0bc342ef5e7be3b9b7cc264aa075e3a))
* **migrate:** detect the skill a repository ships and set skills ([#582](https://github.com/pantheon-org/pantheon-scaffold/issues/582)) ([ec59843](https://github.com/pantheon-org/pantheon-scaffold/commit/ec598431c67c1fe757a15d813b3388ccac3191dd))

## [0.6.1](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.6.0...v0.6.1) (2026-12-18)


### Features

* **census:** keep the consumer adoption history from pushed reports ([#547](https://github.com/pantheon-org/pantheon-scaffold/issues/547)) ([06eef77](https://github.com/pantheon-org/pantheon-scaffold/commit/06eef77e9f2f4fccdc1ffcc80f61d7c0d818cc7b))
* **telemetry:** add an opt-in builtin that reports a consumer's onboarding ([#552](https://github.com/pantheon-org/pantheon-scaffold/issues/552)) ([6df3d5c](https://github.com/pantheon-org/pantheon-scaffold/commit/6df3d5cce703316c63d9eb8dfb0b27645cc3c5e8))
* **telemetry:** report through a verifier that checks the job's OIDC token ([#555](https://github.com/pantheon-org/pantheon-scaffold/issues/555)) ([2aaecc4](https://github.com/pantheon-org/pantheon-scaffold/commit/2aaecc4d7f78d8ac4ef20f96f87fa955b7627d63))


### Bug Fixes

* **ci:** block the release merge while main ci is red ([#554](https://github.com/pantheon-org/pantheon-scaffold/issues/554)) ([c757aba](https://github.com/pantheon-org/pantheon-scaffold/commit/c757aba7398f3e4298d8563684738cb2f69594d6))

## [0.6.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.5.2...v0.6.0) (2026-12-17)


### ⚠ BREAKING CHANGES

* **builtins:** generate the mise, agnix and cargo-deny configs in Pkl ([#505](https://github.com/pantheon-org/pantheon-scaffold/issues/505))
* **builtins:** generate the YAML and JSON tool configs in Pkl ([#503](https://github.com/pantheon-org/pantheon-scaffold/issues/503))
* **builtins:** generate the issue-forms and hk configs in Pkl ([#504](https://github.com/pantheon-org/pantheon-scaffold/issues/504))
* **builtins:** generate the toolchain, rumdl, release and secrets configs in Pkl ([#502](https://github.com/pantheon-org/pantheon-scaffold/issues/502))
* **pkl:** add the no-cache-files builtin ([#405](https://github.com/pantheon-org/pantheon-scaffold/issues/405))

### Features

* **audit-skill:** fail the skill audit only when a change makes the grade worse ([#381](https://github.com/pantheon-org/pantheon-scaffold/issues/381)) ([36c316b](https://github.com/pantheon-org/pantheon-scaffold/commit/36c316b7d13d074ab51588ce5bcc9806586cb567))
* **builtins:** add Biome and markdownlint Builtins ([#495](https://github.com/pantheon-org/pantheon-scaffold/issues/495)) ([5c6df59](https://github.com/pantheon-org/pantheon-scaffold/commit/5c6df59e9841fc369058b67589976268d9dc92d0))
* **cargo-deny:** cache the cargo-deny binary between runs ([#375](https://github.com/pantheon-org/pantheon-scaffold/issues/375)) ([1b3b4d4](https://github.com/pantheon-org/pantheon-scaffold/commit/1b3b4d47bc92f35977b7ea900f30c17e1cca0022))
* **cli:** adopt usage-rs for the runner and release tools ([#501](https://github.com/pantheon-org/pantheon-scaffold/issues/501)) ([37e560c](https://github.com/pantheon-org/pantheon-scaffold/commit/37e560c8876750c862342b3540c2e47ef06da798))
* **issue-forms:** require a consumer-impact answer on issues and pull requests ([#403](https://github.com/pantheon-org/pantheon-scaffold/issues/403)) ([50a61a1](https://github.com/pantheon-org/pantheon-scaffold/commit/50a61a1b7de8bf149a50ae341c21184226018ac5))
* **issues:** require acceptance criteria and conditions of satisfaction ([#522](https://github.com/pantheon-org/pantheon-scaffold/issues/522)) ([b7dc677](https://github.com/pantheon-org/pantheon-scaffold/commit/b7dc6771f40d8151fb74e490d8127b40467d1af2))
* **migrate:** choose keep or overwrite per drifted file ([#442](https://github.com/pantheon-org/pantheon-scaffold/issues/442)) ([79031c9](https://github.com/pantheon-org/pantheon-scaffold/commit/79031c9fb9520155c9880c76042fd0e71a786172))
* **migrate:** honor the linter a repository already uses ([#489](https://github.com/pantheon-org/pantheon-scaffold/issues/489)) ([32e7a29](https://github.com/pantheon-org/pantheon-scaffold/commit/32e7a292dc3fbdd234e14392cd6c96fcf347455c))
* **migrate:** move a root renovate.json5 into a Preset ([#440](https://github.com/pantheon-org/pantheon-scaffold/issues/440)) ([260f967](https://github.com/pantheon-org/pantheon-scaffold/commit/260f967f05d9304121afad394ede28c30d132e92))
* **pkl:** add a scorecard builtin that runs openssf scorecard weekly ([#385](https://github.com/pantheon-org/pantheon-scaffold/issues/385)) ([7aac38f](https://github.com/pantheon-org/pantheon-scaffold/commit/7aac38f4aa24a445ca4d29bcb0cf3d8dae85c572)), refs [#229](https://github.com/pantheon-org/pantheon-scaffold/issues/229)
* **pkl:** add an idiomatic rust rule and the opt-in rust-idioms builtin ([#433](https://github.com/pantheon-org/pantheon-scaffold/issues/433)) ([fe16736](https://github.com/pantheon-org/pantheon-scaffold/commit/fe1673658e1160d34ada48986403dbc4a032fed0))
* **pkl:** add the no-cache-files builtin ([#405](https://github.com/pantheon-org/pantheon-scaffold/issues/405)) ([777ea1e](https://github.com/pantheon-org/pantheon-scaffold/commit/777ea1e8f737398a41d828e14703c7a7eed79d9c))
* **pkl:** cancel the run when a job fails ([#422](https://github.com/pantheon-org/pantheon-scaffold/issues/422)) ([34d89bc](https://github.com/pantheon-org/pantheon-scaffold/commit/34d89bccce203c928457c54d4e859d3f66ff9603))
* **pkl:** keep the backlog order in one pinned issue ([#408](https://github.com/pantheon-org/pantheon-scaffold/issues/408)) ([409ef0e](https://github.com/pantheon-org/pantheon-scaffold/commit/409ef0ec7fc962596550508779b3bababd1e80b2))
* **pkl:** refuse a push when origin/main changed a file the branch changes ([#434](https://github.com/pantheon-org/pantheon-scaffold/issues/434)) ([7d8eff8](https://github.com/pantheon-org/pantheon-scaffold/commit/7d8eff8a01bdb6aae33edc5ae65dac58cd53ccd4)), refs [#344](https://github.com/pantheon-org/pantheon-scaffold/issues/344)
* **pr-issue:** check the pull request template's sections, not only the issue line ([#402](https://github.com/pantheon-org/pantheon-scaffold/issues/402)) ([4218170](https://github.com/pantheon-org/pantheon-scaffold/commit/421817019a04013e51774b8de5c63451834a7747))
* **release-automerge:** refuse a release pr that changes files release-please does not write ([#383](https://github.com/pantheon-org/pantheon-scaffold/issues/383)) ([bdadb54](https://github.com/pantheon-org/pantheon-scaffold/commit/bdadb54e66efd116ec6e37e13beb7a68a468c837)), refs [#348](https://github.com/pantheon-org/pantheon-scaffold/issues/348)
* **release:** check the verified dates of pinned tools ([#517](https://github.com/pantheon-org/pantheon-scaffold/issues/517)) ([b1c4a1d](https://github.com/pantheon-org/pantheon-scaffold/commit/b1c4a1df0b3bd8e4be9e3734cb18380220da131f))
* **rust:** enforce the error and panic doc lints ([#470](https://github.com/pantheon-org/pantheon-scaffold/issues/470)) ([220db9e](https://github.com/pantheon-org/pantheon-scaffold/commit/220db9eb31339f341b9f631c69d80d7015a42672))
* **skills:** add a work-issue skill for the issue lifecycle ([#444](https://github.com/pantheon-org/pantheon-scaffold/issues/444)) ([0496e1a](https://github.com/pantheon-org/pantheon-scaffold/commit/0496e1a3e42b2d9fcfdf529ca21fff8e7369211e))
* **skills:** add four-reviewer spike review skill ([#473](https://github.com/pantheon-org/pantheon-scaffold/issues/473)) ([dc1f7ae](https://github.com/pantheon-org/pantheon-scaffold/commit/dc1f7ae6fc79c322e25b5fe43c45977f3d352d9a))
* **skill:** ship a skill that walks an agent through a migration ([#475](https://github.com/pantheon-org/pantheon-scaffold/issues/475)) ([35874fc](https://github.com/pantheon-org/pantheon-scaffold/commit/35874fc8e277dbab3f7110c0332b5e4ad4f02110))


### Bug Fixes

* **backlog:** ignore Renovate's Dependency Dashboard ([#516](https://github.com/pantheon-org/pantheon-scaffold/issues/516)) ([eae40a1](https://github.com/pantheon-org/pantheon-scaffold/commit/eae40a184723df0ba8aa2fe26eee976c63659e94))
* **migrate:** keep backslashes intact when a Renovate rule moves into a Preset ([#480](https://github.com/pantheon-org/pantheon-scaffold/issues/480)) ([473ff5c](https://github.com/pantheon-org/pantheon-scaffold/commit/473ff5cb7d44aa6ee937b7b94bd1442ffc17f152)), refs [#478](https://github.com/pantheon-org/pantheon-scaffold/issues/478)
* **notify:** exclude archived sessions from session notices ([#492](https://github.com/pantheon-org/pantheon-scaffold/issues/492)) ([5b6d377](https://github.com/pantheon-org/pantheon-scaffold/commit/5b6d3772d57bcfbff7572195fc1d33564a72fdf4))
* **pkl:** keep renovate off test fixtures and archive ([#450](https://github.com/pantheon-org/pantheon-scaffold/issues/450)) ([7bc10b7](https://github.com/pantheon-org/pantheon-scaffold/commit/7bc10b76a9aa8edef087b86b8c2ea81bce7e5657))
* **renovate:** keep renovate off test dependencies ([#464](https://github.com/pantheon-org/pantheon-scaffold/issues/464)) ([b053108](https://github.com/pantheon-org/pantheon-scaffold/commit/b053108fe2c4f30cebe8d18d8bec487548d73b15))
* **skills:** disambiguate the review skills and their handoffs ([#479](https://github.com/pantheon-org/pantheon-scaffold/issues/479)) ([e8b63e1](https://github.com/pantheon-org/pantheon-scaffold/commit/e8b63e1dc340f18b28ea12d7cc11191b525e8d8a))


### Code Refactoring

* **builtins:** generate the issue-forms and hk configs in Pkl ([#504](https://github.com/pantheon-org/pantheon-scaffold/issues/504)) ([7ead664](https://github.com/pantheon-org/pantheon-scaffold/commit/7ead664cdace1c792fce5d19daf6f1e24d156ce5)), refs [#500](https://github.com/pantheon-org/pantheon-scaffold/issues/500)
* **builtins:** generate the mise, agnix and cargo-deny configs in Pkl ([#505](https://github.com/pantheon-org/pantheon-scaffold/issues/505)) ([6d0b074](https://github.com/pantheon-org/pantheon-scaffold/commit/6d0b0749d6447b7e3096747f8eea5f1cfb42ef2a))
* **builtins:** generate the toolchain, rumdl, release and secrets configs in Pkl ([#502](https://github.com/pantheon-org/pantheon-scaffold/issues/502)) ([53349c9](https://github.com/pantheon-org/pantheon-scaffold/commit/53349c991027b2b4762882957cce03a566dc10ca))
* **builtins:** generate the YAML and JSON tool configs in Pkl ([#503](https://github.com/pantheon-org/pantheon-scaffold/issues/503)) ([67603ce](https://github.com/pantheon-org/pantheon-scaffold/commit/67603ce1a81f57c015721e9a0adbed02ad8e58a3))

## [0.5.2](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.5.1...v0.5.2) (2026-12-14)


### Features

* **pkl:** add an actions-lock builtin that verifies and regenerates actions.lock ([#368](https://github.com/pantheon-org/pantheon-scaffold/issues/368)) ([feea6ca](https://github.com/pantheon-org/pantheon-scaffold/commit/feea6ca7239f2f4718fe70c6b42b9e0f690da48e))
* **pkl:** add the renovate builtin and options.updater ([#369](https://github.com/pantheon-org/pantheon-scaffold/issues/369)) ([c9b5835](https://github.com/pantheon-org/pantheon-scaffold/commit/c9b5835f281c3067cfbd29a82fb1eaa7385b076e))


### Bug Fixes

* **pkl:** bump the pr-agent image to 0.51.0-github_action ([#360](https://github.com/pantheon-org/pantheon-scaffold/issues/360)) ([c3c20f8](https://github.com/pantheon-org/pantheon-scaffold/commit/c3c20f8b13dc4b5512f0df15e1ff961eae85eb33))
* **release:** bump after a published release, and fix three builtin bugs ([#366](https://github.com/pantheon-org/pantheon-scaffold/issues/366)) ([d9daf18](https://github.com/pantheon-org/pantheon-scaffold/commit/d9daf186c7033c345aa0af256c0d4436e3833ca7))
* **release:** write the verify consumer's runner pin to .mise.toml ([#364](https://github.com/pantheon-org/pantheon-scaffold/issues/364)) ([4147aac](https://github.com/pantheon-org/pantheon-scaffold/commit/4147aac4d46d5a23d3d6cad57427e6b7c4e34e39))

## [0.5.1](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.5.0...v0.5.1) (2026-12-14)


### Features

* **agents:** add an issue skill that fills the type, axes and dependency ([#328](https://github.com/pantheon-org/pantheon-scaffold/issues/328)) ([a36ba40](https://github.com/pantheon-org/pantheon-scaffold/commit/a36ba403e0e90ba5283ecb9a576e096de5722d7c))
* **agents:** adjudicate findings and document claims, and grade skills in CI ([#289](https://github.com/pantheon-org/pantheon-scaffold/issues/289)) ([3e8a1e5](https://github.com/pantheon-org/pantheon-scaffold/commit/3e8a1e52bdf518a7e04f4234a8e8e19be56b8383))
* **ci:** warn when the README's adoption claims go stale ([#295](https://github.com/pantheon-org/pantheon-scaffold/issues/295)) ([382a19e](https://github.com/pantheon-org/pantheon-scaffold/commit/382a19e12450da22475eb3b3e47933520cb90b70))
* **handover:** keep an interrupted session's work in a note the next session can pick up ([#334](https://github.com/pantheon-org/pantheon-scaffold/issues/334)) ([25894f0](https://github.com/pantheon-org/pantheon-scaffold/commit/25894f09a7c9f2e5f716f5db1d406291da6a67ba))
* **issues:** add issue forms and render them from a Builtin ([#296](https://github.com/pantheon-org/pantheon-scaffold/issues/296)) ([8e8f56f](https://github.com/pantheon-org/pantheon-scaffold/commit/8e8f56f1a4028a2b12fe7482b4f6c8f4efb22a14))
* **pkl:** add a ctxharness builtin that reports agent-doc drift ([#280](https://github.com/pantheon-org/pantheon-scaffold/issues/280)) ([6a71ed1](https://github.com/pantheon-org/pantheon-scaffold/commit/6a71ed110efa23b724e3d4df07e0e997b896f073)), closes [#239](https://github.com/pantheon-org/pantheon-scaffold/issues/239)
* **pkl:** add a secrets builtin that scans for committed secrets ([#268](https://github.com/pantheon-org/pantheon-scaffold/issues/268)) ([c6324ce](https://github.com/pantheon-org/pantheon-scaffold/commit/c6324ce85279bba65ad19e4e0968c59304306d19))
* **pkl:** gate pull requests on naming an issue ([#333](https://github.com/pantheon-org/pantheon-scaffold/issues/333)) ([93f1c98](https://github.com/pantheon-org/pantheon-scaffold/commit/93f1c98f19357cd5ad6d9fd315c70547bd5a1161)), closes [#327](https://github.com/pantheon-org/pantheon-scaffold/issues/327)
* **plumber:** show the non-blocking findings in an issue and a pull request comment ([#249](https://github.com/pantheon-org/pantheon-scaffold/issues/249)) ([dff11a6](https://github.com/pantheon-org/pantheon-scaffold/commit/dff11a62cce812e0709465601ce10b1b44fb50eb))
* **release:** fail a not-planned close that records no outcome ([#338](https://github.com/pantheon-org/pantheon-scaffold/issues/338)) ([3d1b83d](https://github.com/pantheon-org/pantheon-scaffold/commit/3d1b83da3026523302661fc9e3a3144517760df2)), closes [#330](https://github.com/pantheon-org/pantheon-scaffold/issues/330)
* **release:** merge a rebased release PR in the same run, on a schedule a repository sets ([#357](https://github.com/pantheon-org/pantheon-scaffold/issues/357)) ([f1a0104](https://github.com/pantheon-org/pantheon-scaffold/commit/f1a0104362579605db16545e9b0f28ceee0d73ea))
* **release:** notify the other live sessions what landed ([#339](https://github.com/pantheon-org/pantheon-scaffold/issues/339)) ([c884e74](https://github.com/pantheon-org/pantheon-scaffold/commit/c884e748c017cf97fe36db6d009785a1f17745c2)), closes [#331](https://github.com/pantheon-org/pantheon-scaffold/issues/331)
* **rulesets:** check the live repository rulesets on main ([#282](https://github.com/pantheon-org/pantheon-scaffold/issues/282)) ([91cdb62](https://github.com/pantheon-org/pantheon-scaffold/commit/91cdb621827061c266777ce16f4e523ecf48b983))
* **skills:** add the pr-review-loop skill for review comments and red checks ([#354](https://github.com/pantheon-org/pantheon-scaffold/issues/354)) ([8e997da](https://github.com/pantheon-org/pantheon-scaffold/commit/8e997daaff20dbda639359b66cc973c8913b4dad))
* **triage:** rate every open issue and render the backlog page ([#326](https://github.com/pantheon-org/pantheon-scaffold/issues/326)) ([8062951](https://github.com/pantheon-org/pantheon-scaffold/commit/806295182df8aa0705f42bbe673e2d53d9c99f56))
* **triage:** record kind, priority and effort in native issue types and fields ([#351](https://github.com/pantheon-org/pantheon-scaffold/issues/351)) ([e2c4274](https://github.com/pantheon-org/pantheon-scaffold/commit/e2c4274729434ce3555f75c3d5d99a3bc5aa6695))


### Bug Fixes

* **core:** reject YAML nested past the depth limit instead of overflowing the stack ([#285](https://github.com/pantheon-org/pantheon-scaffold/issues/285)) ([4c0bc99](https://github.com/pantheon-org/pantheon-scaffold/commit/4c0bc996415f598066a9f123d86710dc360aa062))
* **doctor:** report unknown instead of invalid when the runner is newer than the package ([#329](https://github.com/pantheon-org/pantheon-scaffold/issues/329)) ([50a0e3b](https://github.com/pantheon-org/pantheon-scaffold/commit/50a0e3b5edb08e6bab1f877a05d47760ee27d587)), closes [#303](https://github.com/pantheon-org/pantheon-scaffold/issues/303)
* **pkl:** mark hk lazy so an Intel Mac can install the toolset ([#297](https://github.com/pantheon-org/pantheon-scaffold/issues/297)) ([fda16e3](https://github.com/pantheon-org/pantheon-scaffold/commit/fda16e3cd817cd5f4ad7f398a4decf292dfd6cc4))
* **release:** name the rust ecosystem in the configs verify-release writes ([#261](https://github.com/pantheon-org/pantheon-scaffold/issues/261)) ([b7e297d](https://github.com/pantheon-org/pantheon-scaffold/commit/b7e297d3f3d6c63b130d8e582ddc21eca10e573a))
* **release:** resolve the baseline scratch directory so a macOS snapshot names no host ([#286](https://github.com/pantheon-org/pantheon-scaffold/issues/286)) ([c74d406](https://github.com/pantheon-org/pantheon-scaffold/commit/c74d406f8692a07d5df2f6dd8d2e73a11b017ae1))
* **release:** wait for the release pull request's checks before automerge ([#274](https://github.com/pantheon-org/pantheon-scaffold/issues/274)) ([6e95701](https://github.com/pantheon-org/pantheon-scaffold/commit/6e95701f7b343c3ff38bf7dda2cc254ca20c83b7)), closes [#232](https://github.com/pantheon-org/pantheon-scaffold/issues/232)
* **rumdl:** make the Markdown check pass and pin the linter ([#272](https://github.com/pantheon-org/pantheon-scaffold/issues/272)) ([ec53d96](https://github.com/pantheon-org/pantheon-scaffold/commit/ec53d96e1cf859da1b7dd622dba2de68820e5304))
* **scripts:** fix four consumer script bugs ([#267](https://github.com/pantheon-org/pantheon-scaffold/issues/267)) ([4b1201b](https://github.com/pantheon-org/pantheon-scaffold/commit/4b1201b234a40aabe39cb43b577219dad0abac85))
* **scripts:** run on the bash 3.2 that macOS ships, so the shell suite passes there ([#298](https://github.com/pantheon-org/pantheon-scaffold/issues/298)) ([7758fe0](https://github.com/pantheon-org/pantheon-scaffold/commit/7758fe09715e1fae42947973eec13f767c1796a6))

## [0.5.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.4.2...v0.5.0) (2026-12-07)


### ⚠ BREAKING CHANGES

* **pkl:** add plumberMinPoints to gate the plumber job on a minimum score ([#225](https://github.com/pantheon-org/pantheon-scaffold/issues/225))
* **pkl:** keep the repository's mise.toml and own the pins in .mise.toml ([#214](https://github.com/pantheon-org/pantheon-scaffold/issues/214))
* **pkl:** add ecosystem support for non-Rust repositories ([#194](https://github.com/pantheon-org/pantheon-scaffold/issues/194))

### Features

* **cli:** add a doctor command that reports whether a scaffold.pkl is valid ([#231](https://github.com/pantheon-org/pantheon-scaffold/issues/231)) ([49d70a6](https://github.com/pantheon-org/pantheon-scaffold/commit/49d70a6b5272a833381d3a72c7efd25682b16bf3))
* **contract:** generate the schema from the Rust types and guard it against drift ([#221](https://github.com/pantheon-org/pantheon-scaffold/issues/221)) ([622eba1](https://github.com/pantheon-org/pantheon-scaffold/commit/622eba12086015a7175a3647eb666bca41b614f7))
* **conventional-commits:** start the title check on pull_request, with an option for pull_request_target ([#164](https://github.com/pantheon-org/pantheon-scaffold/issues/164)) ([e0b1b1e](https://github.com/pantheon-org/pantheon-scaffold/commit/e0b1b1e561971a4c6c908323b38fe1aedf12e60f))
* **pkl:** add a mise-ci builtin for mise-task gates ([#207](https://github.com/pantheon-org/pantheon-scaffold/issues/207)) ([cf241ef](https://github.com/pantheon-org/pantheon-scaffold/commit/cf241ef5bb276e6cc34c9e2750343fd2a70d6511)), closes [#184](https://github.com/pantheon-org/pantheon-scaffold/issues/184)
* **pkl:** add a pages builtin for GitHub Pages ([#223](https://github.com/pantheon-org/pantheon-scaffold/issues/223)) ([6107329](https://github.com/pantheon-org/pantheon-scaffold/commit/6107329a0b8ac86d9c2c550c9b7592de592372a1))
* **pkl:** add ecosystem support for non-Rust repositories ([#194](https://github.com/pantheon-org/pantheon-scaffold/issues/194)) ([51a7e55](https://github.com/pantheon-org/pantheon-scaffold/commit/51a7e55ccf3d6091e264c66c2dd7422ed7fc0c4b))
* **pkl:** add plumberMinPoints to gate the plumber job on a minimum score ([#225](https://github.com/pantheon-org/pantheon-scaffold/issues/225)) ([2b63640](https://github.com/pantheon-org/pantheon-scaffold/commit/2b63640920422abdc045b707e551bee0353defa1))
* **pkl:** keep the repository's mise.toml and own the pins in .mise.toml ([#214](https://github.com/pantheon-org/pantheon-scaffold/issues/214)) ([7533f8d](https://github.com/pantheon-org/pantheon-scaffold/commit/7533f8d4405d22842d413a52eddcc99d0c4ce51b))
* **pkl:** point the workflows at a repository's own GitHub App ([#195](https://github.com/pantheon-org/pantheon-scaffold/issues/195)) ([4f246ac](https://github.com/pantheon-org/pantheon-scaffold/commit/4f246ac58e7886df8e099f37b73eba34f32e1b5b)), closes [#183](https://github.com/pantheon-org/pantheon-scaffold/issues/183)
* **pkl:** pr-agent as the default review bot, with reviewBot and prAgentProviders options ([#171](https://github.com/pantheon-org/pantheon-scaffold/issues/171)) ([407fb1e](https://github.com/pantheon-org/pantheon-scaffold/commit/407fb1e09cd27fd60dc9cc562ab4df8afbf28205))
* **pkl:** render the testing checks as one workflow when asked ([#199](https://github.com/pantheon-org/pantheon-scaffold/issues/199)) ([e568757](https://github.com/pantheon-org/pantheon-scaffold/commit/e5687572a220beb8207dcce5cd91901ef01ce8b4)), closes [#183](https://github.com/pantheon-org/pantheon-scaffold/issues/183)
* **pkl:** render zizmor, agnix, aislop and plumber as one analysis workflow (workflowLayout) ([#176](https://github.com/pantheon-org/pantheon-scaffold/issues/176)) ([eebbe0a](https://github.com/pantheon-org/pantheon-scaffold/commit/eebbe0aa4e6b69a02aef6be44ea3be9a96ae9740))
* **runner:** read requires.runner on its own when pkl fails, so an older runner is told to upgrade ([#178](https://github.com/pantheon-org/pantheon-scaffold/issues/178)) ([39139b2](https://github.com/pantheon-org/pantheon-scaffold/commit/39139b238c650205958c6698bf5bb682c914a1a5))
* **rust-ci:** cache the cargo registry and target with rust-cache ([#242](https://github.com/pantheon-org/pantheon-scaffold/issues/242)) ([702eb62](https://github.com/pantheon-org/pantheon-scaffold/commit/702eb62b8c7ebd691872f2dab18f039446b48e82))


### Bug Fixes

* **baseline:** mask pinned actions in what a snapshot hashes, so a pin move needs no refresh ([#166](https://github.com/pantheon-org/pantheon-scaffold/issues/166)) ([1c85d20](https://github.com/pantheon-org/pantheon-scaffold/commit/1c85d204b09bfd98fad166edc12d6bb45bdb641b))
* **pkl:** let pr-auto-rebase rebase a pull request that changes workflows ([#200](https://github.com/pantheon-org/pantheon-scaffold/issues/200)) ([f1e2328](https://github.com/pantheon-org/pantheon-scaffold/commit/f1e2328c604cf4c8033720b36c1fb03417dd2888)), closes [#183](https://github.com/pantheon-org/pantheon-scaffold/issues/183)

## [0.4.2](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.4.1...v0.4.2) (2026-11-16)


### Features

* **release:** build the runner with scaffold-release build-rust ([#142](https://github.com/pantheon-org/pantheon-scaffold/issues/142)) ([0d499f3](https://github.com/pantheon-org/pantheon-scaffold/commit/0d499f3472c0cd52d038effa0b419b20536d1927))


### Bug Fixes

* **pkl:** trust jdx/mise-action in the Plumber configuration ([#153](https://github.com/pantheon-org/pantheon-scaffold/issues/153)) ([d77a8ee](https://github.com/pantheon-org/pantheon-scaffold/commit/d77a8eeaf27cc84fcc82ddf6903904997e3f8041))

## [0.4.1](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.4.0...v0.4.1) (2026-11-16)


### Features

* **release:** run smoke and the baseline scripts from scaffold-release ([#138](https://github.com/pantheon-org/pantheon-scaffold/issues/138)) ([ade19f4](https://github.com/pantheon-org/pantheon-scaffold/commit/ade19f434375722d06c272f9af49254af6bc6327))


### Bug Fixes

* **pkl:** leave out the dependabot github-actions entry when nothing is left for it to scan ([#139](https://github.com/pantheon-org/pantheon-scaffold/issues/139)) ([cde80ff](https://github.com/pantheon-org/pantheon-scaffold/commit/cde80ff962c079b77ce4d20bb3fe900e98819ba0))

## [0.4.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.3.0...v0.4.0) (2026-11-15)


### ⚠ BREAKING CHANGES

* **pkl:** release-automerge.yml is manual by default. The Monday merge only runs when the repository variable RELEASE_AUTOMERGE_SCHEDULE is true; set options.releaseAutomerge = "always" to keep the unconditional schedule.

### Features

* **pkl:** move the release behaviour into the Builtins ([#133](https://github.com/pantheon-org/pantheon-scaffold/issues/133)) ([46e4d47](https://github.com/pantheon-org/pantheon-scaffold/commit/46e4d47487cbbcd43f653216ed9294a1f5eecfc4))

## [0.3.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.2.0...v0.3.0) (2026-11-15)


### ⚠ BREAKING CHANGES

* **pkl:** import the classes from the plural modules (Steps.Step, Jobs.Job, Workflows.Workflow, GenFiles.GenFile) instead of Config.Step and the like. Presets.amendJob, amendStep and insertStepsBefore are now methods on Workflow and Job. The package version is 0.3.0.

### Code Refactoring

* **pkl:** move step, job, workflow, file and presence into plural class modules ([#123](https://github.com/pantheon-org/pantheon-scaffold/issues/123)) ([8eae6ad](https://github.com/pantheon-org/pantheon-scaffold/commit/8eae6ad620251961a97350b73f9f6044ea0ab035))

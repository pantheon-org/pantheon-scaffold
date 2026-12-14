# Changelog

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

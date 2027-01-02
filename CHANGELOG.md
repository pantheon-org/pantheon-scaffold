# Changelog

## [0.13.7](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.13.6...v0.13.7) (2027-01-02)


### Features

* **adoption:** let the verifier serve a second project ([#1181](https://github.com/pantheon-org/pantheon-scaffold/issues/1181)) ([666e713](https://github.com/pantheon-org/pantheon-scaffold/commit/666e7135a7b7e51d09719c2c899a46e53ecd1f8f))
* **file-size:** fail a pull request that grows a file past its limit ([#1196](https://github.com/pantheon-org/pantheon-scaffold/issues/1196)) ([f16eccc](https://github.com/pantheon-org/pantheon-scaffold/commit/f16eccc0fa73d289250467d3e771084d589c2cde))
* **issue-field-variables:** set the issue-field repository variables with a mise task ([#1169](https://github.com/pantheon-org/pantheon-scaffold/issues/1169)) ([6b8206b](https://github.com/pantheon-org/pantheon-scaffold/commit/6b8206b4b3f7f72b167423b9693a15f16fc89faf))
* **migrate:** report typos, taplo, cargo-machete, nextest and llvm-cov ([#1184](https://github.com/pantheon-org/pantheon-scaffold/issues/1184)) ([9970e7a](https://github.com/pantheon-org/pantheon-scaffold/commit/9970e7a773aeb653f21970c8a4eb0f4f7f6ebd1e))
* **migrate:** warn when release-type simple leaves package.json's version behind ([#1182](https://github.com/pantheon-org/pantheon-scaffold/issues/1182)) ([ef47f6d](https://github.com/pantheon-org/pantheon-scaffold/commit/ef47f6dab6b6c912bf3a79fa4ea3305ce6004427))
* **migrate:** warn when the history does not use conventional commits ([#1183](https://github.com/pantheon-org/pantheon-scaffold/issues/1183)) ([de373fc](https://github.com/pantheon-org/pantheon-scaffold/commit/de373fc7fbfedd55cfa6e47b45835c30385827ca))
* **rust-ci:** fail on unused dependencies with cargo-shear ([#424](https://github.com/pantheon-org/pantheon-scaffold/issues/424)) ([2c56e2a](https://github.com/pantheon-org/pantheon-scaffold/commit/2c56e2adb5d2454ebd195b23a49255c30d167b33))
* **rust-ci:** offer cargo-nextest as an opt-in test runner ([#1192](https://github.com/pantheon-org/pantheon-scaffold/issues/1192)) ([d60d8cc](https://github.com/pantheon-org/pantheon-scaffold/commit/d60d8cc241bc75689c7b00ff4f108a2cdda6c857))


### Bug Fixes

* **ci:** stop grep -q from misjudging a long list ([#1164](https://github.com/pantheon-org/pantheon-scaffold/issues/1164)) ([ee94508](https://github.com/pantheon-org/pantheon-scaffold/commit/ee945089ddbd3e11fa5e4e69fcb24e2304ad4ca8))
* **conventional-commits:** never cancel a title check on a bot's pull request ([#1161](https://github.com/pantheon-org/pantheon-scaffold/issues/1161)) ([75f71f2](https://github.com/pantheon-org/pantheon-scaffold/commit/75f71f29793c03fbdbb35b28880f057cd5484b4b))
* **ctxharness:** rewrite the scan log without GNU-only sed -i ([#1173](https://github.com/pantheon-org/pantheon-scaffold/issues/1173)) ([5e8c7d3](https://github.com/pantheon-org/pantheon-scaffold/commit/5e8c7d3bfeef2e9047601d6e7e3746b0e0d832d5))
* **evaluated-projects:** refuse a dry run value the script does not know ([#1159](https://github.com/pantheon-org/pantheon-scaffold/issues/1159)) ([f3f902a](https://github.com/pantheon-org/pantheon-scaffold/commit/f3f902a97b21e363a83f5bfd14aa6af1c4a3d9aa)), refs [#1157](https://github.com/pantheon-org/pantheon-scaffold/issues/1157)
* **hk:** keep the formatter hook steps off scaffold-owned files ([#1172](https://github.com/pantheon-org/pantheon-scaffold/issues/1172)) ([3be8de9](https://github.com/pantheon-org/pantheon-scaffold/commit/3be8de9cb2efba2d553e104e04cfea8980cb6101))
* **issue-session:** keep the binding when an allowed archive does not happen ([#1201](https://github.com/pantheon-org/pantheon-scaffold/issues/1201)) ([6ef357a](https://github.com/pantheon-org/pantheon-scaffold/commit/6ef357ac3f4ee4274d077afaf3f7a19ddcb10329))
* **issues:** set the native Status when a red bot pull request reopens its issue ([#1186](https://github.com/pantheon-org/pantheon-scaffold/issues/1186)) ([b0f27bf](https://github.com/pantheon-org/pantheon-scaffold/commit/b0f27bff0e5c3e16d04796fdff15ff2a87b6ed7d))
* **migrate:** seed from the latest stable tag, not a pre-release ([#1170](https://github.com/pantheon-org/pantheon-scaffold/issues/1170)) ([b286e1d](https://github.com/pantheon-org/pantheon-scaffold/commit/b286e1de81fc3b2e5f7f12cedaaff46cbdc7b2c3))
* **mise:** pin hk so a release mise cannot verify does not break installs ([#1188](https://github.com/pantheon-org/pantheon-scaffold/issues/1188)) ([2c56e2a](https://github.com/pantheon-org/pantheon-scaffold/commit/2c56e2adb5d2454ebd195b23a49255c30d167b33))
* **release:** keep the local package servers inside the folder they serve ([#1203](https://github.com/pantheon-org/pantheon-scaffold/issues/1203)) ([c395c1e](https://github.com/pantheon-org/pantheon-scaffold/commit/c395c1e9884654ba7916e51f8b6045c9b54d329e))
* **renovate:** keep the toolchain rule off a repository's own rust-version manager ([#1162](https://github.com/pantheon-org/pantheon-scaffold/issues/1162)) ([9f9dcb5](https://github.com/pantheon-org/pantheon-scaffold/commit/9f9dcb54a231d99fbd2d636634dea94646dab9d2))
* **review-bot:** allow an expect that names a guaranteed invariant ([#1195](https://github.com/pantheon-org/pantheon-scaffold/issues/1195)) ([90d1cbb](https://github.com/pantheon-org/pantheon-scaffold/commit/90d1cbb12da482d0215ea6679ee9f07fbbf9dc4b))
* **site:** keep a first heading that has no text ([#1177](https://github.com/pantheon-org/pantheon-scaffold/issues/1177)) ([f056271](https://github.com/pantheon-org/pantheon-scaffold/commit/f05627153f181471f758536aceeef2579363fd5d))
* **site:** keep the text between a page's title and its first rule ([#1176](https://github.com/pantheon-org/pantheon-scaffold/issues/1176)) ([e2409ae](https://github.com/pantheon-org/pantheon-scaffold/commit/e2409ae0b73c95303ac2d4a9021a95a6fe1b2abb))
* **tests:** build the test package without the publish check ([#1200](https://github.com/pantheon-org/pantheon-scaffold/issues/1200)) ([eb7b396](https://github.com/pantheon-org/pantheon-scaffold/commit/eb7b396e789711540a988f542e3f21ec81e22c6b))
* **upgrade:** move options.runnerVersion with the other pins ([#1160](https://github.com/pantheon-org/pantheon-scaffold/issues/1160)) ([c2eeecc](https://github.com/pantheon-org/pantheon-scaffold/commit/c2eeecc7e63db8afdd27af4d16d540ed88676e9e))

## [0.13.6](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.13.5...v0.13.6) (2026-12-31)


### Features

* **adoption:** show what a repository lacks when it adopts or upgrades ([#1140](https://github.com/pantheon-org/pantheon-scaffold/issues/1140)) ([2ca92ac](https://github.com/pantheon-org/pantheon-scaffold/commit/2ca92ac80675ceeb72d80e737a88ed95464e7786))
* **astro-site:** add the opt-in documentation site builtin ([#1135](https://github.com/pantheon-org/pantheon-scaffold/issues/1135)) ([0478e42](https://github.com/pantheon-org/pantheon-scaffold/commit/0478e42ab8bf539409bfb7abb565b52ec2bf7d01))
* **cli:** list the builtins and render a rule that says to look there first ([#1133](https://github.com/pantheon-org/pantheon-scaffold/issues/1133)) ([897ddd3](https://github.com/pantheon-org/pantheon-scaffold/commit/897ddd3c3e50dbe2bfa844090b6931a81b979687))
* **docs:** build this repository's documentation site with the astro-site builtin ([#1143](https://github.com/pantheon-org/pantheon-scaffold/issues/1143)) ([175aba6](https://github.com/pantheon-org/pantheon-scaffold/commit/175aba63d40d61b53869386d0d37ddeb4008b114))
* **docs:** publish the documentation site on every push to main ([#1146](https://github.com/pantheon-org/pantheon-scaffold/issues/1146)) ([5c1f552](https://github.com/pantheon-org/pantheon-scaffold/commit/5c1f5520594b49d061d1128737e721c90090cfd2)), refs [#1019](https://github.com/pantheon-org/pantheon-scaffold/issues/1019)
* **duplicates:** report the tools of every builtin and offer the preferred one ([#1121](https://github.com/pantheon-org/pantheon-scaffold/issues/1121)) ([2dd9cc9](https://github.com/pantheon-org/pantheon-scaffold/commit/2dd9cc91adec4cbd389e14016dc3e1b6a567fd2b))
* **evaluated-projects:** report once a quarter what changed in evaluated projects ([#1128](https://github.com/pantheon-org/pantheon-scaffold/issues/1128)) ([4a2d74f](https://github.com/pantheon-org/pantheon-scaffold/commit/4a2d74fe1eb27a7537dd777d1c72a870a8382a54)), refs [#1120](https://github.com/pantheon-org/pantheon-scaffold/issues/1120)
* **issue-forms:** link every consumer to a form that proposes a builtin ([#1139](https://github.com/pantheon-org/pantheon-scaffold/issues/1139)) ([07ff517](https://github.com/pantheon-org/pantheon-scaffold/commit/07ff51783e2d347aafe2c4919f7a1f803ceeca22))
* **pr-agent:** file an issue when coderabbit still has access ([#1141](https://github.com/pantheon-org/pantheon-scaffold/issues/1141)) ([e8131dd](https://github.com/pantheon-org/pantheon-scaffold/commit/e8131dd07abedf1dc89b8ef3e353fd04e8cc59df))
* **site:** add the site prepare command ([#1118](https://github.com/pantheon-org/pantheon-scaffold/issues/1118)) ([1a59dd4](https://github.com/pantheon-org/pantheon-scaffold/commit/1a59dd44cc5284f61e84c4e1002e535d4fd33152))


### Bug Fixes

* **adoption:** queue every report instead of dropping the waiting one ([#1127](https://github.com/pantheon-org/pantheon-scaffold/issues/1127)) ([cc34b82](https://github.com/pantheon-org/pantheon-scaffold/commit/cc34b82e52a1889269688b3e7857e8ba16cb076a))
* **ci:** run the nightly mutant set in twelve shards of at most 90 minutes ([#1147](https://github.com/pantheon-org/pantheon-scaffold/issues/1147)) ([132c569](https://github.com/pantheon-org/pantheon-scaffold/commit/132c569af40f876cb7b3f524da22ed8e83d954f6))
* **hk:** move Mitts to 0.6.15, which does not stall incremental test builds ([#1136](https://github.com/pantheon-org/pantheon-scaffold/issues/1136)) ([6621ac1](https://github.com/pantheon-org/pantheon-scaffold/commit/6621ac1a071618010379b21063d073619381db60))
* **migrate:** accept a drifted file that migrate also moves ([#1152](https://github.com/pantheon-org/pantheon-scaffold/issues/1152)) ([a143ad1](https://github.com/pantheon-org/pantheon-scaffold/commit/a143ad14b686a1df7b8062ff5555ab1546cf28a9))
* **scaffold-check:** show the warnings of a passing check on the pull request ([#1131](https://github.com/pantheon-org/pantheon-scaffold/issues/1131)) ([8089ed5](https://github.com/pantheon-org/pantheon-scaffold/commit/8089ed5990d103b408a1eb12f02f2cda6d1bd9dc))
* **upgrade:** evaluate the config from the repository root, as render does ([#1153](https://github.com/pantheon-org/pantheon-scaffold/issues/1153)) ([2490064](https://github.com/pantheon-org/pantheon-scaffold/commit/2490064133ec98f014a2cda40938241a14223d73))
* **upgrade:** lock the tools that the new render adds ([#1137](https://github.com/pantheon-org/pantheon-scaffold/issues/1137)) ([2bde91c](https://github.com/pantheon-org/pantheon-scaffold/commit/2bde91c1b9eef6e6148a483f8f3646eb783a3c0a))

## [0.13.5](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.13.4...v0.13.5) (2026-12-29)


### Features

* **check:** require a reason for each local workflow and script ([#1113](https://github.com/pantheon-org/pantheon-scaffold/issues/1113)) ([77ff4be](https://github.com/pantheon-org/pantheon-scaffold/commit/77ff4bebcf1a8f0cfe0f6ddbed1af35ad2e61c7a))
* **shell-scripts:** add an opt-in builtin that lints and tests shell scripts ([#1109](https://github.com/pantheon-org/pantheon-scaffold/issues/1109)) ([b8595b5](https://github.com/pantheon-org/pantheon-scaffold/commit/b8595b5ac7e446a2ddbc5acddb0eb3a0534ee7c6))


### Bug Fixes

* **ci:** run the tests on a documentation-only change ([#1108](https://github.com/pantheon-org/pantheon-scaffold/issues/1108)) ([2ae1ff3](https://github.com/pantheon-org/pantheon-scaffold/commit/2ae1ff357736b87a773f446d75d428417a41f445))
* **pr-agent:** give the fallback models enough time to finish the review ([#1114](https://github.com/pantheon-org/pantheon-scaffold/issues/1114)) ([77ff964](https://github.com/pantheon-org/pantheon-scaffold/commit/77ff964e6f8c0ab69fd6dc211ca7511954ca7d48)), refs [#1099](https://github.com/pantheon-org/pantheon-scaffold/issues/1099)
* **render:** rewrite a moved import in hk.pkl without risking the file ([#1115](https://github.com/pantheon-org/pantheon-scaffold/issues/1115)) ([22527c0](https://github.com/pantheon-org/pantheon-scaffold/commit/22527c03297a9016af530e294e00830704ffdeeb))

## [0.13.4](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.13.3...v0.13.4) (2026-12-29)


### Features

* **agent-policy:** approve a flagged pull request with a /approve comment ([#1084](https://github.com/pantheon-org/pantheon-scaffold/issues/1084)) ([63f6710](https://github.com/pantheon-org/pantheon-scaffold/commit/63f6710a9865c6035f8619570a06df1f18a94ba4))


### Bug Fixes

* **ci:** close a closed bot pull request's failure issue without pull_request_target ([#1101](https://github.com/pantheon-org/pantheon-scaffold/issues/1101)) ([cca758e](https://github.com/pantheon-org/pantheon-scaffold/commit/cca758e472eef6b069376d9ed78bb72b2cac67f8)), refs [#951](https://github.com/pantheon-org/pantheon-scaffold/issues/951)
* **ci:** fail the loosened-gates check when it could not compare ([#1091](https://github.com/pantheon-org/pantheon-scaffold/issues/1091)) ([6d5808e](https://github.com/pantheon-org/pantheon-scaffold/commit/6d5808e5107312c78f070c0b854418497d436fe7))
* **ci:** file an issue for a bot pull request run that fail-fast cancelled ([#1097](https://github.com/pantheon-org/pantheon-scaffold/issues/1097)) ([a617c68](https://github.com/pantheon-org/pantheon-scaffold/commit/a617c689f95564300ab24d3f2dc20dbb52f34742))
* **issue-review:** end with a notice when every model is at its usage limit ([#1098](https://github.com/pantheon-org/pantheon-scaffold/issues/1098)) ([d571da9](https://github.com/pantheon-org/pantheon-scaffold/commit/d571da948d2db5b85f750b2d9053c4e40281ab15)), refs [#874](https://github.com/pantheon-org/pantheon-scaffold/issues/874)
* **update-pins:** read the releases when the latest one is not a version ([#1087](https://github.com/pantheon-org/pantheon-scaffold/issues/1087)) ([f07859d](https://github.com/pantheon-org/pantheon-scaffold/commit/f07859d97f4537724beaa1f659f9177590e2abef))

## [0.13.3](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.13.2...v0.13.3) (2026-12-29)


### Bug Fixes

* **agent-policy:** flag a config at .scaffold.pkl and warn when the policy does not ([#1080](https://github.com/pantheon-org/pantheon-scaffold/issues/1080)) ([a90820c](https://github.com/pantheon-org/pantheon-scaffold/commit/a90820c3e5ac4d453610b1c323df3a8b16a41ba1))
* **pr-agent:** cancel a running review only for a newer review request ([#1079](https://github.com/pantheon-org/pantheon-scaffold/issues/1079)) ([678d406](https://github.com/pantheon-org/pantheon-scaffold/commit/678d40608d9039fcdc12d29b84a9c79ebf887d65))
* **pr-agent:** say that no review was made when the review step failed ([#1075](https://github.com/pantheon-org/pantheon-scaffold/issues/1075)) ([43c5a2a](https://github.com/pantheon-org/pantheon-scaffold/commit/43c5a2a9ac7480605c42697277319aa1746a0a9e))
* **release-please:** label the merged release pull request as tagged in a cargo-dist repository ([#1074](https://github.com/pantheon-org/pantheon-scaffold/issues/1074)) ([a3bbe1c](https://github.com/pantheon-org/pantheon-scaffold/commit/a3bbe1c7c17cedf2838aa3f3c5a8541f95a4be7d))
* **renovate:** keep github-actions updates when the repository has its own workflows ([#1081](https://github.com/pantheon-org/pantheon-scaffold/issues/1081)) ([ba4f410](https://github.com/pantheon-org/pantheon-scaffold/commit/ba4f41024458134be4e337fc0f6cbb0862266cd4))
* **renovate:** keep renovate off the runners in the generated release.yml ([#1078](https://github.com/pantheon-org/pantheon-scaffold/issues/1078)) ([6d4925f](https://github.com/pantheon-org/pantheon-scaffold/commit/6d4925f478b79e93c17424747c8d1ca3666614f6))

## [0.13.2](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.13.1...v0.13.2) (2026-12-28)


### Bug Fixes

* **issues:** move the issues workflows file to the first planned status ([#1059](https://github.com/pantheon-org/pantheon-scaffold/issues/1059)) ([c2277cb](https://github.com/pantheon-org/pantheon-scaffold/commit/c2277cb6b4835de4d92eb76919016b714892c41f))
* **release-automerge:** gate on the rendered CI workflows and the rebased head's checks ([#1068](https://github.com/pantheon-org/pantheon-scaffold/issues/1068)) ([fe17e4f](https://github.com/pantheon-org/pantheon-scaffold/commit/fe17e4fedf0c5097c553fe9ed94d1414ff002bcb))

## [0.13.1](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.13.0...v0.13.1) (2026-12-28)


### Features

* **security:** compare and turn on the GitHub security settings a repository asks for ([#1033](https://github.com/pantheon-org/pantheon-scaffold/issues/1033)) ([5622ec3](https://github.com/pantheon-org/pantheon-scaffold/commit/5622ec32eda9a6fe53270ff096883bd5e32e872e))
* **skills:** add a backlog-review skill that reports what to ship ([#1056](https://github.com/pantheon-org/pantheon-scaffold/issues/1056)) ([a452b30](https://github.com/pantheon-org/pantheon-scaffold/commit/a452b30473de8a4f18f5c0d17551d60399b23df3))


### Bug Fixes

* **upgrade:** clear the six bugs the adoption dry run found ([#1045](https://github.com/pantheon-org/pantheon-scaffold/issues/1045)) ([5683179](https://github.com/pantheon-org/pantheon-scaffold/commit/5683179471ceed7d0ae0be2f92afb1ad7e0a3fca))

## [0.13.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.12.0...v0.13.0) (2026-12-28)


### ⚠ BREAKING CHANGES

* **ci:** the aislop and ctxharness jobs install Node and their tool with mise from .scaffold/mise/. After `upgrade`, commit the new files there, with `git add --force` if a .gitignore rule ignores mise.lock or .mise/. A Preset that changes the setup-node step of either job, or sets `uses` or `with` on the `aislop ci` step, no longer fits (docs/adopting.md).
* **aislop:** install aislop with mise from a locked config ([#982](https://github.com/pantheon-org/pantheon-scaffold/issues/982))
* **ctxharness:** install ctxharness with mise and write from a second job ([#973](https://github.com/pantheon-org/pantheon-scaffold/issues/973))

### Features

* **agnix:** an option to render the agnix job's steps as a local action ([#920](https://github.com/pantheon-org/pantheon-scaffold/issues/920)) ([098ffe8](https://github.com/pantheon-org/pantheon-scaffold/commit/098ffe8089add40616402ac41877a12dafa6ec24))
* **agnix:** check, pin and run a rendered local action like a workflow ([#961](https://github.com/pantheon-org/pantheon-scaffold/issues/961)) ([55a6322](https://github.com/pantheon-org/pantheon-scaffold/commit/55a6322c14e9a89d596dd90c308b7190826ebd67))
* **ci:** retry an outage once and offer a re-run on the pull request ([#948](https://github.com/pantheon-org/pantheon-scaffold/issues/948)) ([40d82a2](https://github.com/pantheon-org/pantheon-scaffold/commit/40d82a2ff4a774a5856e2b8d18d93dbf0864b5af))
* **migrate:** print the dry-run report as JSON ([#972](https://github.com/pantheon-org/pantheon-scaffold/issues/972)) ([041d39c](https://github.com/pantheon-org/pantheon-scaffold/commit/041d39c72702586516b65ad436c03814359918c2))
* **release-automerge:** pause, resume and force a release from the release pull request ([#992](https://github.com/pantheon-org/pantheon-scaffold/issues/992)) ([1300aec](https://github.com/pantheon-org/pantheon-scaffold/commit/1300aecbef4f48779f2a7db78be6d8f3802abe37))
* **skills:** add the onboarding-report skill ([#975](https://github.com/pantheon-org/pantheon-scaffold/issues/975)) ([902f1a5](https://github.com/pantheon-org/pantheon-scaffold/commit/902f1a522b77776d4ca8c6d007f42d0eaf28773e))
* **skills:** add the project-retrospective skill ([#991](https://github.com/pantheon-org/pantheon-scaffold/issues/991)) ([a1e0fbe](https://github.com/pantheon-org/pantheon-scaffold/commit/a1e0fbe8b72a616bdb60467e68ea6c238a790ec2))
* **skills:** define and validate the onboarding report ([#974](https://github.com/pantheon-org/pantheon-scaffold/issues/974)) ([486dab1](https://github.com/pantheon-org/pantheon-scaffold/commit/486dab186c3938ec4917d158fda68f39767aad60))
* **skills:** review one release and propose the next round of issues ([#1022](https://github.com/pantheon-org/pantheon-scaffold/issues/1022)) ([1e9b585](https://github.com/pantheon-org/pantheon-scaffold/commit/1e9b5850543992cbee0e6567210ecffa065ce88e))


### Bug Fixes

* **adr:** renumber ADR 0096 to 0095 to close the numbering gap ([#1027](https://github.com/pantheon-org/pantheon-scaffold/issues/1027)) ([0c359b1](https://github.com/pantheon-org/pantheon-scaffold/commit/0c359b1dd1929279cd07182006e67317305b3526))
* **aislop:** install aislop from a committed lockfile ([af89ab3](https://github.com/pantheon-org/pantheon-scaffold/commit/af89ab3d9d4f1df174a60d355a49be0e279cfd30))
* **aislop:** install aislop with mise from a locked config ([#982](https://github.com/pantheon-org/pantheon-scaffold/issues/982)) ([6436782](https://github.com/pantheon-org/pantheon-scaffold/commit/64367828486ebc8e3eeb93a51be31dcccc3c04d1))
* **ci:** read job logs with a gh that refuses escape sequences ([#956](https://github.com/pantheon-org/pantheon-scaffold/issues/956)) ([080f2de](https://github.com/pantheon-org/pantheon-scaffold/commit/080f2de7fea7525d4a7398fe3b8a15f7469005e2))
* **ci:** stop a failed skill download from failing the tool install ([#937](https://github.com/pantheon-org/pantheon-scaffold/issues/937)) ([70ff89b](https://github.com/pantheon-org/pantheon-scaffold/commit/70ff89bb6ad6373db5b083b134281f29feee1b4b))
* **ctxharness:** install ctxharness with mise and write from a second job ([#973](https://github.com/pantheon-org/pantheon-scaffold/issues/973)) ([f3997cc](https://github.com/pantheon-org/pantheon-scaffold/commit/f3997ccf937645471228c25f8a9d7097868b6fb1))
* **security:** give rust libraries a policy that names no other repository's crates ([#1009](https://github.com/pantheon-org/pantheon-scaffold/issues/1009)) ([18c6310](https://github.com/pantheon-org/pantheon-scaffold/commit/18c6310caa4689ea1b00e684fa21179b3b00af1c))


### Code Refactoring

* **ci:** install the CI tools from one mise config ([dbec0af](https://github.com/pantheon-org/pantheon-scaffold/commit/dbec0af5b8cd561ab11eaf482015481d4e9d005d))

## [0.12.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.11.0...v0.12.0) (2026-12-26)


### ⚠ BREAKING CHANGES

* **layout:** group workflow files and names by purpose ([#908](https://github.com/pantheon-org/pantheon-scaffold/issues/908))
* **layout:** consumers' deny.toml and hk.shared.pkl move under .github/.

### Features

* **layout:** group workflow files and names by purpose ([#908](https://github.com/pantheon-org/pantheon-scaffold/issues/908)) ([2539073](https://github.com/pantheon-org/pantheon-scaffold/commit/2539073c865a8c2fafb3c7542ece07edb309ef3f))
* **layout:** move consumer tool config under .github/ ([#884](https://github.com/pantheon-org/pantheon-scaffold/issues/884)) ([66fc00f](https://github.com/pantheon-org/pantheon-scaffold/commit/66fc00fa1a2a72b9a1ee7318c8651b23d9733761))


### Bug Fixes

* **baseline:** read and mask the manifest at .scaffold/manifest.json ([#930](https://github.com/pantheon-org/pantheon-scaffold/issues/930)) ([6fdd8b2](https://github.com/pantheon-org/pantheon-scaffold/commit/6fdd8b239fe04e754c1f451066aeb83b728f7fbd)), refs [#898](https://github.com/pantheon-org/pantheon-scaffold/issues/898)
* **render:** finish a render that was interrupted ([#921](https://github.com/pantheon-org/pantheon-scaffold/issues/921)) ([9380e8e](https://github.com/pantheon-org/pantheon-scaffold/commit/9380e8e37b4b02267a3d0cf557874f7b88161106)), refs [#897](https://github.com/pantheon-org/pantheon-scaffold/issues/897)
* **upgrade:** verify the release before a downgrade moves files back ([#931](https://github.com/pantheon-org/pantheon-scaffold/issues/931)) ([329f719](https://github.com/pantheon-org/pantheon-scaffold/commit/329f7193ce460f0c4668cf3fd44702a105228c92))

## [0.11.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.10.0...v0.11.0) (2026-12-24)


### ⚠ BREAKING CHANGES

* **reporting:** keep one notice under the description, only when a check needs action ([#859](https://github.com/pantheon-org/pantheon-scaffold/issues/859))
* **layout:** the contract is version 4, so an older runner needs upgrading with the package.
* **aislop:** run the official scanaislop/aislop action instead of a pinned npx ([#845](https://github.com/pantheon-org/pantheon-scaffold/issues/845))

### Features

* add an opt-in agent-policy Builtin that gates pull requests on their diff ([#857](https://github.com/pantheon-org/pantheon-scaffold/issues/857)) ([591f2a6](https://github.com/pantheon-org/pantheon-scaffold/commit/591f2a6a7527cb688508bab35188ae6e4566b6b6))
* **agent-policy:** approve a flagged pull request with one mise task ([#873](https://github.com/pantheon-org/pantheon-scaffold/issues/873)) ([76c3c85](https://github.com/pantheon-org/pantheon-scaffold/commit/76c3c8543352ee6789056677ad2d7b709a0b0257))
* **aislop:** run the official scanaislop/aislop action instead of a pinned npx ([#845](https://github.com/pantheon-org/pantheon-scaffold/issues/845)) ([9267532](https://github.com/pantheon-org/pantheon-scaffold/commit/9267532aaba49d8c01e715316e608670aacb9fb1))
* **cli:** ask about telemetry, print the report and warn when it cannot be sent ([#842](https://github.com/pantheon-org/pantheon-scaffold/issues/842)) ([f3dc2a4](https://github.com/pantheon-org/pantheon-scaffold/commit/f3dc2a4a7a97456092259091aa29d39fa668f053))
* **issue-review:** fall back to a free OpenCode model when the primary fails ([#840](https://github.com/pantheon-org/pantheon-scaffold/issues/840)) ([f2067e3](https://github.com/pantheon-org/pantheon-scaffold/commit/f2067e3efed79a8399e5f6c50e098dc072bc8ef4))
* **layout:** move a file the package has moved, and fail check until it is ([#850](https://github.com/pantheon-org/pantheon-scaffold/issues/850)) ([f101b24](https://github.com/pantheon-org/pantheon-scaffold/commit/f101b24e7f6d5cce159f6ff8b8066d96fb29903f))
* **reporting:** keep one notice under the description, only when a check needs action ([#859](https://github.com/pantheon-org/pantheon-scaffold/issues/859)) ([4f5d4d6](https://github.com/pantheon-org/pantheon-scaffold/commit/4f5d4d65d83fde49e9febd672094ea0840b4694f))


### Bug Fixes

* **agent-policy:** start the gate on workflow_run, and update rulesets with one task ([#863](https://github.com/pantheon-org/pantheon-scaffold/issues/863)) ([2f2ff9b](https://github.com/pantheon-org/pantheon-scaffold/commit/2f2ff9badbc7349c46550fd27e6bd407c0dce497))
* **ci:** let the release PR comment post and keep the bot issue answer readable ([#855](https://github.com/pantheon-org/pantheon-scaffold/issues/855)) ([974304c](https://github.com/pantheon-org/pantheon-scaffold/commit/974304c58da0ee173e4177bc9f560946b295b17c))
* **ci:** mark arbitre for the notice only on lines a pull request changes ([#871](https://github.com/pantheon-org/pantheon-scaffold/issues/871)) ([715616d](https://github.com/pantheon-org/pantheon-scaffold/commit/715616db2a3cd26fb5cf21e7438328342737853f))
* **ci:** retry and report release runs that lose a job to a missing runner ([#847](https://github.com/pantheon-org/pantheon-scaffold/issues/847)) ([006dc44](https://github.com/pantheon-org/pantheon-scaffold/commit/006dc44c84236ab0211a6f07475db630037142bb))
* **render:** let an upgrade's render move and delete while its pins are uncommitted ([#860](https://github.com/pantheon-org/pantheon-scaffold/issues/860)) ([9172371](https://github.com/pantheon-org/pantheon-scaffold/commit/9172371cd8bd48f7e8e1e0d1fda00d0e0a6bf629))

## [0.10.0](https://github.com/pantheon-org/pantheon-scaffold/compare/v0.9.0...v0.10.0) (2026-12-24)


### ⚠ BREAKING CHANGES

* **reporting:** report every check on pull requests and as tracking issues ([#820](https://github.com/pantheon-org/pantheon-scaffold/issues/820))
* **layout:** analysis.yml and testing.yml replace eight workflow files. Set workflowLayout { ["analysis"] = "separate"; ["testing"] = "separate" } to keep them.
* **layout:** a consumer's root scaffold.pkl, root presets/ and .pkl-gen/manifest.json are retired; render moves them under .scaffold/ and check fails while they remain. Refs #620.
* **builtins:** stop excluding archive/** in rumdl and renovate configs ([#779](https://github.com/pantheon-org/pantheon-scaffold/issues/779))
* **pr-issue:** with prIssue on, a pull request that says Refs for an issue that is not a Feature, with no Remaining: line, fails Pull Request Issue. Say Closes #N, add a Remaining: line, or set prIssueRefs = "warn" while open pull requests are brought into line.

### Features

* **agents:** hold each agent session to one issue with an issue-session plugin ([#806](https://github.com/pantheon-org/pantheon-scaffold/issues/806)) ([313cd34](https://github.com/pantheon-org/pantheon-scaffold/commit/313cd342b5d0472540ab1ab2f63870a963e47bb5)), refs [#801](https://github.com/pantheon-org/pantheon-scaffold/issues/801)
* **backlog:** gate the backlog page on the native issue status ([#835](https://github.com/pantheon-org/pantheon-scaffold/issues/835)) ([b5a9de1](https://github.com/pantheon-org/pantheon-scaffold/commit/b5a9de1ed565ea2ad47ca2bfb573e29fc1daf0eb))
* **backlog:** list open issues that look shipped ([#674](https://github.com/pantheon-org/pantheon-scaffold/issues/674)) ([c877f56](https://github.com/pantheon-org/pantheon-scaffold/commit/c877f56815c604b944da460526ccad6a1ebb27d3))
* **builtins:** stop excluding archive/** in rumdl and renovate configs ([#779](https://github.com/pantheon-org/pantheon-scaffold/issues/779)) ([2cf6939](https://github.com/pantheon-org/pantheon-scaffold/commit/2cf6939aff33dcf0bd3f64fd0bcd20600a4590c7))
* **ctxharness:** file and keep a tracked issue for agent-doc drift ([#706](https://github.com/pantheon-org/pantheon-scaffold/issues/706)) ([a18731b](https://github.com/pantheon-org/pantheon-scaffold/commit/a18731b829774d8e663b0ea1a8af3af6899f8ca7))
* **gitignore:** ignore .env, .env.keys, *.local and hk.local.pkl in every ecosystem ([#719](https://github.com/pantheon-org/pantheon-scaffold/issues/719)) ([b723dde](https://github.com/pantheon-org/pantheon-scaffold/commit/b723ddeb73759621d82e21203dc614dd4da63a97)), refs [#705](https://github.com/pantheon-org/pantheon-scaffold/issues/705)
* **hk:** an off-by-default option to run the test step through Mitts ([#821](https://github.com/pantheon-org/pantheon-scaffold/issues/821)) ([9463009](https://github.com/pantheon-org/pantheon-scaffold/commit/9463009d9fc07fa9a0bb37c42c4af78e2cac156c))
* **issue-review:** add the issue-review builtin and gate the backlog on Readiness ([#730](https://github.com/pantheon-org/pantheon-scaffold/issues/730)) ([5cd4738](https://github.com/pantheon-org/pantheon-scaffold/commit/5cd4738b8d62d393d856057c1ec5ed85d89accca))
* **issue-review:** review new issues and rank only Readiness: Ready issues ([#709](https://github.com/pantheon-org/pantheon-scaffold/issues/709)) ([4f85bab](https://github.com/pantheon-org/pantheon-scaffold/commit/4f85babe5675d03e9e2a21d6f4928ee77793f015))
* **layout:** find the scaffold config at scaffold.pkl, .scaffold.pkl or .scaffold/config.pkl ([#744](https://github.com/pantheon-org/pantheon-scaffold/issues/744)) ([6191bcc](https://github.com/pantheon-org/pantheon-scaffold/commit/6191bcc4aac334ebfee31a5d1172ba5ec6676abc))
* **layout:** move a consumer's scaffold files under .scaffold and fail check on the old paths ([#785](https://github.com/pantheon-org/pantheon-scaffold/issues/785)) ([85674e0](https://github.com/pantheon-org/pantheon-scaffold/commit/85674e06f25e25773286aa7004499a3a7fa64ea7))
* **layout:** render the analysis and testing recipes by default and add ctxharness to analysis ([#813](https://github.com/pantheon-org/pantheon-scaffold/issues/813)) ([a646391](https://github.com/pantheon-org/pantheon-scaffold/commit/a64639140d75aafe92bd720cd225003f2b626ad8))
* **migrate:** detect a per-repo workflow that duplicates a Builtin ([#692](https://github.com/pantheon-org/pantheon-scaffold/issues/692)) ([2a198da](https://github.com/pantheon-org/pantheon-scaffold/commit/2a198da1ce02810768bd1695e67fcf3b67aba2db))
* **migrate:** list what a kept Preset adds and feed it back as issues ([#707](https://github.com/pantheon-org/pantheon-scaffold/issues/707)) ([858703c](https://github.com/pantheon-org/pantheon-scaffold/commit/858703c4e3ad71cc68767da19bd24cb0e889ca1a)), refs [#543](https://github.com/pantheon-org/pantheon-scaffold/issues/543)
* **migrate:** name the domain workflow a duplicating job fits ([#797](https://github.com/pantheon-org/pantheon-scaffold/issues/797)) ([d36f698](https://github.com/pantheon-org/pantheon-scaffold/commit/d36f698f7637e92296819774bd819e74dd8ac952))
* **migrate:** warn that a kept hk.pkl leaves hk.shared.pkl unused ([#689](https://github.com/pantheon-org/pantheon-scaffold/issues/689)) ([ea5cc17](https://github.com/pantheon-org/pantheon-scaffold/commit/ea5cc17e4404f7cc253b7f2fe56747ee59cff721))
* **mise:** build, check and test the workspace through Mitts where it is installed ([#771](https://github.com/pantheon-org/pantheon-scaffold/issues/771)) ([2e7abbe](https://github.com/pantheon-org/pantheon-scaffold/commit/2e7abbe17e6e939f5aa260a6b98e3d22c134e18a))
* **pkl:** add an opt-in conflict-markers builtin ([#691](https://github.com/pantheon-org/pantheon-scaffold/issues/691)) ([1269ffb](https://github.com/pantheon-org/pantheon-scaffold/commit/1269ffb879faa692a5215c3e7c623032c46115e0))
* **plumber:** render the container-tag and Docker-in-Docker controls, security jobs opt-in ([#714](https://github.com/pantheon-org/pantheon-scaffold/issues/714)) ([b397723](https://github.com/pantheon-org/pantheon-scaffold/commit/b397723aeb21af8b61a999cec63645983cef13a2)), refs [#704](https://github.com/pantheon-org/pantheon-scaffold/issues/704)
* **pr-issue:** accept Refs only on a Feature or with the remaining criteria listed ([#699](https://github.com/pantheon-org/pantheon-scaffold/issues/699)) ([840fd37](https://github.com/pantheon-org/pantheon-scaffold/commit/840fd37907fa98bcb934448490571cc6d20db27f)), refs [#635](https://github.com/pantheon-org/pantheon-scaffold/issues/635)
* **presets:** add a job of your own with Workflow.addJob ([#780](https://github.com/pantheon-org/pantheon-scaffold/issues/780)) ([957bd0f](https://github.com/pantheon-org/pantheon-scaffold/commit/957bd0fc12d57b710135735e2975e41a07528d75))
* **presets:** let a preset replace a whole built-in job ([#701](https://github.com/pantheon-org/pantheon-scaffold/issues/701)) ([f1b4472](https://github.com/pantheon-org/pantheon-scaffold/commit/f1b4472c92f4f09f62370572c1145db8c173d4db)), refs [#576](https://github.com/pantheon-org/pantheon-scaffold/issues/576)
* **presets:** read a consumer's presets from .scaffold/presets ([#745](https://github.com/pantheon-org/pantheon-scaffold/issues/745)) ([32d63ac](https://github.com/pantheon-org/pantheon-scaffold/commit/32d63acd0d50f102f99843a57676085c775a912b))
* **presets:** take a built-in job out of a workflow with removeJob ([#796](https://github.com/pantheon-org/pantheon-scaffold/issues/796)) ([ec7cdb6](https://github.com/pantheon-org/pantheon-scaffold/commit/ec7cdb63cbad4916f9175831682d304a5f1b10fa)), refs [#774](https://github.com/pantheon-org/pantheon-scaffold/issues/774)
* **release-automerge:** allow the files of the node release type in the release pull request ([#713](https://github.com/pantheon-org/pantheon-scaffold/issues/713)) ([34e75e2](https://github.com/pantheon-org/pantheon-scaffold/commit/34e75e21a1204b09b5e3a317a85fb8d59970603b)), refs [#657](https://github.com/pantheon-org/pantheon-scaffold/issues/657)
* **release-please:** name the release workflow with options.releaseWorkflowName ([#815](https://github.com/pantheon-org/pantheon-scaffold/issues/815)) ([f1ae2a8](https://github.com/pantheon-org/pantheon-scaffold/commit/f1ae2a8a16fc0112117908dd09679e643601ff70))
* **release:** refuse to release or promote a tag whose commit is not on main ([#698](https://github.com/pantheon-org/pantheon-scaffold/issues/698)) ([ab4c45f](https://github.com/pantheon-org/pantheon-scaffold/commit/ab4c45fd72d97256f04ee860e0ff396bc8b4a47f)), refs [#681](https://github.com/pantheon-org/pantheon-scaffold/issues/681)
* **release:** verify the attestation came from release.yml at the release tag ([#688](https://github.com/pantheon-org/pantheon-scaffold/issues/688)) ([737460b](https://github.com/pantheon-org/pantheon-scaffold/commit/737460b954bd8cd7234244e37ba2b5341d36ce09))
* **renovate:** merge a dependency pull request once its required checks pass ([#755](https://github.com/pantheon-org/pantheon-scaffold/issues/755)) ([00668fa](https://github.com/pantheon-org/pantheon-scaffold/commit/00668fa4f305933bbc44b5e26b49c69e3cfc5d69))
* **reporting:** report every check on pull requests and as tracking issues ([#820](https://github.com/pantheon-org/pantheon-scaffold/issues/820)) ([0aa513f](https://github.com/pantheon-org/pantheon-scaffold/commit/0aa513f75a8919f0599a2a8d0c082f7e4a3ab062))
* **rust-ci:** an off-by-default option to build and test with Mitts ([#824](https://github.com/pantheon-org/pantheon-scaffold/issues/824)) ([38f8fff](https://github.com/pantheon-org/pantheon-scaffold/commit/38f8fff396b460da3032c8a32e237a1fb97aa3ba))


### Bug Fixes

* **adr:** keep ADR-0062's status word on its own ([#781](https://github.com/pantheon-org/pantheon-scaffold/issues/781)) ([a59a668](https://github.com/pantheon-org/pantheon-scaffold/commit/a59a668d5e1489120a7e18e729927c984d4760b7))
* **ci:** comment on a red release PR when macOS retries run out ([#740](https://github.com/pantheon-org/pantheon-scaffold/issues/740)) ([403e5d7](https://github.com/pantheon-org/pantheon-scaffold/commit/403e5d7918045aff0d5cfec65653bb7a8a7982a1))
* **ci:** let this repository's workflows reuse the Mitts store ([#834](https://github.com/pantheon-org/pantheon-scaffold/issues/834)) ([e2d0587](https://github.com/pantheon-org/pantheon-scaffold/commit/e2d0587289b0562ea2a53a3b083acb86e28772e2))
* **ci:** post the red release PR comment through the REST API ([#747](https://github.com/pantheon-org/pantheon-scaffold/issues/747)) ([fc234d7](https://github.com/pantheon-org/pantheon-scaffold/commit/fc234d7ac59d75e82bf4fc019c659ab5b26effe8)), refs [#746](https://github.com/pantheon-org/pantheon-scaffold/issues/746)
* **ci:** retry transient downloads in workflow tool installers ([#696](https://github.com/pantheon-org/pantheon-scaffold/issues/696)) ([0116edc](https://github.com/pantheon-org/pantheon-scaffold/commit/0116edcb5bbd6d2621ed11c8b6284276cf3c89dd))
* **cli:** give each init evaluation a scratch folder of its own ([#795](https://github.com/pantheon-org/pantheon-scaffold/issues/795)) ([f997e16](https://github.com/pantheon-org/pantheon-scaffold/commit/f997e16639643392ed465c2ffb0827c4642c0bd9))
* **hooks:** skip skills-audit when the auditor cannot run ([#693](https://github.com/pantheon-org/pantheon-scaffold/issues/693)) ([01a1af5](https://github.com/pantheon-org/pantheon-scaffold/commit/01a1af5a0d4a55af15e6de63a7e24d94d61a70fa))
* **issues:** let the dry run find a closed bot pull request by its branch ([#803](https://github.com/pantheon-org/pantheon-scaffold/issues/803)) ([5e78243](https://github.com/pantheon-org/pantheon-scaffold/commit/5e782434b0431e52b23186e23662250416a5758e)), refs [#717](https://github.com/pantheon-org/pantheon-scaffold/issues/717)
* **issues:** read a job log that holds terminal escape sequences ([#804](https://github.com/pantheon-org/pantheon-scaffold/issues/804)) ([28465a7](https://github.com/pantheon-org/pantheon-scaffold/commit/28465a7dd7be983a8c5b7903bb7feca170a383a7)), refs [#717](https://github.com/pantheon-org/pantheon-scaffold/issues/717)
* **migrate:** name the duplicating job, not the whole workflow, in the duplicate advice ([#794](https://github.com/pantheon-org/pantheon-scaffold/issues/794)) ([1dcd5f7](https://github.com/pantheon-org/pantheon-scaffold/commit/1dcd5f75dd9a41b8775e1043def4b5e5c382988b))
* **migrate:** point the duplicate and hk advice at the scaffold config, not scaffold.pkl ([#798](https://github.com/pantheon-org/pantheon-scaffold/issues/798)) ([92a1142](https://github.com/pantheon-org/pantheon-scaffold/commit/92a11425e7252210eaab13916bf139404bdac0de))
* **migrate:** warn when simple will not bump Cargo.toml, or a second tool writes releases ([#802](https://github.com/pantheon-org/pantheon-scaffold/issues/802)) ([7f099ad](https://github.com/pantheon-org/pantheon-scaffold/commit/7f099adf55e5ed7f5d18864b695790edba61e085))
* **mise:** pin cargo-deny 0.22.3 lazily so its lock entries can move ([#725](https://github.com/pantheon-org/pantheon-scaffold/issues/725)) ([7108762](https://github.com/pantheon-org/pantheon-scaffold/commit/7108762f2657d52b62ab099347503306826d7905))
* **pr-issue:** never cancel a run on a bot's pull request ([#777](https://github.com/pantheon-org/pantheon-scaffold/issues/777)) ([783c76b](https://github.com/pantheon-org/pantheon-scaffold/commit/783c76bf0279acbfe849d3d25a59edbf5bf0cf1e))
* **release-automerge:** accept every file the node strategy writes ([#715](https://github.com/pantheon-org/pantheon-scaffold/issues/715)) ([60edacb](https://github.com/pantheon-org/pantheon-scaffold/commit/60edacbad9751ff56f8cdce46e89fa8a3f7c3417)), refs [#657](https://github.com/pantheon-org/pantheon-scaffold/issues/657)
* **renovate:** move the fnox guide header with mise.toml in one pull request ([#728](https://github.com/pantheon-org/pantheon-scaffold/issues/728)) ([5f575ae](https://github.com/pantheon-org/pantheon-scaffold/commit/5f575aea2912ce5edc240335e682d1588a37b305))
* **rust-ci:** check testing.yml in check-toolchain-version and pilot the merged layout here ([#756](https://github.com/pantheon-org/pantheon-scaffold/issues/756)) ([195f2b1](https://github.com/pantheon-org/pantheon-scaffold/commit/195f2b1389b7a5240c6b961e85821c81d33e27dd)), refs [#752](https://github.com/pantheon-org/pantheon-scaffold/issues/752)
* **rust-ci:** reject a toolchain channel that is not X.Y.Z ([#791](https://github.com/pantheon-org/pantheon-scaffold/issues/791)) ([fcc25b9](https://github.com/pantheon-org/pantheon-scaffold/commit/fcc25b9844ca99d0ce0563e522fe5da1050bda62))
* **secrets:** do not say a secret was found when betterleaks did not finish ([#814](https://github.com/pantheon-org/pantheon-scaffold/issues/814)) ([1d5ebb0](https://github.com/pantheon-org/pantheon-scaffold/commit/1d5ebb0650ba9d776ec2822d83472952d808dce1))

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

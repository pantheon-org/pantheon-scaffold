# ADR-0078: Check crate dependency direction with a test over cargo metadata

- **Status:** Accepted
- **Date:** 2026-12-24
- **Provenance:** Decided by @thoroc on 2026-12-24, after the trial for the spike [#292](https://github.com/pantheon-org/pantheon-scaffold/issues/292), and recorded in the change that adds this file.

## Context

The shape of the workspace is written in `AGENTS.md` and nothing enforces it. Cargo refuses a cycle of normal dependencies between crates, so `scaffold-core` cannot depend on `scaffold-cli`. It accepts other wrong edges: `scaffold-cli` on `scaffold-release`, or a dev-dependency from `scaffold-core` on `scaffold-package-tests`. #292 proposed [ArchUnitRust](https://github.com/dragonsec-ai/ArchUnitRust) for this, here and as a Builtin for consumers. The trial compared it with a test over `cargo metadata` and with `cargo-deny`'s `wrappers`, on `main` at 4f5d4d6.

## Decision

A test in `crates/scaffold-package-tests` reads `cargo metadata` and fails when a path dependency between this repository's crates, of any kind (normal, dev or build), is not on a list of allowed edges. It also fails when the list names a crate that no longer exists. [#869](https://github.com/pantheon-org/pantheon-scaffold/issues/869) adds it; until then nothing enforces the direction.

The allowed edges are today's five:

| Crate | May depend on |
|---|---|
| `scaffold-cli` | `scaffold-core` |
| `scaffold-release` | `scaffold-core` |
| `scaffold-package-tests` | `scaffold-cli`, `scaffold-core` |
| `scaffold-reporter-worker` | `scaffold-reporter-verify` |

`scaffold-reporter-worker` is outside the workspace, so the test reads its manifest separately.

The test runs where the workspace tests run: the pre-push `test` step and the required `Build, test, lint` check. The hook can be skipped; the required check is the gate.

The package offers consumers no Builtin for this. Module size is not decided here: [#729](https://github.com/pantheon-org/pantheon-scaffold/issues/729) does that.

## Alternatives considered

The pass marks were set before the trial: catch every planted violation the tool claims to cover, fail when a rule matches nothing, give no false report on `main`, pass `cargo deny check`, and add at most 10 seconds to a warm test run.

| | `cargo metadata` test | `cargo-deny` `wrappers` 0.22.3 | ArchUnitRust 0.0.9 |
|---|---|---|---|
| `scaffold-release` on `scaffold-cli`, used in code | caught | caught | caught |
| `scaffold-cli` on `scaffold-release`, used in code | caught | caught | caught |
| The same edge under a renamed dependency | caught | caught | caught |
| Declared in the manifest, not used in code | caught | caught | missed |
| Dev-dependency used only in test code | caught | caught | missed |
| Rule that names a crate or folder that is gone | fails | passes, exit 0 | fails |
| False reports on `main` | none | none | yes, see below |
| New packages in `Cargo.lock` | 0 | 0 | 26 |
| Time of the test itself | 0.04 s | not a test | 1.5 s |

- ArchUnitRust: it reads source, so it misses an edge that only a manifest shows. It is not adopted (`no-archunitrust` in [not-doing](../not-doing.md)).
- `cargo-deny` `wrappers`: no new code, and the required `Cargo Deny` check would hold it. A crate that nothing may depend on needs a placeholder wrapper, which warns on every run, and a renamed crate switches its rule off in silence.
- Cycles between modules: only ArchUnitRust can see them. It counts code under `#[cfg(test)]` and has no setting to leave it out. On `main` it reports 35 cycles; on a copy with the test code removed it reports 12, of which 5 are between a parent module and its child. The other 7 are real and small, for example `contract` with `path_moves`, `contract` with `template`, and `config_name` with `layout` in `scaffold-core`. They were not judged worth a gate.
- Its metrics (method count, instability, distance from the main sequence): they ran, but describe a layered service. There are three traits in the whole workspace, so the distance figure says little here.
- A new workspace member, or one test file per crate: the first is a crate to maintain for one test, the second repeats the rule. `scaffold-package-tests` already holds the cross-crate tests.
- A Builtin for Rust consumers: of the four besides this repository, `pantheon-adr` and `pantheon-journal` have one crate, and `pantheon-agentic-harness-dev-kit` and `pantheon-skill-auditor` have one edge each. A starter rule against module cycles would have failed two of the four on its first run, and in `pantheon-adr` only because of test code.
- Adopt nothing: the wrong edges above stay invisible except in review.

ArchUnitRust checks Rust only. No tool was tried for another language. If a consumer needs one, the candidates to try first are [dependency-cruiser](https://github.com/sverweij/dependency-cruiser) 18.9.1 (MIT) for TypeScript, [import-linter](https://pypi.org/project/import-linter/) 2.18 (BSD 2-Clause) for Python and [go-arch-lint](https://github.com/fe3dback/go-arch-lint) 1.19.3 (MIT) for Go.

## Consequences

- A new edge between crates is a deliberate edit to the list, visible in the diff that adds it.
- No new dependency, and no measurable time added to the tests.
- Cycles between modules stay unchecked. This is an accepted gap.
- A consumer that wants the check writes its own.
- Look at this again when a consumer has several crates whose direction matters. The entry for ArchUnitRust has its own reopening event.

## Evidence

- [#292](https://github.com/pantheon-org/pantheon-scaffold/issues/292), with the scope of the trial
- The table above. The planted violations were made one at a time in scratch clones and reverted, and each candidate passed again afterwards. The tools were Rust 1.96.1, cargo-nextest 0.9.154 and cargo-deny 0.22.3; CI runs cargo-deny 0.20.2.
- [`AGENTS.md`](../../AGENTS.md), the Repository Map, which describes the crates

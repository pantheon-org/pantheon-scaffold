# ADR-0004: Port the remaining TypeScript tooling to Rust and remove bun

- **Status:** Accepted (Phases 0 to 8 done; the bun pin stays for the handover plugin, [ADR-0027](0027-write-the-handover-plugin-in-typescript-outside-the-rust-workspace.md))
- **Date:** 2026-11-15
- **Provenance:** Inferred on 2026-12-06 from [ts-tooling-rust-port.md](../ts-tooling-rust-port.md), which records the owner's answers of 2026-11-15.
- **Legacy refs:** D0 to D5 of the port plan

## Context

After the runner became Rust ([ADR-0003](0003-write-the-runner-in-rust-and-evaluate-pkl-with-the-pinned-binary.md)), release and test tooling stayed in TypeScript on bun: 11 modules and 9 scripts (1,401 lines) and 41 test files (about 4,250 lines). [runner-file-sort.md](../runner-file-sort.md) had sorted them as "Keep" two days earlier. The new input was the owner's question of 2026-11-15 whether a better language existed for them. The plan states that the port gives no new capability and adds risk to a release path that cannot be taken back.

## Decision

Port everything (D0) and the package tests too, so no TypeScript and no bun is left in the repository (D1, owner). The tooling moves into the new crate `crates/scaffold-release`, built in an unprivileged job and passed as an artifact, reusing `scaffold-core` (D2), and `scaffold-release` is mutation-tested (D3). The TypeScript version is deleted within 14 days of one real release and one real promotion on the Rust tools, and the repository owner is responsible (D5).

## Alternatives considered

- **A. Do nothing.** Real option; maintenance looked cheap (three release scripts changed in three commits).
- **C. Port the release tooling, keep bun for the 21 package tests.** Dropped by the owner: two toolchains for contributors and the bun pin stays.
- **D. Delete only the TypeScript duplicates of Rust modules.** Impossible: live TypeScript release code imports them.

## Consequences

- bun leaves the release job, which removes a pinned supply-chain input and the `--no-write` workaround for bun consuming `--dry-run`.
- Release code is tested in Rust beside the runner's.
- Phase 8 deleted `runner/package.json` (#427). `mise.toml` still pins bun, because the handover plugin of ADR-0027 is TypeScript; the goal of removing bun from the release job holds.

## Evidence

- [ts-tooling-rust-port.md](../ts-tooling-rust-port.md), [runner-file-sort.md](../runner-file-sort.md)
- #128 (the plan), #130 and #132 (release and promote from Rust)

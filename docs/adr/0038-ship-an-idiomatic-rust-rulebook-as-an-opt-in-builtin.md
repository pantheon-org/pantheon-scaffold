# ADR-0038: Ship an idiomatic Rust rulebook as an opt-in Builtin

- **Status:** Accepted
- **Date:** 2026-12-15
- **Provenance:** Decided by the owner (thoroc) on 2026-12-15 in the project thread that asked for the rulebook: they chose "rule here plus an opt-in Builtin" over "on by default" and "rule here only", and accepted this record ([#429](https://github.com/pantheon-org/pantheon-scaffold/issues/429)).

## Context

The repository's code is Rust, but its agent rules cover TypeScript only (`.agents/rules/typescript.md`), and clippy runs with `clippy::all` alone. The owner asked for a rulebook for idiomatic Rust based on [mre/idiomatic-rust](https://github.com/mre/idiomatic-rust), applied here and offered to the other Rust repositories that render this package. That list is links only; the rules have to be distilled from the resources it links to, two of which (Rust Design Patterns, MPL-2.0, and Canonical's Rust Best Practices, GPL-3.0) cannot be copied into an MIT/Apache package.

## Decision

The rulebook is `.agents/rules/rust.md`, written in our own words, each rule naming its source. Every rule that a lint can check names the lint, and this workspace enables those lints in `Cargo.toml`, so clippy, the `hk` pre-push hook and CI enforce them.

Consumers get the same rule from a new Builtin, `rust-idioms`, which is **off by default** and turned on with `options.rustIdioms = true`. When on, it renders the rule as `.agents/rules/rust.md` (an owned file, kept in step by `check`) and adds the rule's lints to the `rust-ci` Clippy step. It is a Rust Builtin: `ecosystem = "typescript"` leaves it out.

## Alternatives considered

- **On by default.** Every Rust consumer would get the rule and the stricter Clippy step on its next upgrade. Clippy with the lint set reports findings in `pantheon-adr`, `pantheon-journal` and `pantheon-skill-auditor` today, so the upgrade would turn their CI red. That needs the enforcement, warning and migration path of [consumer-impact.md](../../.agents/rules/consumer-impact.md), a much larger change. The owner chose the opt-in.
- **Rule in this repository only.** Simplest, but other Rust repositories would copy the file by hand and drift from it.
- **A skill instead of a rule.** A skill is loaded on demand; a rule is read on every change, which is what a coding standard needs.

## Consequences

- A consumer opts in with one option, and leaves again by removing it; nothing changes for the others.
- The rule is versioned with the package, so an opted-in consumer moves to a new rule with `upgrade`.
- A consumer that opts in may see Clippy fail on existing code. That is the purpose of opting in.
- The lints that are too noisy to enforce now (`missing_errors_doc`, `missing_panics_doc`) are guidance only in the rule; bringing this repository into line is follow-up work, as is moving `Result<_, String>` to typed errors.

## Evidence

- [`.agents/rules/rust.md`](../../.agents/rules/rust.md)
- Issue [#429](https://github.com/pantheon-org/pantheon-scaffold/issues/429)

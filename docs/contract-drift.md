# The contract drift guard

`contract.schema.json` is the one JSON document the pkl package renders and the runner reads (decision 44). It is not
hand-written: it is **generated from the Rust types** and committed, and the package is checked against it. Three things have to
agree, and two of them are generated:

| Role | Where it lives | How it is kept true |
|---|---|---|
| The source of truth | `crates/scaffold-core/src/contract.rs` | The `serde` types and their doc comments. |
| The declaration | `contract.schema.json` | Generated from those types by `crates/scaffold-core/examples/render-contract-schema.rs`, with `schemars`. Committed, and compiled into the runner. |
| The producer | `pkl/Config.pkl` | Renders the document; checked against the declaration. |

Drift is not always loud. `schemaVersion` catches a *version* mismatch, but not a field that one copy renamed while another kept
reading the old name. The failure then waits for a released package and a released runner to meet, which is a consumer's `render`
failing, or a field read as `null` when it should hold a value. For a contract file that is catastrophic, so every commit that can
move one of the three checks the others.

## The schema is generated

`crates/scaffold-core/examples/render-contract-schema.rs` writes `contract.schema.json` from the types in `contract.rs`:

```bash
cargo run -p scaffold-core --example render-contract-schema --features schema
```

The generator is behind the `schema` Cargo feature, so `schemars` is not compiled into the released runner. The runner reads the
committed file (`include_str!`), which is the published declaration a consumer or an editor can read.

`schemars` derives the shape — properties, `required`, the `FileClass` and `Mode` enums, `additionalProperties: false` from
`deny_unknown_fields`. `contract_schema.rs` then makes the output the schema this repository publishes:

- An `Option<T>` field is omitted when unset, never written as `null`, so the type is `T` and not `[T, null]`.
- `format` is removed: the in-house validator in `schema.rs` does not read it, and a keyword it ignores is a rule nothing enforces.
- The constraints a derive cannot read are added: `const` for `schemaVersion`, the 40-hex `pattern` for a pin `sha`, the Preset
  path `pattern`, `minLength: 1` on the names and paths, and `minimum: 0` on the counters.
- The published header is set: `$id`, the draft 2020-12 `$schema`, the title and the description.

The tests are two layers, on purpose:

- `contract_drift` (in `scaffold-core`, no feature needed) compares the **committed** schema with the Rust types: top-level and
  nested key sets, `required` against the fields without `Option`, every property's JSON type, the enums, the `schemaVersion`
  constant, `additionalProperties: false` at every object level, and the keyword subset the validator implements. It also
  validates a fully populated document and reads it back. A hand edit of the schema fails here even without the generator.
- `contract_drift::the_committed_schema_is_what_the_generator_writes` (with `--features schema`) compares the committed file with
  the generator's output, so a type change that was not regenerated fails. The message names the command to run.
- `contract_schema`'s unit tests (with `--features schema`) cover the normalisation branches, including the empty type list that
  no current field produces, so a mutant in the generator is caught rather than missed.

## The package side

`crates/scaffold-package-tests/tests/contract_schema.rs` evaluates this repository's `.scaffold.pkl` through the real pkl binary and
the runner's `parse_contract`, then compares the rendered contract with the schema:

- Every property the package renders is one the schema declares, and every property the schema requires is rendered.
- Every declared property the package does not render is listed in `RUNNER_ONLY` with its reason. Adding a property to the schema
  without rendering it, or rendering one that was listed as runner-only, fails until the list is updated.

`RUNNER_ONLY` has four entries today:

| Property | Why the package does not render it | Safe because |
|---|---|---|
| `packageUri` | `Config.pkl` sets it from the `package://` URI the package is loaded from, which a local checkout has not got | A released package always renders it; a local render is not a released package |
| `securityBuiltins` | The package has no list of Security-owned builtins yet | The runner's preflight reads the field when a package emits it; nothing depends on the package emitting it yet |
| `duplicateIgnore` | `Config.pkl` renders it only when `options.duplicateIgnore` lists a file, and this repository ignores none | The `builtin_tools` package test renders it from a config that sets the option |
| `deprecations` | `Config.pkl` renders it only when the options set a deprecated option, and this repository sets none | The `issue_review` package test renders it from a config that sets `backlogReadiness` and `issueReview.fieldId` |

`localFiles` is also rendered only when a config sets its option (`options.localFiles`, [ADR-0099](adr/0099-require-a-reason-for-each-local-file-in-a-repository-that-opts-in.md)), but this repository sets it, so it needs no entry.

`securityBuiltins` is the field for the security tools the scaffold plans to import, such as code quality (SonarCloud, Snyk) and
secret detection (Kingfisher, Betterleaks). The schema and the runner already accept it; the package does not produce it. The
`RUNNER_ONLY` entry is the honest record of that gap: implementing it in the package must delete the entry, and adding another gap
needs a row in the table and a decision.

## Where it runs

- **Pre-commit.** The `contract-schema` step in `hk.pkl` covers the schema, `contract.rs`, the generator, `scaffold.pkl` and
  `pkl/`. Its `fix` runs the generator, stages the result and runs both guards; its `check` runs the guards without writing. It is
  part of the `pre-commit`, `fix` and `check` hooks.
- **CI.** `.github/workflows/ci-contract-schema.yml` runs on every pull request and every push to `main`, with no path filter, so
  `Contract schema drift` is a required check of `protect-main.json`. It runs both guards with `--features schema`, regenerates the
  schema and fails if `contract.schema.json` is not what the generator writes, and lints the generator. The ruleset is applied by
  hand ([.github/rulesets/README.md](../.github/rulesets/README.md)); the workflow reports on every pull request whether or not the
  ruleset has been re-imported. The mutation job also runs `scaffold-core` with `--features schema`: the generator is behind the
  feature, and without it cargo-mutants cannot see the generator and every mutant there is missed.
- **The workspace tests.** `cargo test --workspace` runs the package guard and the committed-schema guard. The staleness test needs
  the feature, so run it as below when changing a type.

```bash
cargo run -p scaffold-core --example render-contract-schema --features schema
cargo test -p scaffold-core --lib contract_drift --features schema --locked
cargo test -p scaffold-core --lib contract_schema --features schema --locked
cargo test -p scaffold-package-tests --test contract_schema --locked
```

## Changing the contract safely

Work from the repository root. The success check is the four commands in the section above exiting 0, with `contract.schema.json` regenerated rather than edited.

1. Change the types in `crates/scaffold-core/src/contract.rs`, never `contract.schema.json`.
2. Run `cargo run -p scaffold-core --example render-contract-schema --features schema`, and commit the file it writes.
3. Decide whether the change is compatible. A new optional property is; a rename, a removal or a new required property is not, and
   needs a new `schemaVersion` and a runner that refuses the old document clearly. Record the decision as an ADR ([adr.md](../.agents/rules/adr.md)).
4. If the package must render the new property, change `pkl/Config.pkl`, and remove the property from `RUNNER_ONLY` if it was there.
5. Update this page, `docs/runner-lifecycle.md` and any page that describes the field. Run the commands above, then the
   [validation commands](../.agents/rules/validation.md). If the change moves what a repository renders, refresh the frozen
   baseline in the same commit ([rendered-files.md](../.agents/rules/rendered-files.md#the-frozen-baseline)).

An example of a compatible change: `builtins` on a file is an optional list of the Builtins that render it, added without a new `schemaVersion`
([ADR-0051](adr/0051-record-the-builtin-behind-each-file-in-the-manifest.md)). The runner copies it into the manifest, and an older runner ignores it. `replacedJobs` on a workflow file is another: the jobs a Preset replaced whole with `Workflow.replaceJob`, which `check` names. The package renders it only when a Preset replaces a job, so a repository that does not use the helper sends no new property to an older runner. `addedJobs` follows the same pattern for the jobs a Preset adds with `Workflow.addJob` (#773): rendered only when a Preset adds a job, and refused by an older runner, which rejects any property it does not know, so a repository that calls `addJob` needs the runner that reads it. `removedJobs` does the same for the built-in jobs a Preset removes with `Workflow.removeJob` (#774). `deprecations` follows it too (#757): the deprecated options the config sets, each with what to do instead, rendered only while the config sets one, so only such a config needs the runner that reads it. Each helper that a `check` line names gets its own list. The Preset path `pattern` accepting `.scaffold/presets/` beside `presets/` (#622, [ADR-0062](adr/0062-keep-a-consumers-scaffold-files-under-scaffold-and-move-them-on-render.md)) is a third: a config that lists only `presets/` paths is valid for both runners, and an older runner refuses a `.scaffold/presets/` path with `#/presets/0: does not match`, so a repository moves its Presets with the runner that reads them. `recipe` on a `builtinTools` entry names the workflow recipe that merges the Builtin (#775). It is optional to the schema, but the package renders it for every Builtin of a recipe, so an older runner refuses such a contract: package and runner move together, as `upgrade` moves them. `securitySettings` is the same case (#1000): the four GitHub security settings the repository asks for, which `pantheon-scaffold settings` compares with GitHub. The package always renders it, so an older runner refuses the contract, and a runner that reads a package older than the option finds no `securitySettings` and says to upgrade.

An example of one that raised the version: `moves`, the files the package has moved, took `schemaVersion` to 4 ([ADR-0074](adr/0074-declare-a-moved-file-in-the-contract-and-move-it-on-render.md)).
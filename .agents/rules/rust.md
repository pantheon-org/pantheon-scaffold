# Idiomatic Rust

These rules apply to every Rust file in this repository. They are a short, enforceable distillation of the
resources collected in [mre/idiomatic-rust](https://github.com/mre/idiomatic-rust), mainly the
[Rust API Guidelines](https://rust-lang.github.io/api-guidelines/), [Rust Design Patterns](https://rust-unofficial.github.io/patterns/),
[Elements of Rust](https://github.com/ferrous-systems/elements-of-rust) and
[Canonical's Rust Best Practices](https://canonical.github.io/rust-best-practices/). The rules are written here
in our own words; each names its source so a reader can follow the reasoning there. A `C-…` tag is the API
Guidelines' own identifier.

Where a rule can be checked by a tool, the tool is the rule: clippy and rustfmt run in the hooks and in CI, and
the lint that enforces a rule is named beside it. The rest is for authors and reviewers.

Code that predates this file is moved towards it when it is touched. A rule is never a reason for a drive-by
rewrite in an unrelated change: bringing old code into line is a change of its own.

This file is rendered by the `rust-idioms` Builtin of
[pantheon-scaffold](https://github.com/pantheon-org/pantheon-scaffold) (`options.rustIdioms = true`). Change it
there, not here: `check` fails when the copy drifts.

## Rule 1: The compiler and clippy have the last word

- `cargo fmt` formats; nobody argues about layout.
- `cargo clippy --all-targets -- -D warnings` is clean. Warnings are denied **on the command line in CI**, not
  with `#![deny(warnings)]` in the source, which breaks the build whenever a new toolchain adds a lint
  (Patterns: anti-pattern `#[deny(warnings)]`).
- Silence a lint at the narrowest scope, with `#[expect(clippy::…, reason = "…")]`, not `#[allow]`: `expect`
  fails once the lint no longer fires, so dead suppressions do not pile up.

## Rule 2: Errors are values; panics are bugs

- A function that can fail for a reason the caller could act on returns `Result`. `panic!`, `unwrap()` and
  indexing out of bounds are for broken invariants, never for bad input, a missing file or a failed command.
- Library code defines an error type: an `enum` with one variant per cause the caller can tell apart, deriving
  `Debug` and implementing `Display` and `std::error::Error` (`thiserror` writes this for you). It keeps the
  source error through `#[source]`/`#[from]` rather than flattening it into a string (C-GOOD-ERR; Canonical,
  error discipline).
- Binary code may collect errors into one opaque type (`anyhow::Error` or `Box<dyn Error>`), and adds context
  where the error crosses a boundary: which file, which command, which repository.
- `Result<T, String>` is a stopgap, not a design: a string cannot be matched on, and it loses the source chain.
- Propagate with `?`. Do not write `match` blocks that only re-wrap `Err(e) => return Err(e.into())`.
- When a panic is the right call, use `expect("…")` and word the message as the invariant that was broken
  (`"the manifest was validated before render"`), not as the symptom (`"failed"`) (Canonical: panic calmly).
- Error and panic messages start lowercase and have no trailing full stop, so they compose into a chain
  (`reading scaffold.pkl: file not found`).
- Every public function that can fail or panic documents it under `# Errors` and `# Panics` (C-FAILURE;
  `clippy::missing_errors_doc`, `clippy::missing_panics_doc`).

```rust
// ❌ the caller cannot tell a missing file from a bad one
fn load(path: &Path) -> Result<Manifest, String> { … }

// ✅
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("reading {path}")]
    Read { path: PathBuf, #[source] source: io::Error },
    #[error("parsing {path}")]
    Parse { path: PathBuf, #[source] source: serde_json::Error },
}
fn load(path: &Path) -> Result<Manifest, LoadError> { … }
```

## Rule 3: Make invalid states unrepresentable

- Wrap a primitive that carries meaning in a newtype: `struct Version(semver::Version)`, `struct
  RepoSlug(String)`, validated once in its constructor (C-NEWTYPE; Patterns: Newtype).
- A parameter that selects behaviour is an `enum`, not a `bool` or an `Option` (C-CUSTOM-TYPE):
  `render(Mode::DryRun)` reads at the call site; `render(true)` does not.
- A value with several states is an `enum` whose variants hold only the data valid in that state, not a struct
  of `Option` fields that are set together.
- Validate at the boundary (argument parsing, file loading) and pass the validated type inward, so inner
  functions cannot be handed unchecked data (C-VALIDATE).
- A struct with many optional fields gets a builder or `Default` plus struct-update syntax, not a constructor
  with eight positional arguments (C-BUILDER; Patterns: Default).

## Rule 4: Match exhaustively

- Match every variant by name. A `_ =>` arm on an enum you own hides the next variant someone adds
  (Canonical: exhaustively match to draw attention; `clippy::wildcard_enum_match_arm`).
- Destructure a struct in full when every field must be handled, so a new field is a compile error rather than
  a silent omission (`let Config { a, b, .. }` only when ignoring the rest is the point).
- Use `let … else` to bind or bail early instead of nesting `if let` or `match` (Elements of Rust: combating
  rightward pressure; `clippy::manual_let_else`).
- Prefer named fields to tuple indices: `pair.0` and `pair.1` say nothing (Canonical: avoid numeric
  tuple-indexing).

## Rule 5: Borrow in arguments, own in return values

- Take the most general borrowed form: `&str` not `&String`, `&[T]` not `&Vec<T>`, `&Path` not `&PathBuf`
  (Patterns: use borrowed types for arguments; `clippy::ptr_arg`).
- Take `impl AsRef<Path>` or `impl Into<String>` only when it saves callers a conversion they would otherwise
  write; do not make every function generic (C-GENERIC, weighed against compile time and readability).
- Take ownership (`String`, `Vec<T>`) only when the function stores or consumes the value. Let the caller
  decide where to clone (C-CALLER-CONTROL).
- Return values; do not fill out-parameters (C-NO-OUT).
- A `clone()` added to quiet the borrow checker is a design smell: restructure the borrow, or clone once with
  a comment saying why (Patterns: anti-pattern clone to satisfy the borrow checker; `clippy::redundant_clone`).
- Use `std::mem::take` or `mem::replace` to move a value out of a `&mut` field instead of cloning it
  (Patterns: `mem::take`).

## Rule 6: Iterators over index loops

- Iterate collections directly (`for item in &items`) or with adaptors (`map`, `filter`, `enumerate`, `zip`).
  Index loops (`for i in 0..v.len()`) are for algorithms that genuinely need the index arithmetic
  (`clippy::needless_range_loop`).
- Collect a sequence of `Result`s with `collect::<Result<Vec<_>, _>>()` to stop at the first error (Elements of
  Rust: pulling the first error out of an iterator).
- Build strings with `format!`, `write!` or `join`, not repeated `push_str` with temporaries (Patterns:
  concatenating strings with `format!`).
- Avoid indexing (`v[i]`, `map[&k]`) where the index comes from outside the function; use `get` and handle
  `None` (`clippy::indexing_slicing` in code that parses input).

## Rule 7: Use the standard traits and conversions

- Public types derive or implement `Debug`, and the common traits that make sense for them: `Clone`, `PartialEq`,
  `Eq`, `Hash`, `Default`, `Ord` (C-COMMON-TRAITS, C-DEBUG; `missing_debug_implementations`).
- Conversions are `From`/`TryFrom`/`AsRef`, not ad-hoc `to_x()` free functions (C-CONV-TRAITS). Implement
  `From`, never `Into` (`clippy::from_over_into`).
- Parsing from text is `FromStr`, so `"…".parse::<T>()` works.
- Never use `as` to convert between numeric types where the value may not fit: use `From` when it is lossless
  and `TryFrom` when it is not (`clippy::cast_possible_truncation`, `clippy::cast_sign_loss`,
  `clippy::cast_lossless`).
- Constructors are inherent associated functions: `new` for the obvious one, `with_…`/`from_…` for the others
  (C-CTOR).
- Do not implement `Deref` to fake inheritance; only smart pointers deref (C-DEREF; Patterns: anti-pattern
  deref polymorphism).

## Rule 8: Name things the Rust way

- Casing follows RFC 430: `UpperCamelCase` types and traits, `snake_case` functions, modules and variables,
  `SCREAMING_SNAKE_CASE` constants. Acronyms are words: `Uuid`, not `UUID` (C-CASE).
- Conversion prefixes carry cost: `as_` is free and borrows, `to_` is expensive or allocates, `into_` consumes
  `self` (C-CONV).
- Getters are named after the field, without `get_` (`fn name(&self)`), unless there is a single obvious thing
  to get, as in `Cell::get` (C-GETTER).
- Iterator methods are `iter`, `iter_mut` and `into_iter` (C-ITER).
- Do not repeat the module in the item: `config::Config` is fine, `config::ConfigLoader::load_config` is not
  (`clippy::module_name_repetitions`).

## Rule 9: Keep modules small and the surface private

- Fields are private unless the type is plain data; expose behaviour through methods (C-STRUCT-PRIVATE).
- Default to `pub(crate)`; make an item `pub` only when another crate uses it.
- Mark a public enum or struct that will grow `#[non_exhaustive]`, so adding to it is not a breaking change
  (Patterns: privacy for extensibility).
- Import items by name; do not glob-import (`use foo::*`) outside a `prelude` and `use super::*` in a test
  module (Canonical: import discipline; `clippy::wildcard_imports`).
- Group imports `std`/`core`/`alloc`, then third-party crates, then `crate`/`super`/`self`, one blank line
  between groups.

## Rule 10: Document the public surface and test through it

- Every public item has a doc comment that says what it does and, where it is not obvious, why. A crate or
  module root has a `//!` overview (C-CRATE-DOC; `missing_docs` on library crates).
- Examples in doc comments compile and run as doctests, and use `?`, not `unwrap()` (C-QUESTION-MARK).
- Tests live in a `#[cfg(test)] mod tests` beside the code for unit tests, and under `tests/` for the public
  API. `unwrap()` and `expect()` are fine in tests.
- Comments explain why, not what. Delete commented-out code; git keeps it.

## Rule 11: `unsafe` is forbidden unless an ADR allows it

- Crates set `unsafe_code = "forbid"` in `[lints.rust]`. A crate that needs `unsafe` (FFI, a measured
  hot path) records the decision as an ADR, keeps the `unsafe` in one small module, and documents each block
  with a `// SAFETY:` comment saying why the invariants hold (Patterns: contain unsafety in small modules;
  `clippy::undocumented_unsafe_blocks`).

## Rule 12: Keep it simple

- Write the obvious code first. A trait with one implementation, a generic with one instantiation, or a macro
  that saves three lines is cost without benefit until a second case arrives (YAGNI).
- Prefer a function to a method on a type that only exists to hold it, and a module of functions to a
  "manager" struct.
- Measure before optimising; prefer clarity until a benchmark says otherwise.

## Enforcement

`clippy::all` already covers `ptr_arg`, `needless_range_loop` and `from_over_into`. The Builtin adds the other
lints these rules name to the `rust-ci` Clippy step, so CI fails on them:

```bash
cargo clippy --workspace --all-targets --locked -- \
  -W clippy::cast_lossless -W clippy::cast_possible_truncation -W clippy::cast_possible_wrap \
  -W clippy::cast_sign_loss -W clippy::manual_let_else -W clippy::undocumented_unsafe_blocks \
  -W clippy::wildcard_imports -W missing_debug_implementations -D warnings
```

The two documentation lints of Rule 2 are not in the Builtin's Clippy step yet: an opted-in repository would
fail until every public function documents its errors and panics, so adding them to the Builtin waits on a
runner warning and migration path for existing repositories. `pantheon-scaffold` turns them on in its own
`Cargo.toml`, and a repository whose code documents these public functions can turn them on the same way:

```toml
missing_errors_doc = "warn"
missing_panics_doc = "warn"
```

Turn the same lints on in the workspace `Cargo.toml`, so a local `cargo clippy`, an editor and a pre-push hook
give the answer CI gives (add the two documentation lints too once your code meets them):

```toml
[workspace.lints.rust]
unsafe_code = "forbid"
missing_debug_implementations = "warn"

[workspace.lints.clippy]
all = { level = "warn", priority = -1 }
cast_lossless = "warn"
cast_possible_truncation = "warn"
cast_possible_wrap = "warn"
cast_sign_loss = "warn"
manual_let_else = "warn"
missing_errors_doc = "warn"
missing_panics_doc = "warn"
undocumented_unsafe_blocks = "warn"
wildcard_imports = "warn"
```

A cast that a range check makes safe keeps its `as` under `#[expect(clippy::cast_…, reason = "…")]`, with the
check named in the reason. A type that holds a closure or a secret implements `Debug` by hand and leaves that
field out.

Some lints the rules name are not enforced, so they are checked in review: `redundant_clone`, which is still in
clippy's nursery; and `indexing_slicing`, `wildcard_enum_match_arm` and `module_name_repetitions`, which are too
noisy for a whole workspace. Turn one on for the module where its rule matters (input parsing, an enum that
grows).

## Further reading

The rules above are a floor. For the reasoning behind them and for what they leave out (async, concurrency,
macros, FFI), start with the [mre/idiomatic-rust](https://github.com/mre/idiomatic-rust) list, in particular
the [API Guidelines checklist](https://rust-lang.github.io/api-guidelines/checklist.html) and corrode's
[Pitfalls of Safe Rust](https://corrode.dev/blog/pitfalls-of-safe-rust/) and
[Patterns for Defensive Programming in Rust](https://corrode.dev/blog/defensive-programming/).

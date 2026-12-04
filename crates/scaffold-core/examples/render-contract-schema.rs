//! Writes `contract.schema.json` from the contract types in `contract.rs`.
//!
//! Run it after changing a contract type, and commit the file it writes:
//!
//! ```bash
//! cargo run -p scaffold-core --example render-contract-schema --features schema
//! ```
//!
//! `cargo test -p scaffold-core --lib contract_drift` fails when the committed file is stale, and the `contract-schema` hk step
//! and the `Contract schema drift` CI job run that check. `docs/contract-drift.md` is the page.

use std::path::Path;

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let path = root.join("contract.schema.json");
    std::fs::write(&path, scaffold_core::contract_schema::render_pretty())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    println!("{}", path.display());
}

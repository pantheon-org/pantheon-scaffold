//! The steps of the scenarios in `features/`, run by `cargo test --manifest-path features/Cargo.toml --test bdd` (the `test:bdd` mise
//! task). A scenario with a step that has no definition fails, so a criterion cannot pass by being skipped.

use cucumber::{given, then, when, World};

#[derive(Debug, Default, World)]
struct Numbers {
    value: i64,
}

#[given(expr = "the number {int}")]
fn the_number(world: &mut Numbers, n: i64) {
    world.value = n;
}

#[when(expr = "I add {int}")]
fn add(world: &mut Numbers, n: i64) {
    world.value += n;
}

#[then(expr = "the result is {int}")]
fn the_result_is(world: &mut Numbers, n: i64) {
    assert_eq!(world.value, n);
}

#[tokio::main]
async fn main() {
    Numbers::cucumber()
        .fail_on_skipped()
        .run_and_exit(env!("CARGO_MANIFEST_DIR"))
        .await;
}

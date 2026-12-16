//! The baseline scripts of `runner/scripts/builtins-baseline/`: `snapshot`, `compare`, `freeze`, `packaged` and `check` (which snapshots
//! the current directory and compares it with a baseline, as `check.sh` does).

pub mod compare;
pub mod freeze;
pub mod packaged;
pub mod snapshot;

#[cfg(test)]
mod tests;

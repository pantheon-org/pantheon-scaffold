//! The package built the way a release builds it, for a test that loads it from its package URI.

use std::path::Path;
use std::process::Command;

/// Builds the package of the pkl project in `source` into `out`.
///
/// # Panics
///
/// Panics when pkl does not start or cannot build the package.
pub fn build_package(source: &Path, out: &Path) {
    let built = Command::new("pkl")
        .args(["project", "package"])
        .arg(source)
        .arg("--output-path")
        .arg(out)
        .output()
        .expect("pkl runs");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
}

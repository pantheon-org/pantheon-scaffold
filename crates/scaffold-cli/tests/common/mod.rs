//! Helpers the integration tests share.

use std::path::Path;
use std::process::Command;

/// Writes an executable script. `install` makes the file, so this process never holds it open for writing: a fork from another test
/// thread would keep a copy of that descriptor, and starting the script would fail with ETXTBSY ("text file busy").
pub fn program(path: &Path, text: &str) {
    let source = path.with_extension("txt");
    std::fs::write(&source, text).unwrap();
    let status = Command::new("install")
        .args(["-m", "755"])
        .args([&source, path])
        .status()
        .unwrap();
    assert!(status.success(), "install {}", path.display());
}

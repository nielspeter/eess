//! The vendored Ruff crates' manifests say nothing of publishing: `deny.toml` skips a private crate,
//! so `publish = false` in a vendored manifest would leave its licence unjudged (patch 1, in this
//! crate's `Cargo.toml`).

use std::fs;
use std::path::Path;

#[test]
fn no_vendored_manifest_is_private_to_cargo_deny() {
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/ruff");
    let mut manifests = 0;
    for entry in fs::read_dir(&vendor).unwrap() {
        let manifest = entry.unwrap().path().join("Cargo.toml");
        let Ok(text) = fs::read_to_string(&manifest) else {
            continue;
        };
        manifests += 1;
        assert!(
            !text
                .lines()
                .any(|line| line.trim_start().starts_with("publish")),
            "{}: names `publish`, so cargo-deny would not judge its licence",
            manifest.display()
        );
    }
    assert_eq!(manifests, 7, "the seven vendored crates");
}

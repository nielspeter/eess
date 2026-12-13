//! What eess-py's resolver reads otherwise than importlib can be asked (plan 0686, tasks 24 and
//! 27; ADR-026 clause 3): a file's module name where no root, no suffix or no name makes one, and a
//! search entry it cannot read. No CPython answer to record: eess-py's own reading, each pinned.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: it stops on what it cannot set up"
)]

use std::fs;
use std::path::{Path, PathBuf};

use eess_py_native::resolve::{Environment, Found, Resolver, Root};

/// A fresh tree of its own under the test's temporary folder.
fn tree(name: &str) -> PathBuf {
    let tree = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&tree);
    fs::create_dir_all(tree.join("root/pkg")).unwrap();
    fs::write(tree.join("root/pkg/__init__.py"), "").unwrap();
    fs::write(tree.join("root/pkg/mod.py"), "").unwrap();
    tree
}

fn resolver(tree: &Path, sys_path: Vec<PathBuf>) -> Resolver {
    Resolver::new(
        Environment {
            sys_path,
            stdlib_module_names: ["os".to_owned()].into(),
            ..Environment::default()
        },
        vec![Root {
            path: tree.join("root"),
            reason: "given".to_owned(),
        }],
    )
}

#[test]
fn a_file_is_a_module_only_where_a_root_a_suffix_and_names_make_one() {
    let tree = tree("module-names");
    let resolver = resolver(&tree, Vec::new());
    assert_eq!(
        resolver.module_of(&tree.join("root/pkg/mod.py")),
        Some(("pkg.mod".to_owned(), false))
    );
    assert_eq!(
        resolver.module_of(&tree.join("root/pkg/__init__.py")),
        Some(("pkg".to_owned(), true))
    );
    // Outside every root; not Python; a part that is no name; the root's own `__init__`.
    assert_eq!(resolver.module_of(&tree.join("elsewhere/x.py")), None);
    assert_eq!(resolver.module_of(&tree.join("root/pkg/data.txt")), None);
    assert_eq!(resolver.module_of(&tree.join("root/my-pkg/x.py")), None);
    assert_eq!(resolver.module_of(&tree.join("root/__init__.py")), None);
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        let odd = tree
            .join("root")
            .join(std::ffi::OsStr::from_bytes(b"\xff.py"));
        assert_eq!(resolver.module_of(&odd), None);
    }
    // A relative import from a file no root holds names no module.
    let outside = resolver.resolve_import(&tree.join("elsewhere/x.py"), 1, Some("y"), None);
    assert_eq!((outside.module, outside.found), (None, Found::NotFound));
}

#[test]
fn a_search_entry_that_is_a_file_is_declined_by_name() {
    let tree = tree("zip-entry");
    let archive = tree.join("lib.zip");
    fs::write(&archive, "").unwrap();
    let resolver = resolver(&tree, vec![tree.join("missing"), archive.clone()]);
    let declined = Found::Declined {
        reason: "zip-path-entry",
        entry: archive,
    };
    // Not in the root: the search passes the missing folder and reaches the archive, which it
    // cannot read.
    assert_eq!(resolver.find("elsewhere"), declined);
    // A submodule of a module that search declines is declined too; asked again, from the cache.
    assert_eq!(resolver.find("elsewhere.inner"), declined);
    assert_eq!(resolver.find("elsewhere"), declined);
    // Found in the root first, the archive is never reached.
    assert!(matches!(resolver.find("pkg.mod"), Found::File { .. }));
}

#[cfg(unix)]
#[test]
fn a_folder_entry_that_is_no_name_or_points_nowhere_is_skipped() {
    use std::os::unix::ffi::OsStrExt;
    let tree = tree("odd-entries");
    fs::write(
        tree.join("root")
            .join(std::ffi::OsStr::from_bytes(b"odd\xff.py")),
        "",
    )
    .unwrap();
    std::os::unix::fs::symlink(tree.join("nowhere.py"), tree.join("root/broken.py")).unwrap();
    let resolver = resolver(&tree, Vec::new());
    assert_eq!(resolver.find("broken"), Found::NotFound);
    assert!(matches!(
        resolver.find("pkg"),
        Found::File { package: true, .. }
    ));
}

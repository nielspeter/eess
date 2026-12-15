//! What eess-py's resolver reads otherwise than importlib can be asked (plan 0686, tasks 24 and
//! 27; ADR-026 clause 3): a file's module name where no root, no suffix or no name makes one, and a
//! search entry it cannot read. No CPython answer to record: eess-py's own reading, each pinned.
#![expect(
    clippy::unwrap_used,
    reason = "an integration test: it stops on what it cannot set up"
)]

use std::fs;
use std::path::{Path, PathBuf};

use eess_py_native::PyVersion;
use eess_py_native::facts;
use eess_py_native::resolve::{
    Decline, Environment, Found, Resolver, Root, assigns_path, dynamic_imports,
};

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
    resolver_in(
        tree,
        Environment {
            sys_path,
            ..Environment::default()
        },
    )
}

fn resolver_in(tree: &Path, environment: Environment) -> Resolver {
    Resolver::new(
        Environment {
            stdlib_module_names: ["os".to_owned()].into(),
            ..environment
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
        reason: Decline::ZipPathEntry,
        by: archive.display().to_string(),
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

#[test]
fn what_another_finder_may_find_is_declined_by_its_name() {
    let tree = tree("other-finders");
    let finders = resolver_in(
        &tree,
        Environment {
            meta_path_finders: vec!["_EditableFinder".to_owned()],
            ..Environment::default()
        },
    );
    // A strict editable install's finder may find what no folder holds: never "not found".
    assert_eq!(
        finders.find("editable_pkg"),
        Found::Declined {
            reason: Decline::MetaPathFinder,
            by: "_EditableFinder".to_owned()
        }
    );
    // What a folder holds, or the standard library names, is found as ever.
    assert!(matches!(finders.find("pkg.mod"), Found::File { .. }));
    assert_eq!(finders.find("os"), Found::Stdlib);
    let pth = resolver_in(
        &tree,
        Environment {
            pth_import_lines: vec!["import _virtualenv".to_owned()],
            ..Environment::default()
        },
    );
    assert_eq!(
        pth.find("injected"),
        Found::Declined {
            reason: Decline::PthImport,
            by: "import _virtualenv".to_owned()
        }
    );
    // Without either, not found is not found.
    assert_eq!(
        resolver(&tree, Vec::new()).find("injected"),
        Found::NotFound
    );
}

#[test]
fn the_running_script_and_a_package_that_assigns_its_path_are_declined() {
    let tree = tree("declines");
    let plain = resolver(&tree, Vec::new());
    for name in ["__main__", "__main__.x"] {
        assert_eq!(
            plain.find(name),
            Found::Declined {
                reason: Decline::Main,
                by: "__main__".to_owned()
            }
        );
    }
    // Every form that names `__path__`, or declares a namespace, is read as assigning it.
    for source in [
        "__path__ = __import__('pkgutil').extend_path(__path__, __name__)\n",
        "__path__[:] = []\n",
        "__path__.append('x')\n",
        "__path__ += ['x']\n",
        "import sys\nsys.modules[__name__].__path__ = []\n",
        "globals()['__path__'] = []\n",
        "__import__('pkg_resources').declare_namespace(__name__)\n",
    ] {
        assert!(assigns_path(source), "{source}");
    }
    assert!(!assigns_path("import os\nos.sep\n"));
    // A submodule no file holds, of such a package, is declined; one a file holds is found.
    fs::write(
        tree.join("root/pkg/__init__.py"),
        "__path__ = __import__('pkgutil').extend_path(__path__, __name__)\n",
    )
    .unwrap();
    let assigner = resolver(&tree, Vec::new());
    let declined = Found::Declined {
        reason: Decline::AssignsPath,
        by: "pkg".to_owned(),
    };
    assert_eq!(assigner.find("pkg.elsewhere"), declined);
    assert!(matches!(assigner.find("pkg.mod"), Found::File { .. }));
    let from = assigner.resolve_import(&tree.join("root/x.py"), 0, Some("pkg"), Some("elsewhere"));
    assert_eq!(from.submodule.map(|sub| sub.found), Some(declined));
    for decline in [
        Decline::ZipPathEntry,
        Decline::MetaPathFinder,
        Decline::PthImport,
        Decline::AssignsPath,
        Decline::Main,
    ] {
        assert!(!decline.remedy().is_empty());
    }
}

#[test]
fn an_import_by_a_computed_name_is_listed() {
    let source = "import builtins\nimport importlib\nimportlib.import_module('a')\n__import__('b')\nbuiltins.__import__('c')\nimportlib.__import__('d')\nprint('e')\n";
    let read = facts(source, PyVersion::Py312).unwrap();
    let dynamic: Vec<&str> = dynamic_imports(&read)
        .iter()
        .map(|call| call.callee.as_str())
        .collect();
    assert_eq!(
        dynamic,
        [
            "importlib.import_module",
            "__import__",
            "builtins.__import__",
            "importlib.__import__"
        ]
    );
}

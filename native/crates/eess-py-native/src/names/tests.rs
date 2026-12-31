//! The walk of names over small projects: what it says turns on nothing but the source, and takes no more of the stack for a
//! longer chain.

use std::collections::BTreeMap;

use eess_kernel::words::TYPESCRIPT;
use serde_json::json;

use super::{Asked, Asks, Meant, Names, OfItsOwn, Read, Valued};
use crate::PyVersion;
use crate::compiled::Compiled;
use crate::facts::Facts;
use crate::judge::loaded;
use crate::modules::Modules;
use crate::plan::tests::{chain, step};
use crate::project;
use crate::resolve::{Environment, Root};

/// What `ask` answers of the facts of `m.py` in a project of `files`, in a folder of its own. What lies in `lib/` is on Python's
/// own path: `enum`, `abc` and `io` there are the standard library's, of which Python holds `abc` frozen, and the rest is installed.
pub(crate) fn over<T>(
    name: &str,
    files: &[(&str, &str)],
    ask: impl FnMut(&Facts, &std::path::Path, &Modules<'_>) -> T,
) -> T {
    over_where(BTreeMap::new(), name, files, ask)
}

/// The same, where the interpreter says `compiled_classes` of its classes.
pub(crate) fn over_where<T>(
    compiled_classes: BTreeMap<String, Compiled>,
    name: &str,
    files: &[(&str, &str)],
    mut ask: impl FnMut(&Facts, &std::path::Path, &Modules<'_>) -> T,
) -> T {
    let dir = std::env::temp_dir().join(format!("eess-py-names-{name}-{}", std::process::id()));
    let library = dir.with_file_name(format!("eess-py-names-{name}-{}-lib", std::process::id()));
    let clear = || [&dir, &library].map(|dir| drop(std::fs::remove_dir_all(dir)));
    clear();
    for (file, text) in files {
        let of_the_library = file.strip_prefix("lib/").map(|file| library.join(file));
        let file = of_the_library.unwrap_or_else(|| dir.join(file));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }
    let plan = json!({ "chain": chain("calls", json!([step("should", json!([])), step("notCall", json!(["os.getenv"]))])) });
    let has_a_path = files.iter().any(|(file, _)| file.starts_with("lib/"));
    let compiled = ["os", "_io"].iter().take(if has_a_path { 2 } else { 1 });
    let of_python = ["os", "nt"]
        .iter()
        .chain(["enum", "abc", "io", "_io"].iter().filter(|_| has_a_path));
    let environment = Environment {
        compiled_classes,
        sys_path: has_a_path.then(|| library.clone()).into_iter().collect(),
        frozen_module_names: has_a_path.then(|| "abc".to_owned()).into_iter().collect(),
        stdlib_module_names: of_python.map(|name| (*name).to_owned()).collect(),
        builtin_module_names: compiled.map(|name| (*name).to_owned()).collect(),
        builtin_names: ["open".to_owned(), "int".to_owned()].into(),
        extension_suffixes: vec![".so".to_owned()],
        ..Environment::default()
    };
    let roots = [Root {
        path: dir.clone(),
        reason: "the test's".to_owned(),
    }];
    let version = PyVersion::Py312;
    let cwd = dir.to_string_lossy();
    let (_, project, kept, _) = loaded(
        &plan,
        &cwd,
        version,
        &environment,
        &crate::judge::Given {
            words: &TYPESCRIPT,
            shared: &roots,
            runs: None,
            declared: None,
            install: None,
        },
        &mut crate::judge::Held::default(),
    )
    .unwrap();
    let mut modules = kept.modules(&project, (version, &TYPESCRIPT), &environment);
    let modules = modules.remove(0);
    let file = project
        .files
        .iter()
        .find(|file| file.path == "m.py")
        .unwrap();
    let project::Read::Facts(facts) = &file.read else {
        panic!("{name}: no facts")
    };
    let answer = ask(facts, &file.absolute, &modules);
    clear();
    answer
}

/// What each read of `m.py` is, asked of `names`, in the order that `order` gives.
fn answers(
    facts: &Facts,
    file: &std::path::Path,
    modules: &Modules<'_>,
    names: &[&str],
    order: &[usize],
) -> Vec<(usize, Names)> {
    answers_to(Asks::It, facts, file, modules, names, order)
}

/// The same, asked as `asks` has it.
fn answers_to(
    asks: Asks,
    facts: &Facts,
    file: &std::path::Path,
    modules: &Modules<'_>,
    names: &[&str],
    order: &[usize],
) -> Vec<(usize, Names)> {
    let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    let asked = Asked::of(&names, std::iter::empty(), asks, modules);
    let each = order.iter().map(|at| {
        let read: Read<'_> = facts.references.get(*at).unwrap().into();
        let meant = Meant::of(read, file, OfItsOwn::ByItsModule, modules).unwrap();
        (*at, meant.is_one_of(&asked))
    });
    each.collect()
}

/// Names that are given each other, taken apart on the way, here and in another module.
const MAZE: &[(&str, &str)] = &[
    (
        "m.py",
        "import os\nfrom n import back\nwhile back:\n    a = b\n    b = c.getenv\n    c = a\n    c = os\n    d = b\n    d = back\n    back = d\n    e = a.path\n    f = e\na\nb\nc\nd\ne\nf\n",
    ),
    (
        "n.py",
        "import m\nimport os\nback = m.d\nback = os.getenv\n",
    ),
];

#[test]
fn a_read_is_answered_alike_whichever_is_asked_first() {
    over("maze", MAZE, |facts, file, modules| {
        let all: Vec<usize> = (0..facts.references.len()).collect();
        let asked = ["os.getenv", "os.path"];
        let together = answers(facts, file, modules, &asked, &all);
        assert!(together.iter().any(|(_, names)| *names != Names::No));
        for (at, answer) in &together {
            // In a project that nothing was asked of before.
            let alone = over(&format!("maze-{at}"), MAZE, |facts, file, modules| {
                answers(facts, file, modules, &asked, &[*at])
            });
            assert_eq!(alone, [(*at, answer.clone())], "asked alone");
        }
        let last_first: Vec<usize> = all.iter().rev().copied().collect();
        over("maze-back", MAZE, |facts, file, modules| {
            let mut back = answers(facts, file, modules, &asked, &last_first);
            back.reverse();
            assert_eq!(back, together, "asked the last first");
        });
    });
}

/// One of two things, through a package that binds the name of its own module: what else it may be is never dropped.
#[test]
fn what_a_package_gives_the_name_of_its_module_is_no_more_certain_than_there() {
    let files = [
        ("p/__init__.py", "from .held import held\n"),
        (
            "p/held.py",
            "import os\nif os:\n    held = os.getenv\nelse:\n    class Held:\n        pass\n    held = Held\n",
        ),
        ("m.py", "from p import held\nheld\n"),
    ];
    let said = over("package", &files, |facts, file, modules| {
        answers(facts, file, modules, &["os.getenv"], &[0])
    });
    let why = "`p.held` takes `held` from `Held` and `os.getenv`";
    assert_eq!(said, [(0, Names::Open(why.to_owned()))]);
}

/// What a body defines it reads by the last part of its name alone: nobody there names the function or the class around it.
#[test]
fn a_body_that_reads_what_it_defines_names_that_and_nothing_around_it() {
    let source = "def deco():\n    def wrapped(): pass\n    return wrapped\n\
        class Outer:\n    class Inner:\n        class Deep: pass\n        Deep.limit\n    Inner.Deep.limit\n    if deco:\n        class deco: pass\n    deco\n\
        Outer.Inner\n";
    let read = [
        "wrapped",
        "Deep.limit",
        "Inner.Deep.limit",
        "deco",
        "deco",
        "Outer.Inner",
    ];
    let either =
        "`deco` is the class's own where a condition holds, and the module's where it does not";
    for (names, found) in [
        (&["m.deco"][..], &[3][..]),
        (&["m.Outer"], &[5]),
        (&["m.Outer.Inner"], &[2, 5]),
        (&["m.Outer.Inner.Deep"], &[1, 2]),
        // One that a name begins with, beside one that it is of: the first that is asked for and named is said.
        (&["m.Outer", "m.Outer.Inner.Deep"], &[1, 2, 5]),
        (&["m.Outer.deco"], &[]),
    ] {
        over(
            &names.join("-"),
            &[("m.py", source)],
            |facts, file, modules| {
                let written: Vec<&str> = facts.references.iter().map(|read| &*read.name).collect();
                assert_eq!(written, read);
                for (at, said) in answers_to(
                    Asks::WhatItHolds,
                    facts,
                    file,
                    modules,
                    names,
                    &[0, 1, 2, 3, 4, 5],
                ) {
                    let is_deco = names[0].ends_with("deco") && at == 4;
                    match said {
                        Names::Yes(_) => assert!(found.contains(&at), "{names:?}: {}", read[at]),
                        Names::Open(why) => assert!(is_deco && why == either, "{names:?}: {why}"),
                        Names::No => {
                            assert!(!found.contains(&at) && !is_deco, "{names:?}: {}", read[at])
                        }
                    }
                }
            },
        );
    }
}

/// What a body defines is one of what a rule asks for where the module takes it from there; and why it may be another says
/// nothing of what is around it.
#[test]
fn a_body_s_own_is_asked_for_by_what_the_module_takes_it_as() {
    let source = "class Another: pass\n\
        def outer():\n    global Made\n    class Own: pass\n    Made = Own\n    def it(): pass\n    it = Another\n    it\n";
    let given = "import os\nfrom m import outer, Another\nif os:\n    a = outer\nelse:\n    a = os\nif os:\n    b = Another\nelse:\n    b = os\n";
    let files = [("m.py", source), ("n.py", given)];
    let said = |names: &[&str], at: usize| {
        over(&names.join("+"), &files, |facts, file, modules| {
            let mut said = answers_to(Asks::WhatItHolds, facts, file, modules, names, &[at]);
            said.remove(0).1
        })
    };
    assert_eq!(said(&["m.Made"], 0), Names::Yes("m.Made".to_owned()));
    let why = "the rule asks for `n.b`, and `n` takes `b` from `Another` and `os`";
    assert_eq!(said(&["n.a", "n.b"], 2), Names::Open(why.to_owned()));
}

/// A name of a module's own is one of what the module holds, for a rule that names the module: as it is said in every other
/// file. Whether it is to be said in the module itself is not decided (bug 1216).
#[test]
fn a_module_that_reads_its_own_name_reads_what_it_holds() {
    let files = [
        ("m.py", "def old(): pass\nkept = old\nother = make\n"),
        ("n.py", "from m import old\nold\n"),
    ];
    let said = over("holds", &files, |facts, file, modules| {
        answers_to(Asks::WhatItHolds, facts, file, modules, &["m"], &[0, 1])
    });
    assert_eq!(said, [(0, Names::Yes("m".to_owned())), (1, Names::No)]);
}

/// A chain of assignments, and one of modules, of any length: what waits is on the heap.
#[test]
fn a_chain_of_a_hundred_thousand_names_is_followed_on_a_512_kib_thread() {
    let mut chained = "from os import getenv as a0\n".to_owned();
    for at in 1..100_000 {
        chained.push_str(&format!("a{at} = a{}\n", at - 1));
    }
    let mut files: Vec<(String, String)> = (0..2_000)
        .map(|at| (format!("m{at}.py"), format!("from m{} import a\n", at + 1)))
        .collect();
    files.push((
        "m2000.py".to_owned(),
        "from m import a99999 as a\n".to_owned(),
    ));
    files.push((
        "m.py".to_owned(),
        format!("{chained}from m0 import a as b\nb\n"),
    ));
    let judge = move || {
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(file, text)| (&**file, &**text))
            .collect();
        over("chain", &files, |facts, file, modules| {
            let last = facts.references.len() - 1;
            let mut said = answers(facts, file, modules, &["os.getenv"], &[last]);
            // What is asked for is followed as far: `m5.a` is `a99999`, which is `a8`.
            said.extend(answers(facts, file, modules, &["m5.a"], &[8]));
            said
        })
    };
    let judged = std::thread::Builder::new()
        .stack_size(512 << 10)
        .spawn(judge)
        .unwrap()
        .join()
        .unwrap();
    let said: Vec<Names> = judged.into_iter().map(|(_, names)| names).collect();
    let names = ["os.getenv", "m5.a"];
    assert_eq!(said, names.map(|name| Names::Yes(name.to_owned())));
}

/// What is taken of a value is of one, however far down and by whatever name it is come to, and a value is one itself.
#[test]
fn what_is_taken_of_a_value_is_told_from_the_value() {
    let files = [
        (
            "n.py",
            "shared = make()\nclass Errors:\n    Error = shared\n",
        ),
        (
            "m.py",
            "import n\nfrom n import shared, Errors\nheld = make()\none, two = make()\nagain = held.Error\nif one:\n    either = held.Error\nelse:\n    either = make()\ndef run(given):\n    held, held.Error, held.errors.Error, one.Error, again, again.Error, either, given.Error\n    shared.Error, n.shared, n.shared.Error, n.errors, Errors.Error, OSError\n",
        ),
    ];
    let said = over("taken-of-a-value", &files, |facts, file, modules| {
        let reads = facts.references.iter().filter(|read| read.line > 10);
        let valued = |read: &crate::facts::Reference| {
            let meant = Meant::of(read.into(), file, OfItsOwn::ByItsModule, modules).unwrap();
            (read.name.clone(), meant.valued())
        };
        reads.map(valued).collect::<Vec<_>>()
    });
    let expected = [
        ("held", Valued::Itself),
        ("held.Error", Valued::OfOne),
        ("held.errors.Error", Valued::OfOne),
        ("one.Error", Valued::OfOne),
        ("again", Valued::OfOne),
        ("again.Error", Valued::OfOne),
        ("either", Valued::Itself),
        ("given.Error", Valued::OfOne),
        ("shared.Error", Valued::OfOne),
        ("n.shared", Valued::Itself),
        ("n.shared.Error", Valued::OfOne),
        // What nothing gives, a field of a class and a builtin are none.
        ("n.errors", Valued::No),
        ("Errors.Error", Valued::No),
        ("OSError", Valued::No),
    ];
    assert_eq!(
        said,
        expected.map(|(name, valued)| (name.to_owned(), valued))
    );
}

/// What is not known of a file's `*` imports is asked once, however many names the file does not bind; and each name is told it of
/// itself.
#[test]
fn the_star_imports_of_a_file_are_asked_once_for_all_its_names() {
    let files = [
        (
            "m.py",
            "from n import *\nfrom gone import *\none\ntwo\nthree\n",
        ),
        ("n.py", "from lost import *\n"),
    ];
    let (files_asked, said) = over("stars", &files, |facts, file, modules| {
        let every = Vec::from_iter(0..facts.references.len());
        let said = answers(facts, file, modules, &["gone.two"], &every);
        (modules.names.stars.borrow().len(), said)
    });
    assert_eq!(files_asked, 2, "{said:?}");
    let is_open = said.iter().map(|(_, said)| matches!(said, Names::Open(_)));
    assert_eq!(Vec::from_iter(is_open), [false, true, false], "{said:?}");
}

/// A missing package may give by a `*` import what a module of its own holds, by that name and no other.
#[test]
fn a_star_import_of_a_missing_package_may_give_what_a_module_of_it_holds() {
    let files = [("m.py", "from gone import *\none\ntwo\n")];
    let said = over("star-of-a-package", &files, |facts, file, modules| {
        answers(facts, file, modules, &["gone.sub.two"], &[0, 1])
    });
    assert!(
        matches!(&said[..], [(_, Names::No), (_, Names::Open(_))]),
        "{said:?}"
    );
}

/// A read that the scopes say nothing of what binds it is not known: a cause, never a pass.
#[test]
fn a_binding_in_a_word_not_read_is_a_cause() {
    let files = [("m.py", "import os\ngetenv = os.getenv\ngetenv('A')\n")];
    let said = over("unknown-word", &files, |facts, file, modules| {
        let at = facts
            .references
            .iter()
            .rposition(|read| read.name == "getenv")
            .unwrap();
        let read = facts.references.get(at).unwrap();
        let mut resolved = read.resolved.clone();
        resolved.binder = crate::facts::Binder::NoName;
        let read = Read {
            parts: &read.parts,
            resolved: &resolved,
        };
        let names = ["m.getenv".to_owned()];
        let asked = Asked::of(&names, std::iter::empty(), Asks::It, modules);
        let meant = Meant::of(read, file, OfItsOwn::ByItsModule, modules).unwrap();
        meant.is_one_of(&asked)
    });
    assert!(
        matches!(&said, Names::Open(why) if why.contains("the scopes say nothing of it")),
        "{said:?}"
    );
}

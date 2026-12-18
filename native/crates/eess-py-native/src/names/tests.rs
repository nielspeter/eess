//! The walk of names over small projects: what it says turns on nothing but the source, and takes no more of the stack for a
//! longer chain.

use serde_json::json;

use super::{Asked, Asks, Meant, Names, OfItsOwn, Read};
use crate::PyVersion;
use crate::facts::Facts;
use crate::judge::loaded;
use crate::modules::Modules;
use crate::plan::tests::{chain, step};
use crate::project;
use crate::resolve::{Environment, Root};

/// What `ask` answers of the facts of `m.py` in a project of `files`, in a folder of its own.
fn over<T>(
    name: &str,
    files: &[(&str, &str)],
    mut ask: impl FnMut(&Facts, &std::path::Path, &Modules<'_>) -> T,
) -> T {
    let dir = std::env::temp_dir().join(format!("eess-py-names-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in files {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    let plan = json!({ "chain": chain("calls", json!([step("should", json!([])), step("notCall", json!(["os.getenv"]))])) });
    let environment = Environment {
        stdlib_module_names: ["os".to_owned()].into(),
        builtin_module_names: ["os".to_owned()].into(),
        builtin_names: ["open".to_owned()].into(),
        ..Environment::default()
    };
    let roots = [Root {
        path: dir.clone(),
        reason: "the test's".to_owned(),
    }];
    let version = PyVersion::Py312;
    let cwd = dir.to_string_lossy();
    let (_, project, resolver) = loaded(&plan, &cwd, version, &environment, &roots).unwrap();
    let modules = Modules::new(&project, &resolver, version);
    let file = project
        .files
        .iter()
        .find(|file| file.path == "m.py")
        .unwrap();
    let project::Read::Facts(facts) = &file.read else {
        panic!("{name}: no facts")
    };
    let answer = ask(facts, &file.absolute, &modules);
    let _ = std::fs::remove_dir_all(&dir);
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
    let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    let asked = Asked::of(&names, std::iter::empty(), Asks::It, modules);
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

/// Every word that the scopes write of how a name is looked up and what binds it is one that the walk reads: a new one is
/// read as not known, a cause, and this says which to teach it (plan 0686, task 93; the architect's review, F2).
#[test]
fn every_word_the_scopes_write_is_read() {
    use super::ways::Binding;
    use crate::facts::Resolution;
    let words = |source: &str, pattern: &str| -> Vec<String> {
        let mut found = Vec::new();
        for piece in source.split(pattern).skip(1) {
            if let Some(word) = piece
                .strip_prefix('"')
                .and_then(|rest| rest.split('"').next())
            {
                found.push(word.to_owned());
            }
        }
        found
    };
    let scopes = include_str!("../scopes/names.rs");
    let resolve = include_str!("../resolve.rs");
    let lookups = words(scopes, "=> ");
    let lookups: Vec<String> = lookups
        .into_iter()
        .filter(|word| word.chars().all(|c| c.is_ascii_lowercase() || c == '_'))
        .collect();
    assert!(lookups.len() >= 7, "{lookups:?}");
    let mut declined = words(scopes, "Origin::Declined(");
    declined.extend(words(resolve, "declined = Some("));
    assert_eq!(declined.len(), 4, "{declined:?}");
    let bound = words(scopes, "Origin::Import(from) => (");
    let bound = [
        bound,
        words(scopes, "Origin::Unbound => ("),
        words(scopes, "Origin::Local => ("),
    ]
    .concat();
    assert_eq!(bound, ["import", "none", "local"]);
    let of = |lookup: &str, bound: &str, declined: Option<&str>| {
        let lookup: &'static str = Box::leak(lookup.to_owned().into_boxed_str());
        let bound: &'static str = Box::leak(bound.to_owned().into_boxed_str());
        let declined =
            declined.map(|word| -> &'static str { Box::leak(word.to_owned().into_boxed_str()) });
        let resolved = Resolution {
            scope: String::new(),
            lookup: Some(lookup),
            bound: Some(bound),
            qualified: None,
            declined,
            imports: Vec::new(),
            aliases: Vec::new(),
            opaque: false,
            value: false,
            import_at: Vec::new(),
            alias_at: Vec::new(),
        };
        Binding::of(&resolved)
    };
    for lookup in &lookups {
        for bound in ["import", "none", "local"] {
            assert_ne!(
                of(lookup, bound, None),
                Binding::Unknown,
                "{lookup} {bound}"
            );
        }
        for reason in &declined {
            let bound = if reason == "star-import" {
                "none"
            } else {
                "import"
            };
            assert_ne!(
                of(lookup, bound, Some(reason)),
                Binding::Unknown,
                "{lookup} {reason}"
            );
        }
    }
    assert_eq!(of("global", "elsewhere", None), Binding::Unknown);
    assert_eq!(of("dict", "local", None), Binding::Unknown);
}

/// Names that give each other in a loop, asked for by the module's own name: what each is turns on nothing that is asked
/// first, so the call of `os.getenv` above them, asked before them or not, changes no answer (the architect's review, F1).
const ORDER: &[(&str, &str)] = &[(
    "m.py",
    "import os\nos.getenv()\ndef other(): pass\nif os.environ:\n    getenv = a\n    getenv = os.getenv\n    a = c\n    c = getenv\n    c = a\ngetenv()\nc()\na()\n",
)];

#[test]
fn a_loop_of_the_modules_own_names_is_answered_alike_whichever_is_asked_first() {
    over("order", ORDER, |facts, file, modules| {
        let all: Vec<usize> = (0..facts.references.len()).collect();
        let asked = ["m.getenv"];
        let together = answers(facts, file, modules, &asked, &all);
        let found = together
            .iter()
            .filter(|(_, names)| matches!(names, Names::Yes(_)));
        assert!(found.count() >= 3, "{together:?}");
        for (at, answer) in &together {
            let alone = over(&format!("order-{at}"), ORDER, |facts, file, modules| {
                answers(facts, file, modules, &asked, &[*at])
            });
            assert_eq!(alone, [(*at, answer.clone())], "asked alone");
        }
        let last_first: Vec<usize> = all.iter().rev().copied().collect();
        over("order-back", ORDER, |facts, file, modules| {
            let mut back = answers(facts, file, modules, &asked, &last_first);
            back.reverse();
            assert_eq!(back, together, "asked the last first");
        });
    });
}

/// A name of the project's that a loop takes apart two ways, asked for: what is left of it doubles with each step, and past
/// the most there is one cause for the rule (ADR-016), never a pass and never an end of the process.
#[test]
fn too_many_sets_of_names_to_look_for_is_a_cause() {
    let n = 14;
    let mut app = vec![
        "import base".to_owned(),
        "s0 = base.Q".to_owned(),
        "s0 = s0.a".to_owned(),
        "s0 = s0.b".to_owned(),
        "s0 = s1.a".to_owned(),
    ];
    app.extend((1..n).flat_map(|i| ["a", "b"].map(|part| format!("s{i} = s{}.{part}", i + 1))));
    app.push(format!("s{n} = base.Q"));
    let app = app.join("\n") + "\n";
    let files = [
        ("base.py", "class Q:\n    pass\n"),
        ("app.py", app.as_str()),
        (
            "m.py",
            "import app\nr = app.s3\nwhile r:\n    r = r.a\n    r = r.b\nr()\n",
        ),
    ];
    over("subsets", &files, |facts, file, modules| {
        let names = ["app.s0".to_owned()];
        let asked = Asked::of(&names, std::iter::empty(), Asks::It, modules);
        for read in &facts.references {
            if let Some(meant) = Meant::of(read.into(), file, OfItsOwn::ByItsModule, modules) {
                meant.is_one_of(&asked);
            }
        }
        let why = asked.ran_out().unwrap_or_default();
        assert!(why.contains("`app.s0`") && why.contains("4096"), "{why}");
    });
}

/// A binding that the scopes say in a word the walk does not read is not known: a cause, never a pass.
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
        resolved.bound = Some("elsewhere");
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
        matches!(&said, Names::Open(why) if why.contains("words eess-py does not know")),
        "{said:?}"
    );
}

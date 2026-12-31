//! A text is parsed once, for its facts, however many names are asked of it (bug 0896): what a module binds on
//! its ways is read from the statements kept with its facts, not from a parse for each name. Counted where
//! every parse is made ([`eess_py_native::parses`]), for the whole process, so this file holds one test and
//! nothing else runs beside it.
#[expect(
    dead_code,
    reason = "shared with the other runners; this one reads no inputs folder"
)]
mod common;

use common::{Kind, STACK, json_file};
use eess_py_native::judge;
use serde_json::{Value, json};

const RULES: Kind = Kind {
    folder: "py-rules",
    recorder: "rules.py",
};

/// A package that binds each of its names only on some ways through it, and two modules that take them.
const FILES: [(&str, &str); 4] = [
    (
        "pkg/__init__.py",
        "if __name__ == 'other':\n    a = b = 1\nelse:\n    a = 2\ntry:\n    c = 1\nexcept ValueError:\n    d = 1\nfor e in ():\n    pass\n",
    ),
    ("pkg/sub.py", "from pkg import a, b\n"),
    ("one.py", "from pkg import a, b, c\nfrom pkg import d, e\n"),
    ("two.py", "from pkg import a, b, c, d, e\nimport pkg.sub\n"),
];

fn request(module: &str, environment: &Value) -> Value {
    json!({
        "plan": { "chain": [
            { "name": "modules", "args": [{ "chain": [{ "name": "project", "args": [{ "root": "." }] }] }] },
            { "name": "should", "args": [] },
            { "name": "notImport", "args": [{ "chain": [{ "name": "modulesNamed", "args": [module] }] }] },
        ] },
        "environment": environment,
        "roots": [{ "path": ".", "reason": "the test's" }],
    })
}

#[test]
fn a_text_is_parsed_once_however_many_names_are_asked_of_it() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = doc["answers"]["3.12"]["environment"].clone();
    let dir = std::env::temp_dir().join(format!("eess-py-parses-once-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in FILES {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    // Settled, so the read is kept for the second rule by its stamps alone (of files just written, `one_read_held.rs`).
    std::thread::sleep(std::time::Duration::from_millis(2200));
    let cwd = dir.canonicalize().unwrap().to_string_lossy().into_owned();
    let before = eess_py_native::parses();
    let (answers, reads) = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let mut held = judge::Held::default();
            let answers: Vec<Value> = ["pkg", "pkg.sub"]
                .iter()
                .map(|module| {
                    let asked = request(module, &environment);
                    let asked = asked.as_object().unwrap();
                    judge::rule_request_held(asked, false, &cwd, &mut held)
                        .unwrap()
                        .said
                })
                .collect();
            (answers, held.reads())
        })
        .unwrap()
        .join()
        .unwrap();
    let parsed = eess_py_native::parses() - before;
    let _ = std::fs::remove_dir_all(&dir);
    for answer in &answers {
        assert_eq!(answer["judged"], true, "{answer}");
    }
    // Each name taken of the package is a finding, and one module imports its submodule: the rules read what they judge.
    let found: Vec<usize> = answers
        .iter()
        .map(|a| a["findings"].as_array().map_or(0, Vec::len))
        .collect();
    assert_eq!(found, [13, 1], "the findings of the two rules");
    assert_eq!(reads, 1, "the project read once for its two rules");
    // Five names are asked of the package's text, by three modules, under two rules: no parse for any of them. The one
    // parse beyond the facts' own is of the package's `__init__`, for how it uses its own `__path__`, which the read
    // keeps whatever is asked of it (`own_path`).
    assert_eq!(
        parsed,
        FILES.len() as u64 + 1,
        "each text is parsed once for its facts, and a package's `__init__` once more"
    );
}

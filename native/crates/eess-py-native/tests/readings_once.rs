//! What each import names is worked out once for a run and kept for every rule judged of it (bug 0897): a second
//! rule on one handle works out none again, and answers as a fresh handle does. Counted where each is worked
//! out ([`eess_py_native::readings_worked_out`]), for the whole process, so this file holds one test and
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

/// A package and modules that import it and one another, two of them in a cycle.
const FILES: [(&str, &str); 5] = [
    ("pkg/__init__.py", "from pkg import sub\nx = 1\n"),
    ("pkg/sub.py", "import json\nfrom pkg import x\n"),
    ("one.py", "import two\nfrom pkg import sub, x\n"),
    ("two.py", "import one\nimport pkg.sub\nimport os\n"),
    ("three.py", "from . import one\nimport nothing_holds_this\n"),
];

fn request(steps: &Value, environment: &Value) -> Value {
    let mut chain = vec![json!(
        { "name": "modules", "args": [{ "chain": [{ "name": "project", "args": [{ "root": "." }] }] }] }
    )];
    chain.push(json!({ "name": "should", "args": [] }));
    chain.push(steps.clone());
    json!({
        "plan": { "chain": chain },
        "environment": environment,
        "roots": [{ "path": ".", "reason": "the test's" }],
    })
}

fn not_import(module: &str) -> Value {
    json!({ "name": "notImport", "args": [{ "chain": [{ "name": "modulesNamed", "args": [module] }] }] })
}

#[test]
fn a_later_rule_works_out_no_import_again_and_answers_as_a_fresh_handle() {
    let doc = json_file(&RULES.set("imports").join("cases.json"));
    let environment = doc["answers"]["3.12"]["environment"].clone();
    let dir = std::env::temp_dir().join(format!("eess-py-readings-once-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (file, text) in FILES {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    // Settled, so the read and its runs are kept for the next rule.
    std::thread::sleep(std::time::Duration::from_millis(2200));
    let cwd = dir.canonicalize().unwrap().to_string_lossy().into_owned();
    let cycles = json!({ "name": "beFreeOfCycles", "args": [] });
    let rules = [
        not_import("pkg"),
        not_import("json"),
        not_import("two"),
        cycles.clone(),
        cycles,
        not_import("os"),
    ];
    let (answers, fresh, worked_out, runs_made) = std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(move || {
            let ask = |rule: &Value, held: &mut judge::Held| {
                let asked = request(rule, &environment);
                let asked = asked.as_object().unwrap();
                let answer = judge::rule_request_held(asked, false, &cwd, held);
                answer.unwrap().said
            };
            let mut held = judge::Held::default();
            let mut worked_out = Vec::new();
            let mut answers = Vec::new();
            for rule in &rules {
                let before = eess_py_native::readings_worked_out();
                answers.push(ask(rule, &mut held));
                worked_out.push(eess_py_native::readings_worked_out() - before);
            }
            let runs_made = held.runs_made();
            let fresh: Vec<Value> = rules
                .iter()
                .map(|rule| ask(rule, &mut judge::Held::default()))
                .collect();
            (answers, fresh, worked_out, runs_made)
        })
        .unwrap()
        .join()
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(runs_made, 1, "the runs made once for the six rules");
    for (answer, fresh) in answers.iter().zip(&fresh) {
        assert_eq!(answer["judged"], true, "{answer}");
        assert_eq!(answer, fresh, "a kept reading answers as one worked out");
    }
    // The rules read what they judge: each import rule finds its module imported, each cycle rule the cycle.
    let found: Vec<usize> = answers
        .iter()
        .map(|a| a["findings"].as_array().map_or(0, Vec::len))
        .collect();
    assert!(found.iter().all(|found| *found > 0), "{found:?}");
    // The first rule works out every import of the project; a cycle rule asks of some imports what no import
    // rule asks, once; no other rule works out any.
    assert!(worked_out[0] >= 10, "{worked_out:?}");
    assert_eq!(
        [worked_out[1], worked_out[2], worked_out[4], worked_out[5]],
        [0, 0, 0, 0],
        "a later rule works out no import again: {worked_out:?}"
    );
}

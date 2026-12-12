//! The engine mutants of eess's non-vacuity rows are in a library built with `nonvacuity-mutants`
//! and in no other (finding 4850). The library that ships says so (`version()`), does not carry the
//! variables that name them to an engine (`ENV_READ`), answers a request that names one as it
//! answers one that does not, and holds none of their code: this test program, which links the
//! seam and every engine, holds none of their names. Built with the feature, each of those turns
//! round, so the test also fails if it stops seeing what it looks for.
use eess_seam::{ENV_READ, Engine, version};
use serde_json::{Value, json};

use crate::support::{md_requests, request, scratch};

/// The variables that name the mutants, and the mutants' names, each written backwards so that this
/// test's own text is not what it finds in the program.
const MARKS_BACKWARDS: &[&str] = &[
    "EGATOBAS_EVITAN_DM_SSEE",
    "EGATOBAS_EVITAN_DIAMREM_SSEE",
    "eno-tsael-ta-xif-noitnem",
    "syawla-nekot-detic",
    "devomer-elur-eman",
    "derongi-skcitkcab-peek",
    "yreve-spuorg-edoc",
    "sknalb-gnidael-tnemmoc",
    "espalloc-evitcerid",
    "lavomer-tnemmoc",
    "trats-mirt",
];
const BUILT: bool = cfg!(feature = "nonvacuity-mutants");

fn forwards(mark: &str) -> String {
    mark.chars().rev().collect()
}

/// `MARKS_BACKWARDS[i]`, forwards.
fn mark(i: usize) -> String {
    forwards(MARKS_BACKWARDS[i])
}

/// An environment of one variable.
fn env(name: String, value: String) -> Value {
    Value::Object([(name, Value::String(value))].into_iter().collect())
}

#[test]
fn the_library_says_whether_it_holds_the_mutants() {
    let v: Value = serde_json::from_str(&version()).unwrap();
    assert_eq!(v["mutants"], BUILT, "{v}");
    for name in [mark(0), mark(1)] {
        assert_eq!(
            ENV_READ.contains(&name.as_str()),
            BUILT,
            "{name} in ENV_READ"
        );
    }
}

#[test]
fn the_program_holds_the_mutants_only_when_built_with_them() {
    let program = std::fs::read(std::env::current_exe().unwrap()).unwrap();
    let marks: Vec<String> = MARKS_BACKWARDS.iter().map(|m| forwards(m)).collect();
    // One pass over the program, looking further only at a byte a mark begins with.
    let mut begins = [false; 256];
    for m in &marks {
        begins[usize::from(m.as_bytes()[0])] = true;
    }
    let mut found = vec![false; marks.len()];
    for (i, b) in program.iter().enumerate() {
        if begins[usize::from(*b)] {
            for (k, m) in marks.iter().enumerate() {
                found[k] |= program[i..].starts_with(m.as_bytes());
            }
        }
    }
    let held: Vec<&String> = marks
        .iter()
        .zip(&found)
        .filter(|(_, f)| **f)
        .map(|(m, _)| m)
        .collect();
    if BUILT {
        assert_eq!(held.len(), MARKS_BACKWARDS.len(), "held: {held:?}");
    } else {
        assert_eq!(held, Vec::<&String>::new());
    }
}

/// The answer's stdout and stderr to `r` with `env` as its environment.
fn judged(engine: &Engine, r: &Value, env: Value) -> (String, String) {
    let mut r = r.clone();
    r["env"] = env;
    let answer: Value = serde_json::from_str(&engine.judge(&r.to_string())).unwrap();
    let text = |k: &str| answer[k].as_str().unwrap_or_default().to_string();
    // The answer's own timing (`"ms"`) is not what is compared.
    let mut stdout: Value = serde_json::from_str(&text("stdout")).unwrap_or(Value::Null);
    if let Value::Object(fields) = &mut stdout {
        fields.remove("ms");
    }
    (stdout.to_string(), text("stderr"))
}

/// A block whose comments, directive and leading blank lines each move a line of Mermaid's.
const BLOCK: &str = "\n%%{init: {\n  'theme': 'dark'\n}}%%\n%% a comment\n\nclassDiagram\n\n  %% another\n  class A\n";

#[test]
fn a_request_naming_a_mutant_is_answered_as_built() {
    let dir = scratch("mutants");
    let engine = Engine::new();
    let map = request(
        "eess-mermaid",
        "function",
        Some(&dir),
        json!({ "name": "mermaidLineMap", "text": BLOCK }),
    );
    let plain = judged(&engine, &map, json!({}));
    assert_eq!(plain.1, "", "{plain:?}");
    for mutant in (7..11).map(mark) {
        let asked = judged(&engine, &map, env(mark(1), mutant.clone()));
        if BUILT {
            assert_ne!(asked.0, plain.0, "{mutant}: the line map moved");
            assert!(
                asked.1.contains(&format!("SABOTAGE ON ({mutant})")),
                "{mutant}: {asked:?}"
            );
        } else {
            assert_eq!(asked, plain, "{mutant}");
        }
    }
    let unknown = judged(&engine, &map, env(mark(1), "no-such-mutant".into()));
    if BUILT {
        assert!(
            unknown.0.contains("no mutant `no-such-mutant`"),
            "{unknown:?}"
        );
    } else {
        assert_eq!(unknown, plain);
    }

    // eess-md's: a rule judged with a mutant named, which the library that ships never reads.
    let [corpus, rule] = md_requests("mutants").try_into().unwrap();
    let mut corpus = corpus;
    corpus["cwd"] = json!(dir.to_string_lossy());
    let mut rule = rule;
    rule["cwd"] = json!(dir.to_string_lossy());
    let loaded = judged(&engine, &corpus, json!({}));
    assert!(loaded.0.contains("\"ok\":true"), "{loaded:?}");
    let plain = judged(&engine, &rule, json!({}));
    let asked = judged(&engine, &rule, env(mark(0), mark(4)));
    if BUILT {
        assert!(
            asked.1.contains(&format!("SABOTAGE ON ({})", mark(4))),
            "{asked:?}"
        );
    } else {
        assert_eq!(asked, plain);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

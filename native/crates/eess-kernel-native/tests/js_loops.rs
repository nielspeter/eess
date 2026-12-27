//! Loops in loops as Node's `RegExp` answers them (bug 0905): the released engine never ended on
//! some of these patterns, matched texts others do not match, and missed texts they do. Each answer
//! was recorded from Node (`js_loops/record.mjs`, which says how the patterns are made): the whole
//! match and every capture. A pattern that has not answered within [`LIMIT`] fails the test, which
//! then ends: Node answers each within 4 ms.
#![expect(
    clippy::unwrap_used,
    reason = "a test: a recorded set that does not read must stop it"
)]
use serde_json::{Value, json};
use std::sync::mpsc;
use std::time::Duration;

/// How long one pattern may take over its texts, however loaded the machine.
const LIMIT: Duration = Duration::from_secs(5);

/// A match as Node's `exec` gives it with the flag `d`: `[start, end]` per group, the whole match
/// first, `null` for a group that took no part; `null` for no match.
fn said(found: Option<regress::Match>) -> Value {
    found.map_or(Value::Null, |m| {
        m.groups()
            .map(|at| at.map_or(Value::Null, |r| json!([r.start, r.end])))
            .collect()
    })
}

/// The engine's answers for one recorded case, each text read both ways a rule's texts are (UTF-8,
/// and UTF-16 units), beside Node's where one differs.
fn differences(case: &Value) -> Vec<String> {
    let (source, flags) = (case[0].as_str().unwrap(), case[1].as_str().unwrap());
    let re = regress::Regex::with_flags(source, flags).unwrap();
    let mut wrong = Vec::new();
    for answer in case[2].as_array().unwrap() {
        let (text, node) = (answer[0].as_str().unwrap(), &answer[1]);
        let units: Vec<u16> = text.encode_utf16().collect();
        for here in [
            said(re.find(text)),
            said(re.find_from_ucs2(&units, 0).next()),
        ] {
            if here != *node {
                wrong.push(format!(
                    "/{source}/{flags} on {text:?}: Node {node}, here {here}"
                ));
            }
        }
    }
    wrong
}

#[test]
fn loops_in_loops_answer_as_node_does() {
    let recorded = std::env::var("EESS_JS_LOOPS").map_or_else(
        |_| include_str!("js_loops/answers.json").to_string(),
        |file| std::fs::read_to_string(file).unwrap(),
    );
    let recorded: Value = serde_json::from_str(&recorded).unwrap();
    let cases = recorded["cases"].as_array().unwrap().clone();
    assert!(cases.len() > 400, "{} patterns", cases.len());

    let (say, heard) = mpsc::channel();
    let asked = cases.clone();
    std::thread::spawn(move || {
        for case in &asked {
            if say.send(differences(case)).is_err() {
                return;
            }
        }
    });
    let mut wrong = Vec::new();
    for case in &cases {
        match heard.recv_timeout(LIMIT) {
            Ok(differences) => wrong.extend(differences),
            Err(_) => {
                wrong.push(format!("{} had not ended after {LIMIT:?}", case[0]));
                break;
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

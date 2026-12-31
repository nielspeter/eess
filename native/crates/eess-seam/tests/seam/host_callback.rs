//! eess-md's host callback (decision 4200 item 3) driven from Rust: a plain closure is the host, and
//! every case answers as the Node library answered it with the same host in JavaScript
//! (`host-callback.json`, recorded by `proto/binding-spike/bench/host-callback.mjs`). The calls the
//! engine makes are the same texts too.
use eess_seam::Engine;
use serde_json::{Value, json};

use crate::support::blank;

fn fixture() -> Value {
    serde_json::from_str(include_str!("host-callback.json")).unwrap()
}

/// The answer as the recording has it: with no time in it, nor what a receipt has said since of how much its rule looked at (plan
/// 1285), which eess-md's own tests hold.
fn recorded(answer: &str) -> String {
    let mut answer: Value = serde_json::from_str(&blank(answer)).unwrap();
    let said = answer["stdout"].as_str().map(serde_json::from_str);
    if let Some(Ok(Value::Object(mut said))) = said {
        said.retain(|member, _| member != "looked");
        answer["stdout"] = json!(format!("{}\n", json!(said)));
    }
    answer.to_string()
}

/// The host the fixture describes, as host-callback.mjs's JavaScript one; each call is kept.
fn host(calls: &mut Vec<Value>, text: &str) -> Result<String, String> {
    let call: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    calls.push(call.clone());
    let elements: Vec<&str> = call["elements"]
        .as_array()
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    Ok(match call["fn"].as_u64() {
        Some(1) => json!({ "values": elements.iter().map(|e| e.starts_with("notes/")).collect::<Vec<_>>() }).to_string(),
        Some(2) => json!({ "violations": elements.iter().filter(|e| e.contains('b')).map(|e| json!({
            "rule": call["context"]["rule"], "element": e, "file": e, "line": 1, "message": format!("{e} names b"),
        })).collect::<Vec<_>>() })
        .to_string(),
        Some(3) => json!({ "threw": "fn 3 always throws" }).to_string(),
        _ => "nonsense".to_string(),
    })
}

/// Each case on one handle after the corpus: what the host was asked, and what the seam answered.
fn judged(engine: &Engine) -> Vec<(Vec<Value>, String)> {
    let f = fixture();
    let corpus: Value = serde_json::from_str(&engine.judge(&f["corpus"].to_string())).unwrap();
    assert_eq!(corpus["exit"], 0, "the corpus is taken: {corpus}");
    f["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            let request = c["request"].to_string();
            let mut calls = Vec::new();
            let answer = if c["noHost"] == true {
                engine.judge(&request)
            } else {
                engine.judge_with(&request, &mut |text: String| host(&mut calls, &text))
            };
            (calls, recorded(&answer))
        })
        .collect()
}

#[test]
fn a_rust_host_gets_the_calls_and_answers_node_got() {
    let f = fixture();
    let cases = f["cases"].as_array().unwrap();
    let got = judged(&Engine::new());
    assert_eq!(got.len(), cases.len());
    for (c, (calls, answer)) in cases.iter().zip(&got) {
        assert_eq!(&c["calls"], &json!(calls), "{}: the calls", c["name"]);
        assert_eq!(c["answer"].as_str(), Some(answer.as_str()), "{}", c["name"]);
    }
}

/// A handle with a pool of its own answers as one in the library's pool: the host's functions run
/// on the calling thread either way.
#[test]
fn a_handle_with_its_own_pool_calls_the_host_alike() {
    let own = Engine::with_threads(1).unwrap();
    assert_eq!(judged(&own), judged(&Engine::new()));
}

/// A host that cannot answer (in Node: a function that throws past eess's own wrapper) leaves the
/// rule unjudged, by what the host said.
#[test]
fn a_host_that_cannot_answer_leaves_the_rule_unjudged() {
    let f = fixture();
    let engine = Engine::new();
    engine.judge(&f["corpus"].to_string());
    let request = f["cases"][1]["request"].to_string();
    let answer: Value = serde_json::from_str(&engine.judge_with(&request, &mut |_: String| {
        Err("the host went away".to_string())
    }))
    .unwrap();
    let said: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    assert_eq!(said["judged"], false, "{said}");
    assert!(
        said["reason"]
            .as_str()
            .is_some_and(|r| r.contains("the host went away")),
        "{said}"
    );
}

/// A host function that judges on another handle meanwhile (eess does, a handle per depth) is
/// answered: the outer request holds only its own handle.
#[test]
fn a_host_that_judges_on_another_handle_meanwhile_is_answered() {
    let f = fixture();
    let (outer, inner) = (Engine::new(), Engine::new());
    outer.judge(&f["corpus"].to_string());
    inner.judge(&f["corpus"].to_string());
    let nested = f["cases"][0]["request"].to_string();
    let mut inner_answers = Vec::new();
    let request = f["cases"][1]["request"].to_string();
    let answer = outer.judge_with(&request, &mut |text: String| {
        inner_answers.push(recorded(
            &inner.judge_with(&nested, &mut |t: String| host(&mut Vec::new(), &t)),
        ));
        host(&mut Vec::new(), &text)
    });
    assert_eq!(recorded(&answer), f["cases"][1]["answer"].as_str().unwrap());
    assert_eq!(inner_answers, [f["cases"][0]["answer"].as_str().unwrap()]);
}

/// `clear()` drops the corpora a handle holds: it then answers a rule over one as a fresh handle does.
#[test]
fn a_cleared_handle_answers_as_a_fresh_one() {
    let f = fixture();
    let request = f["cases"][1]["request"].to_string();
    let mut host = |text: String| host(&mut Vec::new(), &text);
    let engine = Engine::new();
    engine.judge(&f["corpus"].to_string());
    let held = recorded(&engine.judge_with(&request, &mut host));
    assert_eq!(held, f["cases"][1]["answer"].as_str().unwrap());
    engine.clear().unwrap();
    let cleared = recorded(&engine.judge_with(&request, &mut host));
    assert_ne!(cleared, held);
    assert_eq!(
        cleared,
        recorded(&Engine::new().judge_with(&request, &mut host))
    );
}

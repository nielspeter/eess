//! The recorded eess-md host cases (`native/conformance/cases/host/eess-md.json`, schema
//! `eess-host-cases/1`, recorded from stock eess by `proto/conformance/record/md-host-cases.mjs`)
//! that carry their input as data, made again natively through the link as a host's request makes
//! them, and compared with stock's answer whole: the receipt or what it threw, each write on
//! stderr byte for byte, and the values the caller's functions were handed.
//!
//! - `input.preset`: `adrEnforcement` over a text corpus with its options (finding 4993).
//! - `input.chain`: a rule over a text corpus whose caller's functions (`{ host: i }`) answer as
//!   the case recorded a host hands their answers (`answers[i]`, tagged), here by a host of the
//!   test's own (findings 4991, 4992).
//!
//! A case `cases/host/known-differences.json` lists is counted apart. Every case is also replayed
//! through the host itself (`replay/md-host-cases.mjs`).
#![expect(
    clippy::expect_used,
    reason = "an integration test: its helpers outside #[test] functions stop the test on what they cannot read"
)]
use std::cell::RefCell;
use std::path::PathBuf;

use serde_json::{Value, json};

#[path = "../../../conformance/replay/known.rs"]
mod known;

use eess_md_native::cmd::serve::Link;
use eess_md_native::host::Host;

fn read(rel: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel);
    serde_json::from_str(&std::fs::read_to_string(&path).expect("a recorded file")).expect("JSON")
}

/// A link holding the case's text corpus as `c`, run in `/` with stdout not a terminal, as the
/// scenarios ran.
fn link_of(input: &Value) -> Link {
    let mut link = Link::new(eess_kernel::Invocation {
        cwd: "/".into(),
        ..eess_kernel::Invocation::default()
    });
    let files = input["files"].as_object().expect("files");
    let documents: Vec<Value> = files.iter().map(|(p, t)| json!([p, false, t])).collect();
    let paths: Vec<&String> = files.keys().collect();
    let loaded = link.answer(&json!({ "op": "corpus", "id": "c", "root": input["root"],
        "documents": documents, "fileIndex": paths, "roots": paths, "ignore": [], "texts": files }));
    assert_eq!(loaded["ok"], true, "{loaded}");
    link
}

/// The link's answer to the case's input, and the values its host was handed.
fn judged(input: &Value) -> (Value, Vec<String>) {
    let mut link = link_of(input);
    if let Some(preset) = input.get("preset") {
        let answer = link.answer(
            &json!({ "op": "judge", "kind": "preset", "plan": { "chain": [
            { "name": preset, "from": "@nielspeter/eess-md/rules/adr",
              "args": [{ "corpus": "c" }, input["options"]] }] } }),
        );
        return (answer, Vec::new());
    }
    let handed = RefCell::new(Vec::<String>::new());
    // The caller's functions, answering as the case recorded a host hands their answers.
    let mut host = |text: &str| -> Result<String, String> {
        let call: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let answers = &input["answers"][call["fn"].as_u64().unwrap_or(u64::MAX) as usize];
        let values: Vec<Value> = call["args"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|args| {
                let arg = args[0].as_str().unwrap_or_default().to_string();
                let made = answers[&arg].clone();
                handed.borrow_mut().push(arg);
                made
            })
            .collect();
        Ok(json!({ "values": values, "tagged": true }).to_string())
    };
    let host = Host::new(&mut host);
    let answer = link.answer_with(
        &json!({ "op": "judge", "kind": "rule", "unfiltered": true,
            "plan": { "chain": input["chain"] } }),
        Some(&host),
    );
    (answer, handed.into_inner())
}

/// What the native link answers for one case's input, in the recorded answer's shape.
fn replayed(input: &Value) -> Value {
    let (answer, mut handed) = judged(input);
    let mut out = serde_json::Map::new();
    out.insert("input".into(), input.clone());
    let stderr = answer.get("stderr").cloned().unwrap_or(json!([]));
    if let Some(refused) = answer["refused"].as_str() {
        out.insert("stderrWrites".into(), stderr);
        out.insert(
            "threw".into(),
            json!({ "name": "ArchConfigError", "message": refused }),
        );
    } else if let Some(threw) = answer["threw"].as_str() {
        let (name, message) = threw.split_once(": ").expect("`name: message`");
        out.insert("stderrWrites".into(), stderr);
        out.insert("threw".into(), json!({ "name": name, "message": message }));
    } else {
        assert_eq!(answer["judged"], true, "{answer}");
        let findings: Vec<Value> = answer["findings"]
            .as_array()
            .expect("findings")
            .iter()
            .map(|f| {
                // A finding with no line (the kernel's configuration findings) is line 0 in the
                // violation the host makes of it (core's `native-seam.ts`, `v['line'] = f['line'] ?? 0`).
                let line = if f["line"].is_null() {
                    json!(0)
                } else {
                    f["line"].clone()
                };
                json!({ "element": f["element"], "line": line, "message": f["message"],
                    "configuration": f["bypassFilters"] == true })
            })
            .collect();
        out.insert(
            "value".into(),
            json!({ "findings": findings, "examined": answer["examined"] }),
        );
        out.insert("stderrWrites".into(), stderr);
    }
    handed.sort();
    handed.dedup();
    out.insert("handed".into(), json!(handed));
    Value::Object(out)
}

/// Every recorded case with its input as data is identical natively, but those listed: the
/// receipt or the throw; what `adrEnforcement` wrote on stderr (`validateOverrides`' lines, a
/// `warn` rule's findings, `finishPreset`'s report), each write as stock wrote it; every value a
/// round needs asked in one call, so 17 and more are judged; and `agreeWithPath`,
/// `agreeWithFolder` and a vocabulary reading what `normalize` answered (`undefined`, `null`,
/// `NaN`, numbers, `true`/`false`) as eess-md does; and the values each function was handed.
#[test]
fn the_host_cases_with_their_input_as_data_are_identical() {
    let cases = read("../../conformance/cases/host/eess-md.json");
    let known = read("../../conformance/cases/host/known-differences.json");
    // The list's entries for eess-md's cases, but those of a case whose input is not data, which
    // `replay/md-host-cases.mjs` judges through the host (finding 0014).
    let through_host = |id: &str| {
        cases["cases"].as_array().into_iter().flatten().any(|c| {
            format!("eess-md.json#{}", c["key"].as_str().unwrap_or_default()) == id
                && c["answer"].get("input").is_none()
        })
    };
    let mut used = known::KnownUse::new(
        "cases/host/known-differences.json",
        known
            .as_object()
            .into_iter()
            .flatten()
            .map(|(id, _)| id.clone())
            .filter(|id| id.starts_with("eess-md.json#") && !through_host(id)),
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance/cases/host"),
        &["host_cases"],
    );
    let (mut identical, mut listed) = (0, 0);
    for c in cases["cases"].as_array().expect("cases") {
        let Some(input) = c["answer"].get("input") else {
            continue;
        };
        let key = c["key"].as_str().expect("a key");
        let native = replayed(input);
        let id = format!("eess-md.json#{key}");
        used.saw(&id, Ok(native != c["answer"]), &|| native.clone());
        if (known.get(&id).is_some() || used.is_decided(&id)) && native != c["answer"] {
            listed += 1;
            continue;
        }
        assert_eq!(
            native.to_string(),
            c["answer"].to_string(),
            "host/eess-md.json#{key}"
        );
        identical += 1;
    }
    assert_eq!((identical, listed), (17, 1));
    used.check(true);
}

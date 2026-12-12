//! eess-mermaid's outcome table at the seam's door (finding 5954): the recorded verdicts
//! (`native/conformance/cases/mermaid-verdicts/`, schema `eess-mermaid-verdicts/1`, stock 8595143's own
//! `verdictFor` and `blockLine`) asked as the host asks them, every block in one
//! `{"op":"function","name":"mermaidVerdicts","texts","facts"}` request, and each answer read back
//! as the host reads it: the verdict, or the failure the parser throws (its message and remedy), and
//! the block's line. eess-mermaid-native's `tests/mermaid_verdicts.rs` judges the table itself; this
//! judges the seam's reading of the request and its writing of the answer. Recorded answers are
//! never edited.
use std::path::Path;

use crate::support::request;
use eess_seam::Engine;
use serde_json::{Value, json};

#[test]
fn every_recorded_verdict_is_answered_at_the_seams_door_as_stock_gave_it() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/mermaid-verdicts/verdicts.json");
    let recorded: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(recorded["schema"], "eess-mermaid-verdicts/1");
    let cases = recorded["cases"].as_array().unwrap();
    let texts: Vec<Value> = cases.iter().map(|c| c["text"].clone()).collect();
    let facts: Vec<Value> = cases.iter().map(|c| c["fact"].clone()).collect();
    let r = request(
        "eess-mermaid",
        "function",
        None,
        json!({ "name": "mermaidVerdicts", "texts": texts, "facts": facts }),
    );
    let answer: Value = serde_json::from_str(&Engine::new().judge(&r.to_string())).unwrap();
    assert_eq!(answer["exit"], 0, "{answer}");
    let said: Value = serde_json::from_str(answer["stdout"].as_str().unwrap()).unwrap();
    let answers = said["value"].as_array().unwrap();
    assert_eq!(answers.len(), cases.len());
    let differing: Vec<String> = cases
        .iter()
        .zip(answers)
        .filter(|(case, answered)| {
            let same = match case.get("threw") {
                Some(threw) => {
                    answered["fails"]["message"] == threw["message"]
                        && answered["fails"]["remedy"] == threw["remedy"]
                }
                None => answered["verdict"] == case["verdict"],
            };
            !(same && answered["line"] == case["blockLine"]["line"])
        })
        .map(|(case, answered)| format!("{}: seam {answered}", case["key"]))
        .collect();
    assert!(cases.len() >= 1000, "only {} cases recorded", cases.len());
    assert!(
        differing.is_empty(),
        "{} differ from stock:\n{}",
        differing.len(),
        differing.join("\n")
    );
}

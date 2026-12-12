//! eess-mermaid's outcome table over what Mermaid threw (`native/conformance/cases/mermaid-verdicts/`,
//! schema `eess-mermaid-verdicts/1`, recorded by `proto/conformance/record/mermaid-verdicts.mjs` from
//! stock 8595143's own `verdictFor` and `blockLine`), replayed through `verdict.rs` (finding 5956,
//! E25): each block's verdict, or the failure the parser throws for it (its message, remedy and the
//! block's index), and the block line of its syntax error with Mermaid's own, must be stock's.
//! The seam's answer (`verdicts_answer`) is judged on every case too, as the host reads it.
//!
//!   cargo test --offline -p eess-mermaid-native --test mermaid_verdicts
use std::fs;
use std::path::Path;

use serde_json::{Value, json};

use eess_mermaid_native::verdict::{Fact, block_line, verdict_for, verdicts_answer};

/// A line as JSON holds it: a whole number without a fraction.
fn line(n: Option<f64>) -> Value {
    match n {
        Some(n) if n.fract() == 0.0 => json!(n as i64),
        Some(n) => json!(n),
        None => Value::Null,
    }
}

#[test]
fn every_fact_is_read_as_stock_eess_mermaid_reads_it() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/cases/mermaid-verdicts/verdicts.json");
    let recorded: Value =
        serde_json::from_str(&fs::read_to_string(&path).expect("the recorded verdicts"))
            .expect("JSON");
    assert_eq!(recorded["schema"], "eess-mermaid-verdicts/1");
    assert!(
        recorded["eess"]
            .as_str()
            .is_some_and(|c| c.starts_with("8595143")),
        "recorded from stock 8595143"
    );
    let cases = recorded["cases"].as_array().expect("cases");
    let (mut differing, mut shapes) = (Vec::new(), std::collections::BTreeMap::new());
    for case in cases {
        let text = case["text"].as_str().expect("a block");
        let fact = Fact::of(&case["fact"]).expect("a fact");
        *shapes.entry(fact.shape.to_string()).or_insert(0) += 1;
        let native = match verdict_for(text, &fact) {
            Ok(verdict) => json!({ "verdict": verdict }),
            Err(f) => json!({ "threw": { "name": "MermaidParserFailure", "message": f.message,
                "remedy": f.remedy, "blockIndex": case["index"] } }),
        };
        let stock = match case.get("threw") {
            Some(threw) => json!({ "threw": threw }),
            None => json!({ "verdict": case["verdict"] }),
        };
        let (mapped, reported) = block_line(text, &fact);
        let native_line = json!({ "line": mapped, "reported": line(reported) });
        // The seam's answer, as the host reads it: the verdict or the failure, and the line.
        let seam = verdicts_answer(&[json!(text)], std::slice::from_ref(&case["fact"]));
        let answered = &seam["value"][0];
        let seam_same = match case.get("threw") {
            Some(threw) => {
                answered["fails"]["message"] == threw["message"]
                    && answered["fails"]["remedy"] == threw["remedy"]
            }
            None => answered["verdict"] == case["verdict"],
        } && answered["line"] == case["blockLine"]["line"];
        if native != stock || native_line != case["blockLine"] || !seam_same {
            differing.push(format!(
                "{}: {text:?} {}: native {native} {native_line}, seam {answered}; stock {stock} {}",
                case["key"], case["fact"], case["blockLine"]
            ));
        }
    }
    println!(
        "{} cases ({shapes:?}), {} differ",
        cases.len(),
        differing.len()
    );
    assert!(cases.len() >= 1000, "only {} cases recorded", cases.len());
    assert!(
        differing.is_empty(),
        "{} cases differ: {:#?}",
        differing.len(),
        &differing[..differing.len().min(10)]
    );
}

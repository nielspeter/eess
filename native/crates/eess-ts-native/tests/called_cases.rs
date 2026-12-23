//! eess-ts's exported functions that read or judge, called outside a rule, replayed against stock
//! eess 8595143's answers (`native/conformance/cases/ts-called/`, recorded by
//! `proto/conformance/record/ts-called.mjs`; finding 5209): each call's arguments as the native
//! host sends them to `{"op":"call"}`, answered by `eess_ts_native::called`, and compared with
//! stock's value, what it threw and what it wrote on stderr. Steps of the recording's own (`$mkdir`,
//! `$write`, `$chmod`) are taken in order, in a scratch folder that stands for the recording's. A
//! case whose arguments hold half of a surrogate pair alone as the host sends a finding
//! (`JSON.stringify`'s `\udXXX`, finding 5401) is read and answered as the seam reads and answers
//! such a request (`eess_kernel::carried`, `called::answer_carrying`).
//!
//! The cases that hold a character of U+10D800 to U+10DFFF (what the seam carries a lone half as)
//! are in `stock-8595143-stand-ins.json`, read on their own: a request holds such a character or
//! a lone half, never both, and the main file holds lone halves.
//!
//! A case is keyed `<function> #<its place in the file's cases>` (`stand-ins: ` before it for the
//! second file); one native answers otherwise on
//! purpose is pinned in `decided.json` beside the cases (finding 6127), under `cases`, its key
//! listed first in `known-differences.json` and moved by `proto/conformance/decide.mjs`.
//!
//!   cargo test -p eess-ts-native --test called_cases -- --nocapture

use std::path::PathBuf;

use eess_ts_native::called::{Called, answer, answer_carrying};

#[path = "../../../conformance/replay/known.rs"]
mod known;
#[path = "../../../conformance/replay/stage_root.rs"]
mod stage_root;
use serde_json::{Value, json};

fn here() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn eess_root() -> String {
    std::env::var("EESS_ROOT").unwrap_or_else(|_| {
        std::fs::canonicalize(here().join("../../../native/eess-stock"))
            .map(|p| p.display().to_string())
            .unwrap_or_default()
    })
}

/// Two values the same, a number by its value (`5` and `5.0` alike, as JavaScript has one kind).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.as_f64() == y.as_f64(),
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same(p, q))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

/// A text the recording carries as its UTF-16 code units (`{"units"}`: it holds half of a surrogate
/// pair alone, finding 5360) with `token` replaced by `real`, as the replay replaces it in the text.
fn untoken_units(value: &mut Value, token: &str, real: &str) {
    let units = |text: &str| -> Vec<Value> { text.encode_utf16().map(Value::from).collect() };
    let (token, real) = (units(token), units(real));
    let mut stack = vec![value];
    while let Some(v) = stack.pop() {
        match v {
            Value::Array(items) => stack.extend(items.iter_mut()),
            Value::Object(map) => {
                if let Some(Value::Array(held)) = map.get_mut("units") {
                    let mut out = Vec::with_capacity(held.len());
                    let mut at = 0;
                    while at < held.len() {
                        if held[at..].starts_with(&token) {
                            out.extend(real.iter().cloned());
                            at += token.len();
                        } else {
                            out.push(held[at].clone());
                            at += 1;
                        }
                    }
                    *held = out;
                } else {
                    stack.extend(map.values_mut());
                }
            }
            _ => {}
        }
    }
}

#[test]
fn eess_ts_called_functions_answer_as_stock_eess() {
    let eess = eess_root();
    assert!(!eess.is_empty(), "no eess clone at eess-main (EESS_ROOT)");
    let scratch =
        stage_root::temp_dir().join(format!("eess-ts-called-cases-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    let scratch_text = scratch.display().to_string();
    let dir = here().join("../../conformance/cases/ts-called");
    let listed: serde_json::Map<String, Value> =
        std::fs::read_to_string(dir.join("known-differences.json"))
            .ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v["cases"].as_object().cloned())
            .unwrap_or_default();
    let mut used = known::KnownUse::new(
        "ts-called known-differences.json `cases`",
        listed.keys().cloned(),
        &dir,
        &["cases"],
    );
    let (mut judged, mut differing) = (0usize, Vec::new());
    for (file, prefix) in [
        ("stock-8595143.json", ""),
        ("stock-8595143-stand-ins.json", "stand-ins: "),
    ] {
        let text = std::fs::read_to_string(dir.join(file)).unwrap();
        let text = text
            .replace("<EESS>", &eess)
            .replace("<SCRATCH>", &scratch_text);
        // As the seam reads a request: only a text that held a lone half carries stand-ins.
        let carried = eess_kernel::carried::request(&text).unwrap();
        let file_carries = carried.is_some();
        let text = carried.unwrap_or(text);
        let mut doc: Value = serde_json::from_str(&text).unwrap();
        untoken_units(&mut doc, "<EESS>", &eess);
        untoken_units(&mut doc, "<SCRATCH>", &scratch_text);
        let run = eess_kernel::Invocation::at("/");
        for (at, case) in doc["cases"].as_array().unwrap().iter().enumerate() {
            let function = case["function"].as_str().unwrap();
            let args = case["args"].as_array().cloned().unwrap_or_default();
            match function {
                "$mkdir" => {
                    std::fs::create_dir_all(args[0].as_str().unwrap()).unwrap();
                    continue;
                }
                "$write" => {
                    std::fs::write(args[0].as_str().unwrap(), args[1].as_str().unwrap()).unwrap();
                    continue;
                }
                "$chmod" => {
                    use std::os::unix::fs::PermissionsExt;
                    let mode = u32::try_from(args[1].as_u64().unwrap()).unwrap();
                    std::fs::set_permissions(
                        args[0].as_str().unwrap(),
                        std::fs::Permissions::from_mode(mode),
                    )
                    .unwrap();
                    continue;
                }
                _ => {}
            }
            judged += 1;
            let carrying = file_carries
                && eess_kernel::carried::holds_stand_in(&Value::Array(args.clone()).to_string());
            let answered = if carrying {
                answer_carrying(function, &args)
            } else {
                answer(function, &args, &run)
            };
            let native = match answered {
                // A callback's keys are recorded by `collectObjectLiteralFunctions`' cases; stock's
                // `ExtractedCallback` hands back no keys, so the replay compares where each is.
                Ok(Called::Value(mut v, stderr)) if function == "extractCallbacks" => {
                    for found in v.as_array_mut().into_iter().flatten() {
                        if let Some(o) = found.as_object_mut() {
                            o.remove("keyPath");
                        }
                    }
                    json!({ "output": v, "stderr": stderr })
                }
                Ok(Called::Value(v, stderr)) => json!({ "output": v, "stderr": stderr }),
                Ok(Called::Threw(threw)) => json!({ "threw": threw, "stderr": "" }),
                // `answer` reads every written value back (`Called::read`).
                Ok(Called::Written(..)) => json!({ "refused": "a written answer, not read" }),
                Err(refused) => json!({ "refused": refused }),
            };
            let recorded = match case.get("threw") {
                Some(t) => json!({ "threw": t, "stderr": case["stderr"] }),
                None => json!({ "output": case["output"], "stderr": case["stderr"] }),
            };
            let key = format!("{prefix}{function} #{at}");
            let differs = !same(&native, &recorded);
            // The scratch folder is another in every run: a pinned answer names it as the cases do.
            used.saw(&key, Ok(differs), &|| {
                let said = native.to_string().replace(&scratch_text, "<SCRATCH>");
                serde_json::from_str(&said).unwrap()
            });
            if differs && !listed.contains_key(&key) && !used.is_decided(&key) {
                differing.push(format!(
                    "{function} ({}): native {native}, stock {recorded}",
                    case["note"].as_str().unwrap_or_default()
                ));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&scratch);
    used.check(true);
    println!(
        "called cases: judged {judged}, differing {}",
        differing.len()
    );
    assert!(
        differing.is_empty(),
        "{} of {judged} differ from stock:\n{}",
        differing.len(),
        differing.join("\n")
    );
}

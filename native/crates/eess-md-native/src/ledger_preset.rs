//! eess-md's two ledger presets called as a caller calls them, with the options as data:
//! `honestyAtClose(corpus, options)` and `ledgerStats(corpus, options)` (`rules/ledger.ts`), the
//! preset's refusals (`resolveVocabulary`, `validateMarks` from `model/task-items.ts`, `labelNames`)
//! and `finishPreset`'s report modes. eess's own gate (`cmd/ledger.rs`) builds its lanes from
//! `scripts/lib/ledger-lanes.mjs` and does not come through here.
use serde_json::Value;
use unicode_segmentation::UnicodeSegmentation;

use eess_kernel::report::ReportMode;
use eess_kernel::words::Words;

use crate::ledger::{self, Ctx, Doc, DocLane, Grammar, Lane, Stats};
use crate::ledger_findings::{self as kernel, Receipt, V};
use crate::re::{js_space, trim_str};

const DEFAULT_DONE_FOLDERS: [&str; 5] = [
    "/completed/",
    "/fixed/",
    "/wont-do/",
    "/delivered/",
    "/archived/",
];
const DEFAULT_BOARD_FILES: [&str; 5] = [
    "ROADMAP.md",
    "BUGS.md",
    "REFINEMENT.md",
    "SUPPORT.md",
    "README.md",
];
const DEFAULT_STATES: [&str; 5] = ["Draft", "Ready", "Open", "Done", "Won't-do"];
const DEFAULT_TERMINAL_STATES: [&str; 2] = ["Done", "Won't-do"];
const DECLARABLE: [&str; 3] = ["open", "done", "unjudged"];

/// Why a call has no answer here: eess-md refuses it (`ArchConfigError`, with its message), or it
/// holds an option this reader does not take.
#[derive(Debug, Clone, PartialEq)]
pub enum Refusal {
    Config(String),
    Unsupported(String),
}

/// What `honestyAtClose` gave: the receipt (`report: 'return'`, or a run with nothing to throw),
/// or the `ArchRuleError` it threw, with its violations and message.
#[derive(Debug, Clone)]
pub enum Answer {
    Returned(Receipt),
    Threw(Vec<V>, String),
}

/// An option absent or `null` (the recorder writes `undefined` as `null`; eess-md reads both with `??`).
fn given<'a>(o: &'a Value, key: &str) -> Option<&'a Value> {
    o.get(key).filter(|v| !v.is_null())
}

fn strings(o: &Value, key: &str, default: &[&str]) -> Result<Vec<String>, Refusal> {
    match given(o, key) {
        None => Ok(default
            .iter()
            .map(std::string::ToString::to_string)
            .collect()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|x| {
                x.as_str().map(str::to_string).ok_or_else(|| {
                    Refusal::Unsupported(format!("`{key}` holds a value that is not a string"))
                })
            })
            .collect(),
        Some(_) => Err(Refusal::Unsupported(format!("`{key}` is not an array"))),
    }
}

/// `JSON.stringify` of a list of strings, joined as `resolveVocabulary`'s remedy joins them.
fn listed(xs: &[&str]) -> String {
    xs.iter()
        .map(|x| serde_json::to_string(x).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(", ")
}

/// `resolveVocabulary`: `states` and `terminalStates` together, or neither (bug 0284).
fn resolve_vocabulary(
    o: &Value,
    caller: &str,
    words: &Words,
) -> Result<(Vec<String>, Vec<String>), Refusal> {
    let closing = words.step("terminalStates");
    let (states, terminal) = (given(o, "states"), given(o, "terminalStates"));
    match (states, terminal) {
        (None, None) => Ok((
            strings(o, "states", &DEFAULT_STATES)?,
            strings(o, "terminalStates", &DEFAULT_TERMINAL_STATES)?,
        )),
        (Some(_), Some(_)) => Ok((
            strings(o, "states", &[])?,
            strings(o, "terminalStates", &[])?,
        )),
        _ => {
            let why = format!(
                "The two declare one vocabulary — `states` lists every State: token, `{closing}` the ones that mean closed — and a half takes the other from the defaults, which can leave a closing token outside the terminal set: its records are never treated as done, and their open boxes pass unchecked."
            );
            let remedy = if states.is_none() {
                "Pass `states` too, as your full vocabulary: every State: token your records use, including these terminal ones.".to_string()
            } else {
                format!(
                    "Pass `{closing}` too: the tokens in `states` that mean closed. To keep the defaults and add your own, extend both — {}, {}.",
                    words.option("states", &format!("[{}, …yours]", listed(&DEFAULT_STATES))),
                    words.option(
                        "terminalStates",
                        &format!("[{}, …your closing ones]", listed(&DEFAULT_TERMINAL_STATES))
                    )
                )
            };
            let half = if states.is_none() {
                format!("`{closing}` without `states`")
            } else {
                format!("`states` without `{closing}`")
            };
            Err(Refusal::Config(format!(
                "{} was given {half}. {why} {remedy}",
                words.step(caller)
            )))
        }
    }
}

/// `validateMarks`: each declared mark is one grapheme a box can hold, not GFM's own, declared
/// open, done or unjudged. The marks, in `Object.entries` order, as the recorded object has them.
pub fn validate_marks(o: &Value, words: &Words) -> Result<Vec<(String, String)>, Refusal> {
    let Some(marks) = given(o, "marks") else {
        return Ok(Vec::new());
    };
    let Value::Object(marks) = marks else {
        return Err(Refusal::Unsupported("`marks` is not an object".into()));
    };
    let mut out = Vec::new();
    for (key, value) in marks {
        if key.graphemes(true).count() != 1 {
            return Err(Refusal::Config(format!(
                "box mark '{key}' is not one grapheme; a mark is the one character a reader sees between the brackets."
            )));
        }
        let one_space = {
            let units: Vec<u16> = key.encode_utf16().collect();
            units.len() == 1 && js_space(units[0]) && key != " "
        };
        if key == "[" || key == "]" || one_space {
            return Err(Refusal::Config(format!(
                "box mark {} can never be read as a mark: a bracket ends the box, and GFM reads whitespace as its own.",
                serde_json::to_string(key).unwrap_or_default()
            )));
        }
        if matches!(key.as_str(), " " | "x" | "X") {
            return Err(Refusal::Config(format!(
                "box mark '{key}' is GFM's own; GFM reads [ ] as open and [x] as done, so it cannot be declared."
            )));
        }
        match value.as_str() {
            Some(state) if DECLARABLE.contains(&state) => {
                out.push((key.clone(), state.to_string()))
            }
            // `undefined` is written `null` by the recorder; a recorded `null` is read as `null`.
            _ => {
                return Err(Refusal::Config(format!(
                    "box mark '{key}' is declared {}; declare it {}, {} or {}.",
                    serde_json::to_string(value).unwrap_or_default(),
                    words.text("open"),
                    words.text("done"),
                    words.text("unjudged")
                )));
            }
        }
    }
    Ok(out)
}

/// `labelNames`: `label` (default `State`), then `aliases`, trimmed; an empty one is refused.
fn label_names(o: &Value, caller: &str, words: &Words) -> Result<Vec<String>, Refusal> {
    let label = match given(o, "label") {
        None => "State".to_string(),
        Some(Value::String(s)) => s.clone(),
        Some(_) => return Err(Refusal::Unsupported("`label` is not a string".into())),
    };
    let mut names = vec![label];
    names.extend(strings(o, "aliases", &[])?);
    let names: Vec<String> = names.iter().map(|l| trim_str(l).to_string()).collect();
    if names.iter().any(String::is_empty) {
        return Err(Refusal::Config(format!(
            "{} was given an empty `label` or alias. Name the label your records write their state under, e.g. {}.",
            words.step(caller),
            words.option("label", &words.text("Status"))
        )));
    }
    Ok(names)
}

fn flag(o: &Value, key: &str) -> Result<bool, Refusal> {
    match given(o, key) {
        None => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(Refusal::Unsupported(format!("`{key}` is not a boolean"))),
    }
}

/// `readReportMode(options.report)`, for the modes it knows.
fn report_mode(o: &Value) -> Result<ReportMode, Refusal> {
    match given(o, "report").map(|v| v.as_str()) {
        None | Some(Some("throw")) => Ok(ReportMode::Throw),
        Some(Some("return")) => Ok(ReportMode::Return),
        Some(Some("warn")) => Ok(ReportMode::Warn),
        _ => Err(Refusal::Unsupported(
            "a `report` mode readReportMode refuses (its message is not ported)".into(),
        )),
    }
}

const KNOWN: [&str; 13] = [
    "doneFolders",
    "boardFiles",
    "closeInPlace",
    "states",
    "terminalStates",
    "expectEmptyHeaders",
    "marks",
    "label",
    "aliases",
    "report",
    "format",
    "reason",
    "expectEmpty",
];

/// The options of one call as the lane the ledger reads, after the refusals in the preset's order.
/// `reported`: whether `finishPreset`'s report options are read here (a caller that finishes the
/// receipt itself reads them in its own `finishPreset`).
fn lane(o: &Value, caller: &str, reported: bool, words: &Words) -> Result<Lane, Refusal> {
    if let Value::Object(m) = o {
        if let Some(k) = m.keys().find(|k| !KNOWN.contains(&k.as_str())) {
            return Err(Refusal::Unsupported(format!(
                "an option the preset does not declare: `{k}`"
            )));
        }
        for k in ["format", "reason", "expectEmpty"] {
            if reported && given(o, k).is_some() {
                return Err(Refusal::Unsupported(format!(
                    "the report option `{k}` is not read here"
                )));
            }
        }
    } else if !o.is_null() {
        return Err(Refusal::Unsupported("the options are not an object".into()));
    }
    let done_folders = strings(o, "doneFolders", &DEFAULT_DONE_FOLDERS)?;
    let board_files = strings(o, "boardFiles", &DEFAULT_BOARD_FILES)?;
    let close_in_place = flag(o, "closeInPlace")?;
    let (states, terminal) = resolve_vocabulary(o, caller, words)?;
    let marks = if caller == "honestyAtClose" {
        validate_marks(o, words)?
    } else {
        Vec::new()
    };
    let expect_empty_headers = flag(o, "expectEmptyHeaders")?;
    let labels = label_names(o, caller, words)?;
    Ok(Lane {
        name: String::new(),
        dir: String::new(),
        done_folders,
        board_files,
        marks,
        states,
        terminal,
        labels,
        close_in_place,
        expect_empty_headers,
        words: words.clone(),
    })
}

fn read_all(lane: &Lane, docs: &[Doc]) -> Vec<DocLane> {
    // As the gate reads them (`cmd/ledger.rs`): each document on its own, in order, with one
    // reader for the lane (finding 4621), on the threads their number asks for (`eess_kernel::pool`).
    let ctx = Ctx::new(lane);
    eess_kernel::pool::map(docs, |d| ctx.analyse(d))
}

/// `honestyAtClose(corpus, options)` over a corpus's documents, in its order. `texts` gives a
/// violating file's text, for its waivers.
pub fn honesty_at_close(
    docs: &[Doc],
    options: &Value,
    words: &Words,
    texts: &dyn Fn(&str) -> Option<String>,
) -> Result<Answer, Refusal> {
    let lane = lane(options, "honestyAtClose", true, words)?;
    let report = report_mode(options)?;
    let read = read_all(&lane, docs);
    let refs: Vec<&Doc> = docs.iter().collect();
    let mut stderr = crate::ledger_findings::Writes::default();
    let receipt =
        ledger::honesty_at_close_receipt(&Grammar::new(), &lane, &refs, &read, texts, &mut stderr);
    Ok(match kernel::finish(receipt, report) {
        Ok(r) => Answer::Returned(r),
        Err((v, message)) => Answer::Threw(v, message),
    })
}

/// What `honestyAtClose(corpus, options)` hands `finishPreset`: the merged receipt of its rules,
/// before the evidence gate and the report (`rules/ledger.ts`'s own `finishPreset` line reports it,
/// so a failing call's stack names eess-md's function, as finding 4502 did for `adrEnforcement`).
/// The report options are left to that `finishPreset`. What its rules' filters wrote on stderr and
/// the findings their waivers removed come back beside it, for the host's run (finding 4645).
pub fn honesty_at_close_unfinished(
    docs: &[Doc],
    options: &Value,
    words: &Words,
    texts: &dyn Fn(&str) -> Option<String>,
) -> Result<(Receipt, crate::ledger_findings::Writes), Refusal> {
    let lane = lane(options, "honestyAtClose", false, words)?;
    let read = read_all(&lane, docs);
    let refs: Vec<&Doc> = docs.iter().collect();
    let mut writes = crate::ledger_findings::Writes::default();
    let receipt =
        ledger::honesty_at_close_receipt(&Grammar::new(), &lane, &refs, &read, texts, &mut writes);
    Ok((receipt, writes))
}

/// `ledgerStats(corpus, options)`.
pub fn ledger_stats(docs: &[Doc], options: &Value, words: &Words) -> Result<Stats, Refusal> {
    let lane = lane(options, "ledgerStats", true, words)?;
    Ok(ledger::stats(&read_all(&lane, docs)))
}

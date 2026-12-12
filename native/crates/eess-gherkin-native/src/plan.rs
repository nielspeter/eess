//! A scenario rule as the host's builder recorded it (`eess-plan/1`, ADR-025 clause 4): the chain
//! `scenarios(features({ cwd, roots }))…` as the seam carries it, made into the rule this crate
//! judges, and the answers the seam gives for it: the evidenced receipt before the filters (the
//! kernel's terminal filters and reports it) and what `.select()` admits. A step, option or value
//! this crate does not read is refused by name; nothing is guessed.
use serde_json::Value;

use crate::builder::{Excluded, ScenarioRule, Step};
use crate::load::{self, FeatureSet};
use eess_kernel::recorded_rule::{Host, Stopped, receipt_answer, selection_answer, stopped_answer};

/// `features({ cwd, roots })` as a plan names it: its roots, and its `cwd` (absent: the run's).
pub struct FeaturesCall {
    pub roots: Vec<String>,
    pub cwd: Option<String>,
}

/// The one `features()` call a value of a plan was made by.
pub fn features_call(arg: &Value) -> Result<FeaturesCall, String> {
    let step = match arg["chain"].as_array().map(Vec::as_slice) {
        Some([step]) if step["name"] == "features" => step,
        _ => return Err("a feature set that is not one features() call".to_string()),
    };
    let options = step["args"][0]
        .as_object()
        .ok_or("features() without options")?;
    if let Some(k) = options
        .keys()
        .find(|k| !["cwd", "roots"].contains(&k.as_str()))
    {
        return Err(format!("the features() option `{k}` is not read natively"));
    }
    let cwd = match options.get("cwd") {
        None | Some(Value::Null) => None,
        Some(Value::String(c)) => Some(c.clone()),
        Some(other) => return Err(format!("a features() `cwd` that is not text: {other}")),
    };
    let roots = options
        .get("roots")
        .and_then(Value::as_array)
        .ok_or("features() without roots")?
        .iter()
        .map(|r| {
            r.as_str()
                .map(str::to_string)
                .ok_or_else(|| "a features() root that is not text".to_string())
        })
        .collect::<Result<_, _>>()?;
    Ok(FeaturesCall { roots, cwd })
}

/// The feature set a `features()` call loads in the working directory `from`.
pub fn load_call(call: &FeaturesCall, from: &str) -> Result<FeatureSet, String> {
    load::features(&call.roots, call.cwd.as_deref().unwrap_or(from), from)
        .map_err(|e| format!("the feature set does not load: {e}"))
}

/// `rule({ id, because, suggestion, docs, imperative })` as given: each a string or absent.
#[derive(Default)]
struct Metadata {
    id: Option<String>,
    because: Option<String>,
    suggestion: Option<String>,
    docs: Option<String>,
    imperative: Option<String>,
}

/// A text argument: `None` when absent (`undefined` or `null`), refused when anything else.
fn optional_text(v: &Value, what: &str) -> Result<Option<String>, String> {
    match v {
        Value::String(s) => Ok(Some(s.clone())),
        Value::Null => Ok(None),
        other => Err(format!("{what} is {other}, not a string")),
    }
}

/// `rule({ id, because, suggestion, docs, imperative })`: only those keys, each a string or absent
/// (`imperative` is read only by `describeRule()`).
fn metadata(arg: &Value) -> Result<Metadata, String> {
    let o = arg.as_object().ok_or("rule() was not given an object")?;
    let mut m = Metadata::default();
    for (k, v) in o {
        let value = optional_text(v, &format!("rule({{ {k} }})"))?;
        match k.as_str() {
            "id" => m.id = value,
            "because" => m.because = value,
            "suggestion" => m.suggestion = value,
            "docs" => m.docs = value,
            "imperative" => m.imperative = value,
            other => return Err(format!("the rule() field `{other}` is not read natively")),
        }
    }
    Ok(m)
}

/// What `.excluding(…)` was given, one argument: a text, a pattern, or either in `silent()`.
fn excluded(a: &Value) -> Result<(Excluded, bool), String> {
    let (value, silent) = match a["chain"].as_array().map(Vec::as_slice) {
        Some([s]) if s["name"] == "silent" => (&s["args"][0], true),
        _ => (a, false),
    };
    let excluded = match value {
        Value::String(t) => Excluded::Text(t.clone()),
        v if v.get("regex").is_some() => match (v["regex"].as_str(), v["flags"].as_str()) {
            (Some(source), Some(flags)) => Excluded::pattern(source, flags)?,
            _ => {
                return Err(format!(
                    "excluding() was given a pattern that is not text: {v}"
                ));
            }
        },
        other => return Err(format!("excluding() was given {other}")),
    };
    Ok((excluded, silent))
}

/// The rule the steps after `scenarios(set)` write, read as `TerminalBuilder` and `RuleBuilder`
/// keep it: `.because(r)` sets the reason; `.rule(m)` replaces the metadata and sets the reason
/// when `m.because` is a non-empty text; `.should()` takes `m.because` as the reason when it is
/// given (`fork()`); `.that()` ends a condition phase. The finding's `because` is that reason.
pub fn read_steps(steps: &[Value]) -> Result<ScenarioRule, String> {
    let mut rule = ScenarioRule::default();
    let mut reason: Option<String> = None;
    let mut meta: Option<Metadata> = None;
    for step in steps {
        let arg = &step["args"][0];
        let name = step["name"].as_str().unwrap_or("");
        let text =
            || optional_text(arg, &format!("{name}()"))?.ok_or(format!("{name}() without text"));
        match name {
            "that" => rule.steps.push(Step::That),
            // `RuleBuilder`'s `and()` and `andShould()` return the builder as it is.
            "and" | "andShould" => {}
            "should" => {
                rule.steps.push(Step::Should);
                if let Some(because) = meta.as_ref().and_then(|m| m.because.clone()) {
                    reason = Some(because);
                }
            }
            "haveTag" => rule.steps.push(Step::HaveTag(text()?)),
            "resideInFeatureFile" => rule.steps.push(Step::reside_in_feature_file(text()?)?),
            "haveUniqueTitles" => rule.steps.push(Step::HaveUniqueTitles),
            "satisfy" => {
                // A function the adopter wrote, named by the host (`{host, description, as}`): an
                // object with `test` is a predicate wherever it is given (`satisfy()` dispatches by
                // its shape).
                let id = arg
                    .get("host")
                    .and_then(Value::as_u64)
                    .ok_or("satisfy() given something other than a function the host names")?;
                let description = arg["description"].as_str().unwrap_or("").to_string();
                rule.steps.push(if arg["as"] == "predicate" {
                    Step::HostPredicate(id, description)
                } else {
                    Step::HostCondition(id, description)
                });
            }
            "rule" => {
                let m = metadata(arg)?;
                if let Some(because) = m.because.as_ref().filter(|b| !b.is_empty()) {
                    reason = Some(because.clone());
                }
                meta = Some(m);
            }
            "because" => reason = optional_text(arg, "because()")?,
            "expectEmpty" => rule.expect_empty = Some(true),
            "expectNonEmpty" => rule.expect_empty = Some(false),
            "expectAllExcluded" => rule.expect_all_excluded = true,
            "excluding" => {
                for a in step["args"].as_array().into_iter().flatten() {
                    rule.exclusions.push(excluded(a)?);
                }
            }
            other => return Err(format!("the builder step `{other}()` is not read natively")),
        }
    }
    let meta = meta.unwrap_or_default();
    rule.because = reason;
    rule.id = meta.id;
    rule.suggestion = meta.suggestion;
    rule.docs = meta.docs;
    rule.imperative = meta.imperative;
    Ok(rule)
}

/// The rule a chain writes (`scenarios(set)` and every step after it), and the set it reads.
pub fn read(chain: &[Value]) -> Result<(ScenarioRule, FeaturesCall), String> {
    let (head, steps) = chain.split_first().ok_or("an empty chain")?;
    if head["name"] != "scenarios" {
        return Err(format!(
            "a rule that starts with `{}`, not scenarios()",
            head["name"]
        ));
    }
    let call = features_call(&head["args"][0])?;
    Ok((read_steps(steps)?, call))
}

/// The seam's answer to `{"op": "rule", "plan": {"chain"}, "select"?}` in the working directory
/// `from`, its hand-written functions called back on `host`: `{"judged": true, …}`, the evidenced
/// receipt before the filters (`findings`, each the host's object with `keys`, and the evidence),
/// or with `select`, the indices of the scenarios every predicate admits in the set's order and
/// whether the set loaded nothing; `{"judged": false, "reason"}` for a rule it does not read; or
/// `{"judged": false, "threw"}`, what a hand-written function threw.
pub fn answer(plan: &Value, select: bool, from: &str, host: Option<&mut Host<'_>>) -> Value {
    let mut host = host;
    let mut judged = || -> Result<Value, Stopped> {
        let chain = plan["chain"]
            .as_array()
            .ok_or_else(|| Stopped::Refused("a plan with no chain".to_string()))?;
        let (rule, call) = read(chain).map_err(Stopped::Refused)?;
        let set = load_call(&call, from).map_err(Stopped::Refused)?;
        if select {
            let elements = rule.selected_with(&set, &mut host)?;
            return Ok(selection_answer(&elements, set.features.is_empty()));
        }
        Ok(receipt_answer(&rule.evidenced(&set, &mut host)?))
    };
    judged().unwrap_or_else(stopped_answer)
}

/// The seam's answer to `{"op": "rule", "plan": {"chain"}, "describe": true}`: `describeRule()` of
/// the builder the host recorded, read off its plan as the rule is read to judge it (finding 6053),
/// `{"judged": true, "described": {"rule", "id"?, "because"?, "suggestion"?, "docs"?,
/// "imperative"?}}`; `{"judged": false, "reason"}` for a chain this crate does not read. It loads no
/// feature set: stock's `describeRule()` reads none.
pub fn describe_answer(plan: &Value) -> Value {
    let Some(chain) = plan["chain"].as_array() else {
        return stopped_answer(Stopped::Refused("a plan with no chain".to_string()));
    };
    match read(chain) {
        Ok((rule, _)) => serde_json::json!({ "judged": true, "described": rule.describe() }),
        Err(why) => stopped_answer(Stopped::Refused(why)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn chain(steps: Value) -> Vec<Value> {
        let mut c = vec![
            json!({ "name": "scenarios", "from": "@nielspeter/eess-gherkin", "args": [
            { "chain": [{ "name": "features", "from": "@nielspeter/eess-gherkin", "args": [{ "cwd": "f", "roots": ["**/*.feature"] }] }] }
        ] }),
        ];
        c.extend(steps.as_array().cloned().unwrap_or_default());
        c
    }

    #[test]
    fn a_step_or_option_not_read_is_refused_by_name() {
        let refused = |c: Vec<Value>| read(&c).err().unwrap_or_default();
        assert!(
            refused(chain(
                json!([{ "name": "satisfy", "args": [{ "opaque": "function" }] }])
            ))
            .contains("satisfy()")
        );
        assert!(
            refused(chain(
                json!([{ "name": "rule", "args": [{ "severity": "x" }] }])
            ))
            .contains("`severity`")
        );
        let mut other = chain(json!([]));
        other[0]["args"][0]["chain"][0]["args"][0]["ignore"] = json!([]);
        assert!(refused(other).contains("`ignore`"));
        assert!(
            refused(vec![json!({ "name": "classes", "args": [] })]).contains("not scenarios()")
        );
    }

    /// `step(name, args…)` in the plan's shape.
    fn step(name: &str, args: Value) -> Value {
        json!({ "name": name, "args": args })
    }

    /// The reason and metadata the steps leave, as `TerminalBuilder` keeps them (finding 5001):
    /// `rule()` replaces the metadata and sets the reason only from a non-empty `because`, `.should()`
    /// takes the metadata's `because` (`fork()`), and `.because('')` is a reason.
    #[test]
    fn because_and_rule_keep_the_reason_as_the_terminal_builder_does() {
        let read = |steps: Value| {
            read_steps(steps.as_array().map(Vec::as_slice).unwrap_or_default()).unwrap()
        };
        let r = read(json!([
            step("because", json!(["first"])),
            step("rule", json!([{ "because": "" }]))
        ]));
        assert_eq!(
            r.because.as_deref(),
            Some("first"),
            "rule() with an empty because"
        );
        let r = read(json!([
            step("because", json!(["first"])),
            step("rule", json!([{ "because": null }]))
        ]));
        assert_eq!(
            r.because.as_deref(),
            Some("first"),
            "rule() with no because"
        );
        let r = read(json!([
            step("rule", json!([{ "id": "a" }])),
            step("rule", json!([{ "docs": "d" }]))
        ]));
        assert_eq!(
            (r.id, r.docs.as_deref()),
            (None, Some("d")),
            "the second rule() replaces the first"
        );
        let r = read(json!([step("because", json!([""]))]));
        assert_eq!(
            r.because.as_deref(),
            Some(""),
            "an empty reason is a reason"
        );
        let r = read(json!([
            step("rule", json!([{ "because": "meta" }])),
            step("because", json!(["later"])),
            step("should", json!([])),
        ]));
        assert_eq!(
            r.because.as_deref(),
            Some("meta"),
            "should() takes the metadata's because"
        );
        let r = read(json!([
            step("rule", json!([{ "because": "" }])),
            step("should", json!([]))
        ]));
        assert_eq!(
            r.because.as_deref(),
            Some(""),
            "should() takes an empty because too"
        );
        assert!(
            read_steps(&[step("because", json!([5]))]).is_err(),
            "a reason that is not text"
        );
    }

    #[test]
    fn what_is_not_a_text_a_pattern_or_silent_is_refused() {
        let refused = |arg: Value| read_steps(&[step("excluding", json!([arg]))]).err();
        assert!(refused(json!(5)).is_some_and(|e| e.contains("excluding() was given 5")));
        assert!(
            refused(json!({ "regex": 5, "flags": "" })).is_some_and(|e| e.contains("not text")),
            "a pattern whose source is not text is not the empty pattern"
        );
        assert!(
            refused(json!({ "chain": [{ "name": "loud", "args": ["x"] }] })).is_some(),
            "a call other than silent()"
        );
        let other = json!({ "chain": [{ "name": "load", "args": [{ "cwd": "f", "roots": [] }] }] });
        assert!(
            features_call(&other).is_err(),
            "a set made by another function"
        );
    }

    #[test]
    fn a_chain_reads_its_steps_in_order() {
        let (rule, call) = read(&chain(json!([
            { "name": "that", "args": [] },
            { "name": "haveTag", "args": ["wip"] },
            { "name": "should", "args": [] },
            { "name": "haveUniqueTitles", "args": [] },
            { "name": "rule", "args": [{ "id": "g/u", "because": null }] },
            { "name": "excluding", "args": ["x", { "regex": "y", "flags": "i" }, { "chain": [{ "name": "silent", "args": ["z"] }] }] },
        ])))
        .unwrap();
        assert_eq!(call.cwd.as_deref(), Some("f"));
        assert_eq!(rule.id.as_deref(), Some("g/u"));
        assert_eq!(
            rule.description(),
            "that have tag @wip should be unique by title"
        );
        assert_eq!(rule.exclusions.len(), 3);
        assert!(rule.exclusions[2].1, "silent() is read");
    }

    /// A folder of one feature file with two scenarios of the same title, for `answer`.
    fn twins(name: &str) -> String {
        let dir = std::env::temp_dir().join(format!("eess-gherkin-{name}-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("f"));
        let _ = std::fs::write(
            dir.join("f/a.feature"),
            "Feature: A\n  @wip\n  Scenario: same\n  Scenario: same\n",
        );
        dir.to_string_lossy().to_string()
    }

    /// A predicate after `.should()…that()` filters: the rule asserts (finding 5000), where a
    /// predicate after `.should()` alone is misplaced, and the advice names it.
    #[test]
    fn that_ends_the_condition_phase() {
        let from = twins("that");
        let judged = |steps: Value| answer(&json!({ "chain": chain(steps) }), false, &from, None);
        let after_that = judged(json!([
            step("should", json!([])),
            step("haveUniqueTitles", json!([])),
            step("that", json!([])),
            step("haveTag", json!(["wip"])),
        ]));
        assert_eq!(after_that["judged"], true, "{after_that}");
        assert_eq!(
            after_that["findings"],
            json!([]),
            "one scenario has the tag: {after_that}"
        );
        let misplaced = judged(json!([
            step("should", json!([])),
            step("haveUniqueTitles", json!([])),
            step("haveTag", json!(["wip"])),
        ]));
        let suggestion = misplaced["findings"][0]["suggestion"]
            .as_str()
            .unwrap_or_default();
        assert!(
            suggestion.contains("\"have tag @wip\" is a predicate"),
            "{misplaced}"
        );
    }

    /// `scenarioViolation`: the rule's metadata on each finding, with its keys in that order.
    #[test]
    fn a_finding_carries_the_rule_s_metadata_and_keys() {
        let from = twins("meta");
        let a = answer(
            &json!({ "chain": chain(json!([
                step("should", json!([])),
                step("haveUniqueTitles", json!([])),
                step("rule", json!([{ "id": "g/u", "because": "b", "suggestion": "s", "docs": "d" }])),
            ])) }),
            false,
            &from,
            None,
        );
        let f = &a["findings"][0];
        assert_eq!(
            (&f["ruleId"], &f["because"], &f["suggestion"], &f["docs"]),
            (&json!("g/u"), &json!("b"), &json!("s"), &json!("d")),
            "{a}"
        );
        assert_eq!(
            f["keys"],
            json!([
                "rule",
                "ruleId",
                "element",
                "file",
                "line",
                "message",
                "because",
                "suggestion",
                "docs"
            ]),
            "{a}"
        );
    }

    /// A hand-written predicate is asked about what the predicates before it admitted, and not at
    /// all when they admitted nothing; one after `.should()` is named in the advice.
    #[test]
    fn a_hand_written_predicate_is_asked_only_about_a_selection() {
        let from = twins("asked");
        let asked = std::cell::Cell::new(0);
        let mut host = |_: Value| -> Result<Value, String> {
            asked.set(asked.get() + 1);
            Ok(json!({ "values": [true] }))
        };
        let selected = |tag: &str, host: &mut Host<'_>| {
            answer(
                &json!({ "chain": chain(json!([
                    step("haveTag", json!([tag])),
                    step("satisfy", json!([{ "host": 0, "description": "are odd", "as": "predicate" }])),
                ])) }),
                true,
                &from,
                Some(host),
            )
        };
        let a = selected("no-such-tag", &mut host);
        assert_eq!(a["elements"], json!([]), "{a}");
        assert_eq!(asked.get(), 0, "nothing to ask about");
        let a = selected("wip", &mut host);
        assert_eq!(a["elements"], json!([0]), "{a}");
        assert_eq!(asked.get(), 1, "asked about the one scenario tagged");
        let a = answer(
            &json!({ "chain": chain(json!([
                step("should", json!([])),
                step("satisfy", json!([{ "host": 0, "description": "are odd", "as": "predicate" }])),
            ])) }),
            false,
            &from,
            Some(&mut |_: Value| -> Result<Value, String> {
                Ok(json!({ "values": [true, true] }))
            }),
        );
        let suggestion = a["findings"][0]["suggestion"].as_str().unwrap_or_default();
        assert!(suggestion.contains("\"are odd\" is a predicate"), "{a}");
    }

    /// A predicate and a condition the adopter wrote are called back over the set's scenarios by
    /// index; what one throws stops the rule (ADR-025 clause 6).
    #[test]
    fn hand_written_functions_are_called_back_and_what_they_throw_stops_the_rule() {
        let dir = std::env::temp_dir().join(format!("eess-gherkin-plan-{}", std::process::id()));
        let _ = std::fs::create_dir_all(dir.join("f"));
        let _ = std::fs::write(
            dir.join("f/a.feature"),
            "Feature: A\n  Scenario: one\n  Scenario: two\n",
        );
        let steps = json!([
            { "name": "that", "args": [] },
            { "name": "satisfy", "args": [{ "host": 0, "description": "are second", "as": "predicate" }] },
            { "name": "should", "args": [] },
            { "name": "satisfy", "args": [{ "host": 1, "description": "be fine", "as": "condition" }] },
        ]);
        let mut calls = Vec::new();
        let mut host = |call: Value| -> Result<Value, String> {
            calls.push(call.clone());
            Ok(if call["call"] == "test" {
                json!({ "values": [false, true] })
            } else {
                json!({ "violations": [{ "rule": call["context"]["rule"], "element": "x", "file": "f", "line": 3, "message": "m" }] })
            })
        };
        let from = dir.to_string_lossy().to_string();
        let a = answer(
            &json!({ "chain": chain(steps.clone()) }),
            false,
            &from,
            Some(&mut host),
        );
        assert_eq!(a["judged"], true, "{a}");
        assert_eq!(a["examined"], 1, "{a}");
        assert_eq!(
            calls[1]["elements"],
            json!([1]),
            "the condition sees what the predicate admitted"
        );
        assert_eq!(
            calls[1]["context"]["rule"],
            "that are second should be fine"
        );
        assert_eq!(
            a["findings"][0]["keys"],
            json!(["rule", "element", "file", "line", "message"]),
            "{a}"
        );
        let mut throws = |_: Value| -> Result<Value, String> { Ok(json!({ "threw": "no" })) };
        let a = answer(
            &json!({ "chain": chain(steps) }),
            false,
            &from,
            Some(&mut throws),
        );
        assert_eq!(a, json!({ "judged": false, "threw": "no" }));
    }

    /// A `features()` option this reader cannot take, a plan with no chain and a set that does not
    /// load are each refused by name.
    #[test]
    fn a_features_call_or_plan_it_cannot_read_is_refused_by_name() {
        let call = |options: Value| {
            features_call(&json!({ "chain": [{ "name": "features", "args": [options] }] }))
                .err()
                .unwrap_or_default()
        };
        assert_eq!(call(json!("f")), "features() without options");
        assert_eq!(
            call(json!({ "cwd": 5, "roots": [] })),
            "a features() `cwd` that is not text: 5"
        );
        assert_eq!(call(json!({ "cwd": "f" })), "features() without roots");
        assert_eq!(
            call(json!({ "roots": ["a", 5] })),
            "a features() root that is not text"
        );
        assert!(
            call(json!({ "cwd": null, "roots": [] })).is_empty(),
            "a null cwd is the run's"
        );
        let reason = |plan: Value| answer(&plan, false, "/", None)["reason"].clone();
        assert_eq!(reason(json!({})), "a plan with no chain");
        let missing = reason(json!({ "chain": [{ "name": "scenarios", "args": [
            { "chain": [{ "name": "features", "args": [{ "cwd": "no-such-folder-here", "roots": ["**"] }] }] }
        ] }] }));
        assert_eq!(
            missing,
            "the feature set does not load: ENOENT: no such file or directory, scandir 'no-such-folder-here'"
        );
    }

    /// Every step the reader takes, and one it does not: a glob, the two expectations, a rule with
    /// no sentence (`unnamed`), and a selection that admits nothing (examined 0, nothing found).
    #[test]
    fn each_step_is_read_and_an_unknown_one_is_refused() {
        let steps =
            |steps: Value| read_steps(steps.as_array().map(Vec::as_slice).unwrap_or_default());
        let rule = steps(json!([
            step("resideInFeatureFile", json!(["**/a.feature"])),
            step("expectNonEmpty", json!([])),
            step("expectEmpty", json!([])),
        ]))
        .unwrap();
        assert_eq!(
            rule.description(),
            "that reside in feature file '**/a.feature'"
        );
        assert_eq!(rule.expect_empty, Some(true), "the last expectation holds");
        assert_eq!(
            steps(json!([step("haveFooBar", json!([]))]))
                .err()
                .unwrap_or_default(),
            "the builder step `haveFooBar()` is not read natively"
        );
        let from = twins("unnamed");
        let a = answer(&json!({ "chain": chain(json!([])) }), false, &from, None);
        assert_eq!(a["findings"][0]["ruleId"], json!(null), "{a}");
        assert_eq!(a["findings"][0]["rule"], "unnamed", "{a}");
        let a = answer(
            &json!({ "chain": chain(json!([
                step("haveTag", json!(["no-such-tag"])),
                step("should", json!([])),
                step("haveUniqueTitles", json!([])),
            ])) }),
            false,
            &from,
            None,
        );
        assert_eq!(
            (&a["examined"], &a["sourceEmpty"]),
            (&json!(0), &json!(false)),
            "{a}"
        );
    }

    /// A `describe` request whose plan holds no chain is malformed: only a host sends one, and the
    /// host's recorder always writes the chain. The engine refuses it by name, as `answer` does
    /// (finding 6063). The refusal of a chain it does not read is pinned by the recorded cases stock
    /// throws on (`tests/describe_cases.rs`).
    #[test]
    fn a_describe_request_without_a_chain_is_refused_by_name() {
        for plan in [json!({}), json!({ "chain": "scenarios" }), json!(null)] {
            assert_eq!(
                describe_answer(&plan),
                json!({ "judged": false, "reason": "a plan with no chain" }),
                "{plan}"
            );
        }
    }
}

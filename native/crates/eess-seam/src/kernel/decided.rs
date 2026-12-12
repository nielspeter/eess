//! The kernel's decisions a host used to make itself (finding 5956, steps 6a to 6e): each is
//! `{"op":"call","function","args"}`, its arguments the caller's values as data, and the line
//! `{"value"}` (with `"writes"` when it wrote). A refusal is the value `{"error": {"name":
//! "ArchConfigError", "subject", "message"}}`, which the host throws.
//!
//! - `readReportMode(mode, extraModes)`: the mode, or the refusal; `mode` as the host reads the
//!   caller's value (`null` for none, text, a boolean, `{"number": String(n)}`, `{"typeof"}`);
//! - `detectFormat(env)`, `isCI(env)`: in the environment the host reads now;
//! - `setCorrespondence(aKeys, bKeys)`;
//! - `ruleDescriptionOf(predicates, conditions, subject?)`: over each one's `description`;
//! - `correspondenceAssertsCardinality(checks)`: over each check as the kernel noted it;
//! - `validateOverrides(keys, knownIds)` (`keys`: `null` for no overrides): its lines on stderr;
//! - `dispatchRule(override, defaultSeverity)`: `{"off": <evidence>}`, `{"warn": true}` or
//!   `{"error": true}`; the warned receipt is `dispatchRule.warn` (`kernel.rs`);
//! - `registerSourceText(root, files, slot)`: the claimed root (`null`: claimed already with these
//!   texts), or the refusal; `files` as `[[key, text | null]…]` in the caller's order, `slot` the
//!   realm's registry as the host reads it ([`slot_of`]). Where the host keeps the texts (`{"claimed":
//!   [root…]}`) and `root` is claimed already, `{"wants": <that root>}`: the host asks again with
//!   that one root's texts (`"with"`), the only ones a claim compares (finding 5971);
//! - `sourceLookup(file, slot)`: where the waiver scan reads `file` from, under that registry;
//! - `checkAllEmptyViolation()`: eess-ts's `checkAll([])` finding, as the host's object;
//! - `tsconfigNotFound(door, resolved)`: the refusal of `project()` or `workspace()` (`door`) for
//!   the first resolved tsconfig that does not exist, or `null`.
use eess_kernel::config_error::{ConfigError, ModeValue, ReadMode, read_report_mode};
use eess_kernel::report::{Dispatched, OutputFormat, dispatched, is_ci};
use eess_kernel::session::Session;
use eess_kernel::source_roots::{Foreign, Lookup, Registry, Slot, SourceText};
use serde_json::{Value, json};

use super::calls::{arg, text};

/// One of the functions this module answers: `None` for a name it does not have.
pub(super) fn decided(
    function: &str,
    args: &[Value],
    session: &mut Session,
) -> Option<Result<Value, String>> {
    Some(match function {
        "readReportMode" => report_mode(function, args),
        "detectFormat" => invocation(function, args).map(|run| json!(OutputFormat::detect(&run).as_str())),
        "isCI" => invocation(function, args).map(|run| json!(is_ci(&run))),
        "setCorrespondence" => texts(function, arg(args, 0)).and_then(|a| {
            let b = texts(function, arg(args, 1))?;
            let r = eess_kernel::matching::set_correspondence(&a, &b);
            Ok(json!({ "missing": r.missing, "orphans": r.orphans, "aEmpty": r.a_empty, "bEmpty": r.b_empty }))
        }),
        "ruleDescriptionOf" => texts(function, arg(args, 0)).and_then(|p| {
            let c = texts(function, arg(args, 1))?;
            Ok(json!(eess_kernel::host_rule::rule_description_of(&p, &c, arg(args, 2).as_str())))
        }),
        "correspondenceAssertsCardinality" => Ok(json!(
            eess_kernel::host_rule::correspondence_asserts_cardinality(
                arg(args, 0).as_array().map_or(&[], Vec::as_slice)
            )
        )),
        "validateOverrides" => validated(function, args, session),
        "dispatchRule" => Ok(dispatch(args)),
        "registerSourceText" => register(function, args),
        "checkAllEmptyViolation" => Ok(eess_kernel::violation::host_answer(
            &eess_kernel::emitter::check_all_empty_violation(),
        )),
        "tsconfigNotFound" => tsconfig_not_found(function, args),
        "sourceLookup" => text(function, args, 0).and_then(|file| {
            let registry = SourceText { slot: slot_of(arg(args, 1))? };
            Ok(lookup_value(&registry.lookup(file)))
        }),
        _ => return None,
    })
}

/// A refusal, as the value the host throws.
fn refusal(e: &ConfigError) -> Value {
    json!({ "error": { "name": "ArchConfigError", "subject": e.subject, "message": e.message } })
}

fn texts(function: &str, v: &Value) -> Result<Vec<String>, String> {
    v.as_array()
        .ok_or_else(|| format!("{function}: not a list"))?
        .iter()
        .map(|t| t.as_str().map(str::to_string))
        .collect::<Option<_>>()
        .ok_or_else(|| format!("{function}: a list with a value that is not a text"))
}

fn report_mode(function: &str, args: &[Value]) -> Result<Value, String> {
    let given = arg(args, 0);
    let number;
    let mode = match given {
        Value::Null => ModeValue::Absent,
        Value::String(t) => ModeValue::Text(t),
        Value::Bool(b) => ModeValue::Bool(*b),
        Value::Object(o) if o.contains_key("number") => {
            number = o["number"].as_str().unwrap_or_default().to_string();
            ModeValue::Number(number)
        }
        Value::Object(o) => match o.get("typeof").and_then(Value::as_str) {
            Some("object") => ModeValue::Other("object"),
            Some("function") => ModeValue::Other("function"),
            Some("symbol") => ModeValue::Other("symbol"),
            Some("bigint") => ModeValue::Other("bigint"),
            other => return Err(format!("{function}: not a type a mode has: {other:?}")),
        },
        other => {
            return Err(format!(
                "{function}: a mode that is not as the host reads one: {other}"
            ));
        }
    };
    let extra = match arg(args, 1) {
        Value::Null => Vec::new(),
        v => texts(function, v)?,
    };
    let names: Vec<&str> = extra.iter().map(String::as_str).collect();
    Ok(match read_report_mode(&mode, &names) {
        Ok(ReadMode::Mode(m)) => json!(match m {
            eess_kernel::report::ReportMode::Throw => "throw",
            eess_kernel::report::ReportMode::Return => "return",
            eess_kernel::report::ReportMode::Warn => "warn",
        }),
        Ok(ReadMode::Extra(i)) => json!(names.get(i)),
        Err(e) => refusal(&e),
    })
}

/// The run's environment as the host read it when it asked (`{name: value}`).
fn invocation(function: &str, args: &[Value]) -> Result<eess_kernel::Invocation, String> {
    let env = arg(args, 0)
        .as_object()
        .ok_or_else(|| format!("{function}: an environment that is not a record"))?;
    let mut run = eess_kernel::Invocation::at("/");
    run.env = env
        .iter()
        .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
        .collect();
    Ok(run)
}

fn validated(function: &str, args: &[Value], session: &mut Session) -> Result<Value, String> {
    let keys = match arg(args, 0) {
        Value::Null => None,
        v => Some(texts(function, v)?),
    };
    let known = texts(function, arg(args, 1))?;
    eess_kernel::report::validate_overrides(session, keys.as_deref(), &known);
    Ok(Value::Null)
}

/// `dispatchRule`'s effective severity: the caller's override for the rule as the host read it
/// (`null`: none; a value that is not a text, `{"other": true}`), and the preset's default.
fn dispatch(args: &[Value]) -> Value {
    let given = match arg(args, 0) {
        Value::Null => None,
        Value::String(s) => Some(s.as_str()),
        _ => Some(""),
    };
    match dispatched(given, arg(args, 1).as_str().unwrap_or_default()) {
        Dispatched::Off => json!({ "off": { "examined": 0, "notRun": true } }),
        Dispatched::Warn => json!({ "warn": true }),
        Dispatched::Error => json!({ "error": true }),
    }
}

fn register(function: &str, args: &[Value]) -> Result<Value, String> {
    let root = text(function, args, 0)?;
    let files: Vec<(String, Option<String>)> = arg(args, 1)
        .as_array()
        .ok_or_else(|| format!("{function}: files that are not a list"))?
        .iter()
        .map(|e| {
            let key = e[0].as_str().ok_or("a key that is not a text")?;
            Ok((key.to_string(), e[1].as_str().map(str::to_string)))
        })
        .collect::<Result<_, &str>>()
        .map_err(|e| format!("{function}: {e}"))?;
    let slot = arg(args, 2);
    let mut registry = SourceText {
        slot: slot_of(slot)?,
    };
    // A root claimed already, whose texts the host keeps and did not hand: asked for, then compared.
    if slot.get("claimed").is_some()
        && let Some(again) = registry.claimed_already(root)
        && slot["with"][0].as_str() != Some(again.as_str())
    {
        return Ok(json!({ "wants": again }));
    }
    let before = claimed(&registry).len();
    Ok(match registry.register(root, &files) {
        Err(e) => refusal(&e),
        Ok(()) => {
            let after = claimed(&registry);
            if after.len() > before {
                json!(after.last())
            } else {
                Value::Null
            }
        }
    })
}

fn claimed(registry: &SourceText) -> Vec<String> {
    match &registry.slot {
        Slot::Registry(r) => r.roots().map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

/// The realm's source-text registry, as the host reads its key: `null` or `{"none": true}` (no
/// registry), `{"locked": true}` (none, and the key cannot be written), `{"roots": [[root, [[key,
/// text]…]]…]}` (a registry of this kernel's shape), `{"claimed": [root…]}` (one whose texts the
/// host keeps, each asked for as it is needed; with `"with": [root, [[key, text]…]]`, that one
/// root's texts handed), or `{"foreign": …}` (anything else: `"null"`, `{"typeof"}`, `"noVersion"`,
/// `{"shape": String(version)}`).
pub(super) fn slot_of(v: &Value) -> Result<Slot, String> {
    let pairs = |t: &Value| -> Option<Vec<(String, String)>> {
        t.as_array()?
            .iter()
            .map(|e| Some((e[0].as_str()?.to_string(), e[1].as_str()?.to_string())))
            .collect()
    };
    if v.is_null() || v["none"] == true {
        return Ok(Slot::Empty);
    }
    if v["locked"] == true {
        return Ok(Slot::Locked);
    }
    // The roots only, their texts the host's, asked for as a lookup needs one (`kernel.rs`).
    if let Some(names) = v.get("claimed") {
        let names = names
            .as_array()
            .and_then(|l| l.iter().map(|r| r.as_str().map(str::to_string)).collect())
            .ok_or("a registry whose roots are not texts")?;
        let Some(with) = v.get("with") else {
            return Ok(Slot::Registry(Registry::of_roots(names)));
        };
        let root = with[0]
            .as_str()
            .ok_or("a registry's handed root that is not a text")?;
        let mut texts = pairs(&with[1])
            .ok_or("a registry's handed texts that are not as the host reads them")?;
        let roots = names
            .into_iter()
            .map(|name| {
                let held = if name == root {
                    std::mem::take(&mut texts)
                } else {
                    Vec::new()
                };
                (name, held)
            })
            .collect();
        return Ok(Slot::Registry(Registry::from_roots(roots)));
    }
    if let Some(roots) = v.get("roots") {
        let roots = roots
            .as_array()
            .and_then(|list| {
                list.iter()
                    .map(|r| Some((r[0].as_str()?.to_string(), pairs(&r[1])?)))
                    .collect::<Option<Vec<_>>>()
            })
            .ok_or("a registry whose roots are not as the host reads them")?;
        return Ok(Slot::Registry(Registry::from_roots(roots)));
    }
    let foreign = &v["foreign"];
    Ok(Slot::Unreadable(match foreign {
        Value::String(s) if s == "null" => Foreign::Null,
        Value::String(s) if s == "noVersion" => Foreign::NoShapeVersion,
        Value::Object(o) if o.contains_key("typeof") => {
            Foreign::NotAnObject(o["typeof"].as_str().unwrap_or_default().to_string())
        }
        Value::Object(o) if o.contains_key("shape") => {
            Foreign::Shape(o["shape"].as_str().unwrap_or_default().to_string())
        }
        other => return Err(format!("not a registry slot: {other}")),
    }))
}

fn lookup_value(found: &Lookup) -> Value {
    match found {
        Lookup::Disk => json!({ "kind": "disk" }),
        Lookup::Text(text) => json!({ "kind": "text", "text": text }),
        Lookup::Finding { cause, remedy } => {
            json!({ "kind": "finding", "cause": cause, "remedy": remedy })
        }
    }
}

fn tsconfig_not_found(function: &str, args: &[Value]) -> Result<Value, String> {
    use eess_kernel::config_error::{TsconfigDoor, tsconfig_not_found};
    let door = match arg(args, 0).as_str() {
        Some("project") => TsconfigDoor::Project,
        Some("workspace") => TsconfigDoor::Workspace,
        other => {
            return Err(format!(
                "{function}: not a door that loads a tsconfig: {other:?}"
            ));
        }
    };
    let resolved = texts(function, arg(args, 1))?;
    Ok(tsconfig_not_found(door, &resolved).map_or(Value::Null, |e| refusal(&e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(function: &str, args: Value) -> Value {
        let mut session = Session::new("/");
        let args = args.as_array().cloned().unwrap_or_default();
        decided(function, &args, &mut session)
            .expect("a function of this module")
            .expect("an answer")
    }

    #[test]
    fn a_dispatched_rule_is_off_warned_or_run_by_its_effective_severity() {
        let off = json!({ "off": { "examined": 0, "notRun": true } });
        assert_eq!(asked("dispatchRule", json!([null, "off"])), off);
        assert_eq!(asked("dispatchRule", json!(["off", "error"])), off);
        assert_eq!(
            asked("dispatchRule", json!(["warn", "off"])),
            json!({ "warn": true })
        );
        // An override that is no text is neither `'off'` nor `'warn'`: the rule runs.
        assert_eq!(
            asked("dispatchRule", json!([{ "other": true }, "warn"])),
            json!({ "error": true })
        );
    }

    #[test]
    fn a_report_mode_is_read_as_the_host_hands_the_callers_value() {
        assert_eq!(asked("readReportMode", json!([null, null])), json!("throw"));
        assert_eq!(
            asked("readReportMode", json!(["builders", ["builders"]])),
            json!("builders")
        );
        let refused = asked("readReportMode", json!([{ "number": "NaN" }, []]));
        assert_eq!(refused["error"]["subject"], "report");
        assert!(
            refused["error"]["message"]
                .as_str()
                .is_some_and(|m| m.starts_with("report: NaN is not a report mode"))
        );
        assert_eq!(
            asked("readReportMode", json!([{ "typeof": "function" }, []]))["error"]["message"]
                .as_str()
                .map(|m| m.contains("a value of type function")),
            Some(true)
        );
    }

    #[test]
    fn a_claim_answers_its_root_once_and_a_lookup_reads_the_registry_it_is_handed() {
        let root = "/eess-seam-decided-test/root";
        let files = json!([["a.md", "# A\n"]]);
        assert_eq!(
            asked(
                "registerSourceText",
                json!([format!("{root}/"), files, { "none": true }])
            ),
            json!(root)
        );
        let registry = json!({ "roots": [[root, [["a.md", "# A\n"]]]] });
        assert_eq!(
            asked("registerSourceText", json!([root, files, registry])),
            Value::Null
        );
        assert_eq!(
            asked("sourceLookup", json!([format!("{root}/a.md"), registry])),
            json!({ "kind": "text", "text": "# A\n" })
        );
        assert_eq!(
            asked(
                "sourceLookup",
                json!([format!("{root}/a.md"), { "foreign": "null" }])
            )["kind"],
            "finding"
        );
        // Locked: the claim the realm could not write is refused in the kernel's words.
        assert!(
            asked(
                "registerSourceText",
                json!([root, files, { "locked": true }])
            )["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("could not be written"))
        );
    }

    /// Finding 5971: under a registry whose texts the host keeps (`claimed`), a claim hands no
    /// other root's texts; a root claimed already asks for its own (`wants`) and compares them.
    #[test]
    fn a_claim_under_a_registry_the_host_keeps_asks_only_for_its_own_roots_texts() {
        let root = "/eess-seam-decided-test/kept";
        let files = json!([["a.md", "# A\n"]]);
        let held = json!({ "claimed": ["/eess-seam-decided-test/other", root] });
        assert_eq!(
            asked(
                "registerSourceText",
                json!([format!("{root}/"), files, held])
            ),
            json!({ "wants": root })
        );
        let with = |texts: Value| json!({ "claimed": ["/eess-seam-decided-test/other", root], "with": [root, texts] });
        assert_eq!(
            asked(
                "registerSourceText",
                json!([root, files, with(json!([["a.md", "# A\n"]]))])
            ),
            Value::Null
        );
        assert!(
            asked(
                "registerSourceText",
                json!([root, files, with(json!([["a.md", "# B\n"]]))])
            )["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("already claimed with other texts"))
        );
        // Another root is claimed without any text handed; one inside a claimed root overlaps.
        let new = "/eess-seam-decided-test/new";
        assert_eq!(
            asked("registerSourceText", json!([new, files, held])),
            json!(new)
        );
        assert!(
            asked(
                "registerSourceText",
                json!([format!("{root}/in"), files, held])
            )["error"]["message"]
                .as_str()
                .is_some_and(|m| m.contains("overlaps the claimed root"))
        );
    }

    #[test]
    fn a_correspondence_asserts_cardinality_only_with_checks_the_kernel_noted() {
        let checks = |c: Value| asked("correspondenceAssertsCardinality", json!([c]));
        assert_eq!(checks(json!([])), json!(false));
        assert_eq!(
            checks(json!([{ "check": "complete" }, { "check": "relations" }])),
            json!(true)
        );
        assert_eq!(checks(json!([{ "check": "complete" }, null])), json!(false));
    }
}

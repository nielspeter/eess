//! The kernel's glob tree (`glob-site.ts`), its configuration error and the error guards
//! (`errors.ts`), `readReportMode` (`report.ts`) and `isRecord` (`type-guards.ts`), replayed against
//! `glob_site` and `config_error`.
use eess_kernel::config_error::{
    self, ConfigError, Foreign, ModeValue, ReadMode, Thrown, read_report_mode,
};
use eess_kernel::glob_site::{
    self, Child, GlobBase, GlobKind, GlobPosition, Op, Tree, count_declared_globs,
};
use eess_kernel::report::ReportMode;
use serde_json::{Value, json};

static NULL: Value = Value::Null;

fn at(input: &[Value], i: usize) -> &Value {
    input.get(i).unwrap_or(&NULL)
}

fn from<T: serde::de::DeserializeOwned>(v: &Value, what: &str) -> Result<T, String> {
    serde_json::from_value(v.clone())
        .map_err(|e| format!("{what} the native type does not hold: {e}"))
}

fn to(v: impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

/// A recorded value whose tags JSON cannot read plainly (a Set, a Map, a class): `true` when the
/// raw value holds one other than `$undefined`.
fn tagged(raw: &Value) -> bool {
    match raw {
        Value::Array(items) => items.iter().any(tagged),
        Value::Object(m) => m
            .iter()
            .any(|(k, v)| (k.starts_with('$') && k != "$undefined") || tagged(v)),
        _ => false,
    }
}

/// A report mode as recorded, before `readReportMode` reads it.
pub fn mode_value(raw: Option<&Value>) -> ModeValue<'_> {
    match raw {
        None | Some(Value::Null) => ModeValue::Absent,
        Some(Value::Object(m)) if m.contains_key("$undefined") => ModeValue::Absent,
        Some(Value::String(s)) => ModeValue::Text(s),
        Some(Value::Bool(b)) => ModeValue::Bool(*b),
        Some(Value::Number(n)) => ModeValue::Number(n.to_string()),
        Some(Value::Object(m)) => match m.get("$number").and_then(Value::as_str) {
            Some(w) => ModeValue::Number(w.to_string()),
            None => ModeValue::Other("object"),
        },
        Some(Value::Array(_)) => ModeValue::Other("object"),
    }
}

/// `finishPreset`'s `report` option read: the mode, or the refusal as the recorded throw.
pub fn report_mode(raw: Option<&Value>) -> Result<ReportMode, Value> {
    match read_report_mode(&mode_value(raw), &[]) {
        Ok(ReadMode::Mode(m)) => Ok(m),
        Ok(ReadMode::Extra(_)) => Err(Value::Null),
        Err(e) => Err(config_threw(&e)),
    }
}

fn config_threw(e: &ConfigError) -> Value {
    json!({ "threw": { "name": "ArchConfigError", "message": e.message } })
}

/// A recorded thrown value (`{ $error, message, props }`) as the guards receive it.
fn thrown(
    raw: &Value,
    violations: &dyn Fn(&Value) -> Result<Vec<eess_kernel::Violation>, String>,
) -> Result<Thrown, String> {
    let Some(name) = raw.get("$error").and_then(Value::as_str) else {
        return Err("a value that is not an Error".into());
    };
    let props = &raw["props"];
    let list = match props.get("violations") {
        Some(v) if v.is_array() || v.get("$array").is_some() => Some(violations(&crate::plain(v))?),
        _ => None,
    };
    Ok(Thrown::read(Foreign {
        name,
        message: raw["message"].as_str().unwrap_or_default(),
        subject: props.get("subject").and_then(Value::as_str),
        violations: list,
    }))
}

fn op_of(v: &Value) -> Result<Op, String> {
    from(v, "an op")
}

/// The answer of one of these functions, as `{ value }` or `{ threw }`; `None` when `name` is not
/// one of them. `raw` is the recorded input with its tags, `input` the same as plain JSON.
pub fn call(
    name: &str,
    raw: &[Value],
    input: &[Value],
    case: &Value,
    violations: &dyn Fn(&Value) -> Result<Vec<eess_kernel::Violation>, String>,
) -> Option<Result<Value, String>> {
    let value = |v: Result<Value, String>| v.map(|v| json!({ "value": v }));
    Some(match name {
        "isFaultPosition" => {
            value(from::<GlobPosition>(at(input, 0), "a position").map(|p| json!(p.is_fault())))
        }
        "isGlobNode" => {
            value(from::<Child>(at(input, 0), "a node or leaf").map(|c| json!(c.is_node())))
        }
        "isOpaqueGlob" => {
            value(from::<Child>(at(input, 0), "a node or leaf").map(|c| json!(c.is_opaque())))
        }
        "countDeclaredGlobs" => {
            value(from::<Tree>(at(input, 0), "a tree").map(|t| json!(count_declared_globs(&t))))
        }
        "globAnyOf" => value((|| {
            let globs: Vec<String> = from(at(input, 0), "the globs")?;
            let kind: GlobKind = from(at(input, 1), "a kind")?;
            let base: Option<GlobBase> = from(at(input, 2), "a base")?;
            to(glob_site::glob_any_of(&globs, kind, base))
        })()),
        "globNode" => value(from(at(input, 0), "a leaf").and_then(|l| to(glob_site::glob_node(l)))),
        "negateGlobs" => value(
            from::<Tree>(at(input, 0), "a tree").and_then(|t| to(glob_site::negate_globs(&t))),
        ),
        "combineGlobs" => value((|| {
            let op = op_of(at(input, 0))?;
            let inputs: Vec<Option<Tree>> = from(at(input, 1), "the inputs")?;
            to(glob_site::combine_globs(op, inputs))
        })()),
        "viewsFor" => value((|| {
            let universe: eess_kernel::path_universe::PathUniverse =
                from(at(input, 0), "a path universe")?;
            let kind: GlobKind = from(at(input, 1), "a kind")?;
            let repo = at(input, 2)
                .as_bool()
                .ok_or("readsRepoRelative that is not a boolean")?;
            to(eess_kernel::path_universe::views_for(&universe, kind, repo))
        })()),
        "isRecord" => {
            if tagged(at(raw, 0)) {
                Err("a value JSON does not carry plainly (a Set, a Map, an instance)".into())
            } else {
                value(Ok(json!(at(input, 0).is_object())))
            }
        }
        // No JSON value is a function, so `typeof value === 'function'` is false for every one; a
        // function the test wrote is not data and is declined before this.
        "isNullaryCallable" => {
            if tagged(at(raw, 0)) {
                Err("a value JSON does not carry plainly (a Set, a Map, an instance)".into())
            } else {
                value(Ok(json!(false)))
            }
        }
        "isArchRuleError" => value(
            thrown(at(raw, 0), violations).map(|t| json!(config_error::is_arch_rule_error(&t))),
        ),
        "isArchConfigError" => value(
            thrown(at(raw, 0), violations).map(|t| json!(config_error::is_arch_config_error(&t))),
        ),
        "new ArchConfigError" => (|| {
            let subject = at(input, 0)
                .as_str()
                .ok_or("a subject that is not a string")?;
            let message = at(input, 1)
                .as_str()
                .ok_or("a message that is not a string")?;
            if !at(input, 2).is_null() {
                return Err("options (a cause) are not mapped".into());
            }
            let e = ConfigError::new(subject, message);
            Ok(
                json!({ "value": { "name": "ArchConfigError", "message": e.message, "subject": e.subject } }),
            )
        })(),
        "ArchConfigError.toString" => (|| {
            let receiver = case.get("receiver").ok_or("no receiver")?;
            if receiver["new"] != "ArchConfigError" && receiver["function"] != "new ArchConfigError"
            {
                return Err(
                    "an ArchConfigError not made by `new ArchConfigError` is not mapped".into(),
                );
            }
            let made: Vec<Value> = receiver["input"].as_array().cloned().unwrap_or_default();
            let made: Vec<Value> = made.iter().map(crate::plain).collect();
            let subject = at(&made, 0)
                .as_str()
                .ok_or("a subject that is not a string")?;
            let message = at(&made, 1)
                .as_str()
                .ok_or("a message that is not a string")?;
            Ok(json!({ "value": ConfigError::new(subject, message).to_string() }))
        })(),
        "readReportMode" => (|| {
            let extra: Vec<String> = match at(input, 1) {
                Value::Null => Vec::new(),
                v => from(v, "the extra modes")?,
            };
            let extra: Vec<&str> = extra.iter().map(String::as_str).collect();
            Ok(match read_report_mode(&mode_value(raw.first()), &extra) {
                Ok(ReadMode::Mode(m)) => json!({ "value": match m {
                    ReportMode::Throw => "throw",
                    ReportMode::Return => "return",
                    ReportMode::Warn => "warn",
                } }),
                Ok(ReadMode::Extra(i)) => json!({ "value": extra[i] }),
                Err(e) => config_threw(&e),
            })
        })(),
        _ => return None,
    })
}

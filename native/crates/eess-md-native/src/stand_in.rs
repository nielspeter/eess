//! Stand-ins for a rule's hand-written functions, by exact text, as the kernel's
//! `hand_written.rs` stands in for a hand-written `violations`: a native program cannot run a
//! function the rule file wrote, so it stands in for the few texts whose result is known without
//! running anything (finding 0504), and every other text is declined, never judged by a near match.
//!
//!   `() => []`                    a condition that reports nothing
//!   `() => false`                 a predicate that selects nothing
//!   `(x) => x.name`               a plain property read, `name` an identifier
//!   `(r) => ({ name: r.key })`    a selection's `identify`
//!   `(m) => m.groups["n"] === undefined ? undefined : `bug:${m.groups["n"]}``
//!                                 the mention key of eess-md's own tests
//!
//! The text is the recorder's `Function.prototype.toString()`, compared byte for byte.
use serde_json::Value;

pub const EMPTY: &str = "() => []";
pub const NEVER: &str = "() => false";
pub const IDENTIFY_BY_KEY: &str = "(r) => ({ name: r.key })";
pub const BUG_KEY: &str =
    "(m) => m.groups[\"n\"] === undefined ? undefined : `bug:${m.groups[\"n\"]}`";

fn identifier(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
}

/// `(x) => x.name`: the property it reads.
pub fn property_read(source: &str) -> Option<&str> {
    let rest = source.strip_prefix('(')?;
    let (param, rest) = rest.split_once(") => ")?;
    let prop = rest.strip_prefix(param)?.strip_prefix('.')?;
    (identifier(param) && identifier(prop)).then_some(prop)
}

/// A recorded object with functions (`{ opaque, members, data, sources }`): its members' sources,
/// when it holds exactly these members, and its data.
pub fn object<'a>(
    v: &'a Value,
    members: &[&str],
) -> Option<(Vec<&'a str>, &'a serde_json::Map<String, Value>)> {
    if v.get("opaque").and_then(Value::as_str) != Some("object with functions") {
        return None;
    }
    let listed: Vec<&str> = v["members"]
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    if listed.len() != members.len() || !members.iter().all(|m| listed.contains(m)) {
        return None;
    }
    let sources = members
        .iter()
        .map(|m| v["sources"].get(*m).and_then(Value::as_str))
        .collect::<Option<Vec<_>>>()?;
    Some((sources, v.get("data").and_then(Value::as_object)?))
}

/// The data of a predicate or condition object holds only its description.
fn description_only(data: &serde_json::Map<String, Value>) -> Option<String> {
    if data.keys().any(|k| k != "description") {
        return None;
    }
    data.get("description")
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// `satisfy({ description, test: () => false })`
pub fn never_predicate(v: &Value) -> Option<String> {
    let (sources, data) = object(v, &["test"])?;
    (sources[0] == NEVER)
        .then(|| description_only(data))
        .flatten()
}

/// `satisfy({ description, evaluate: () => [] })`
pub fn empty_condition(v: &Value) -> Option<String> {
    let (sources, data) = object(v, &["evaluate"])?;
    (sources[0] == EMPTY)
        .then(|| description_only(data))
        .flatten()
}

/// A recorded function's text: the recorder's (`{ opaque: 'function', source }`) or a host function's
/// (`{ host, as: 'function', source }`, which the host calls back where its text is no stand-in).
pub fn source_of(v: &Value) -> Option<&str> {
    let recorded = v.get("opaque").and_then(Value::as_str) == Some("function");
    let hosted = v.get("as").and_then(Value::as_str) == Some("function");
    if !recorded && !hosted {
        return None;
    }
    v.get("source")?.as_str()
}

/// A recorded function: a plain property read's property.
pub fn property_of(v: &Value) -> Option<&str> {
    property_read(source_of(v)?)
}

/// Whether every function a recorded plan holds is one of the stand-in texts.
pub fn all_known(plan: &Value) -> bool {
    fn known(s: &str) -> bool {
        s == EMPTY
            || s == NEVER
            || s == IDENTIFY_BY_KEY
            || s == BUG_KEY
            || property_read(s).is_some()
    }
    fn walk(v: &Value) -> bool {
        match v {
            Value::Array(a) => a.iter().all(walk),
            Value::Object(o) => {
                let own = match (o.get("opaque"), o.get("sources"), o.get("source")) {
                    (None, _, _) => true,
                    (Some(_), Some(Value::Object(s)), _) => {
                        s.values().all(|x| x.as_str().is_some_and(known))
                    }
                    (Some(_), _, Some(Value::String(s))) => known(s),
                    _ => false,
                };
                own && o.values().all(walk)
            }
            _ => true,
        }
    }
    walk(plan)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn property_reads_are_exact() {
        assert_eq!(property_read("(f) => f.value"), Some("value"));
        assert_eq!(property_read("(d) => d.relPath"), Some("relPath"));
        assert_eq!(property_read("(d) => e.relPath"), None);
        assert_eq!(property_read("(f) => f.value.trim()"), None);
        assert_eq!(property_read("(f) =>  f.value"), None);
        assert_eq!(property_read("f => f.value"), None);
    }
}

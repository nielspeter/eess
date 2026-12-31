//! `crossProject(p).side(name, …).side(name, …)`: two named sets of keys, compared.
//! eess-ts: `builders/correspondence-builder.ts` and `correspondence-findings.ts`.

use std::collections::HashMap;

use serde_json::Value;

use crate::eval::{Finding, Registry, Rule};

/// How a subject becomes a key: `byName()`, `byArg(i)`, `byPropertyNames()`.
pub enum KeyFn {
    Name,
    Arg(usize),
    PropertyNames,
    /// A key function the adopter wrote, over a `calls()` side: the host's (decision record 4340).
    Host(crate::host_view::HostKey),
}

pub enum Source {
    Keys(Vec<String>),
    Selection(Box<Rule>, KeyFn),
    /// A builder class written outside eess-ts (`plan.outside`, [`crate::outside`]): its subjects,
    /// as its `subjects()` gave them, each with the keys the adopter's key function gave it and
    /// where a finding about it stands (`None`: it is no node, and a finding names its key).
    Given(Vec<(Vec<String>, Option<Place>)>),
}

/// Where a finding about a subject stands: `getElementName`, `getElementFile`, `getElementLine`
/// of its node.
#[derive(Clone)]
pub struct Place {
    pub element: String,
    pub file: String,
    pub line: u32,
}

/// `{"outside": {"subjects": [{"keys": [<key>…], "place": {"element", "file", "line"} | null}…]}}`
fn given(value: &Value) -> Result<Source, String> {
    let subjects = value
        .get("subjects")
        .and_then(Value::as_array)
        .ok_or("a side over a builder written outside eess-ts with no subjects")?;
    let mut out = Vec::with_capacity(subjects.len());
    for subject in subjects {
        let keys = subject
            .get("keys")
            .and_then(Value::as_array)
            .ok_or("a subject with no keys")?
            .iter()
            .map(|k| {
                k.as_str()
                    .map(str::to_string)
                    .ok_or("a key that is not text")
            })
            .collect::<Result<Vec<_>, _>>()?;
        let place = match subject.get("place") {
            None | Some(Value::Null) => None,
            Some(p) => Some(Place {
                element: p
                    .get("element")
                    .and_then(Value::as_str)
                    .ok_or("a place with no element")?
                    .to_string(),
                file: p
                    .get("file")
                    .and_then(Value::as_str)
                    .ok_or("a place with no file")?
                    .to_string(),
                line: p
                    .get("line")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .ok_or("a place with no line")?,
            }),
        };
        out.push((keys, place));
    }
    Ok(Source::Given(out))
}

pub struct Cross {
    pub sides: Vec<(String, Source)>,
    pub complete: bool,
    pub no_orphans: bool,
    /// In the order declared: a set's own order is the order its names were first added.
    pub expect_empty: Vec<String>,
    pub distinct_keys: Vec<String>,
}

/// One selected subject, as a finding about it and a key function read it.
pub struct Subject {
    pub element: String,
    pub file: String,
    pub line: u32,
    pub name: String,
    pub args: Vec<String>,
    pub properties: Vec<String>,
    /// How a host's key function answered it: a call's or a function's span, a class's
    /// `host_view::class_key`; `(0, 0)` for other subjects.
    pub at: (u32, u32),
}

fn name(step: &Value) -> &str {
    step.get("name").and_then(Value::as_str).unwrap_or_default()
}
fn args(step: &Value) -> &[Value] {
    step.get("args")
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}
fn steps(value: &Value) -> Option<&Vec<Value>> {
    value.get("chain").and_then(Value::as_array)
}

pub fn parse(
    rule: &mut Rule,
    chain: &[Value],
    project: &Value,
    sidecar: &HashMap<String, usize>,
    registry: &mut Registry,
) -> Result<Cross, String> {
    let mut cross = Cross {
        sides: Vec::new(),
        complete: false,
        no_orphans: false,
        expect_empty: Vec::new(),
        distinct_keys: Vec::new(),
    };
    let add = |list: &mut Vec<String>, value: Option<&Value>| -> Result<(), String> {
        let side = value
            .and_then(Value::as_str)
            .ok_or("a side name was expected")?
            .to_string();
        if !list.contains(&side) {
            list.push(side);
        }
        Ok(())
    };
    for step in chain {
        let a = args(step);
        match name(step) {
            "side" => cross
                .sides
                .push(side(&rule.id, a, project, sidecar, registry)?),
            "should" | "andShould" => {}
            "beComplete" => cross.complete = true,
            "haveNoOrphans" => cross.no_orphans = true,
            "beBijective" => {
                cross.complete = true;
                cross.no_orphans = true;
            }
            "expectEmpty" => add(&mut cross.expect_empty, a.first())?,
            "distinctKeysOn" => add(&mut cross.distinct_keys, a.first())?,
            "because" => rule.because = a.first().and_then(Value::as_str).map(str::to_string),
            "rule" => {
                let text = |key: &str| {
                    a.first()
                        .and_then(|o| o.get(key))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                };
                rule.because = text("because").or(rule.because.take());
                rule.suggestion = text("suggestion");
                rule.docs = text("docs");
                // `.rule({ imperative })`, the instruction `describeRule()` gives (finding 5941).
                rule.imperative = text("imperative");
            }
            "asSeverity" | "excluding" | "expectAllExcluded" => {
                crate::eval::step_for_any_builder(rule, step)?
            }
            other => return Err(format!("`{other}` is not ported for crossProject()")),
        }
    }
    let names: Vec<&str> = cross.sides.iter().map(|(n, _)| n.as_str()).collect();
    rule.sentence = if names.is_empty() {
        "crossProject".to_string()
    } else {
        format!("crossProject [{}]", names.join(" <-> "))
    };
    Ok(cross)
}

/// `side(name, source, key?)`: a side's name and where its keys come from: given as data, from a
/// builder written outside eess-ts, or from a selection of this rule's project keyed by the host's
/// function or by a key function eess-ts has.
fn side(
    rule_id: &str,
    a: &[Value],
    project: &Value,
    sidecar: &HashMap<String, usize>,
    registry: &mut Registry,
) -> Result<(String, Source), String> {
    let side = a
        .first()
        .and_then(Value::as_str)
        .ok_or("side() takes a name")?
        .to_string();
    let source = a.get(1).ok_or("side() takes a source")?;
    let keys = source
        .as_array()
        .or_else(|| source.get("set").and_then(Value::as_array));
    if let Some(keys) = keys {
        let keys = keys
            .iter()
            .map(|k| {
                k.as_str()
                    .map(str::to_string)
                    .ok_or("a key that is not text")
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok((side, Source::Keys(keys)));
    }
    if source.get("opaque").is_some() {
        return Err("a side whose source is not data".to_string());
    }
    if let Some(outside) = source.get("outside") {
        return Ok((side, given(outside)?));
    }
    let selection = steps(source).ok_or("side() takes keys or a selection")?;
    let head = selection.first().map(name).unwrap_or_default();
    if !["classes", "functions", "calls"].contains(&head) {
        return Err(format!("a side over `{head}` is not ported"));
    }
    if selection.first().and_then(|h| args(h).first()) != Some(project) {
        return Err("a side over another project".to_string());
    }
    let key = a
        .get(2)
        .ok_or("a side from a selection takes a key function")?;
    let key = if let Some(id) = key.get("host") {
        let id = id.as_u64().ok_or("a host key without its number")?;
        KeyFn::Host(crate::host_view::HostKey::new(id))
    } else {
        if key.get("opaque").is_some() {
            return Err("a key written as a function".to_string());
        }
        let key_step = steps(key)
            .and_then(|c| c.first())
            .ok_or("a key function was expected")?;
        match (name(key_step), head) {
            ("byName", "classes" | "functions") => KeyFn::Name,
            ("byArg", "calls") => KeyFn::Arg(
                args(key_step)
                    .first()
                    .and_then(Value::as_u64)
                    .ok_or("byArg() takes an index")? as usize,
            ),
            ("byPropertyNames", "classes") => KeyFn::PropertyNames,
            (other, _) => return Err(format!("key `{other}` is not ported for {head}()")),
        }
    };
    // The selection is read as a rule of its own that asserts absence: its subjects are what it
    // would report.
    let mut selecting = selection.clone();
    selecting.push(serde_json::json!({ "name": "should", "args": [] }));
    selecting.push(serde_json::json!({ "name": "notExist", "args": [] }));
    let selected = crate::eval::rule_of(
        rule_id,
        &serde_json::json!({ "chain": selecting }),
        sidecar,
        registry,
    )?;
    Ok((side, Source::Selection(Box::new(selected), key)))
}

fn unquote(text: &str) -> String {
    let first = text.chars().next();
    if matches!(first, Some('"' | '\'' | '`'))
        && text.chars().count() >= 2
        && text.ends_with(first.unwrap_or_default())
    {
        return text[1..text.len() - 1].to_string();
    }
    text.to_string()
}

type Keyed = Vec<(String, Vec<Subject>)>;

fn keyed(source: &Source, subjects: &mut dyn FnMut(&Rule) -> Vec<Subject>) -> Keyed {
    let mut out: Keyed = Vec::new();
    match source {
        Source::Keys(keys) => {
            for key in keys {
                if !out.iter().any(|(k, _)| k == key) {
                    out.push((key.clone(), Vec::new()));
                }
            }
        }
        Source::Given(given) => {
            for (keys, place) in given {
                for key in keys {
                    // `keyViolations`: a subject that is no node is named by its key.
                    let subject = Subject {
                        element: place
                            .as_ref()
                            .map_or_else(|| key.clone(), |p| p.element.clone()),
                        file: place.as_ref().map_or_else(String::new, |p| p.file.clone()),
                        line: place.as_ref().map_or(0, |p| p.line),
                        name: String::new(),
                        args: Vec::new(),
                        properties: Vec::new(),
                        at: (0, 0),
                    };
                    match out.iter_mut().find(|(k, _)| k == key) {
                        Some((_, bucket)) => bucket.push(subject),
                        None => out.push((key.clone(), vec![subject])),
                    }
                }
            }
        }
        Source::Selection(rule, key) => {
            for subject in subjects(rule) {
                let keys: Vec<String> = match key {
                    KeyFn::Name => vec![subject.name.clone()],
                    KeyFn::Arg(index) => vec![
                        subject
                            .args
                            .get(*index)
                            .map_or_else(|| "<no-arg>".to_string(), |text| unquote(text)),
                    ],
                    KeyFn::PropertyNames => subject.properties.clone(),
                    KeyFn::Host(host) => host.keys(&subject.file, subject.at),
                };
                let count = keys.len();
                let mut subject = Some(subject);
                for (i, key) in keys.into_iter().enumerate() {
                    // One subject under several keys stands in each bucket.
                    let one = if i + 1 == count {
                        subject.take()
                    } else {
                        subject.as_ref().map(|s| Subject {
                            element: s.element.clone(),
                            file: s.file.clone(),
                            line: s.line,
                            name: s.name.clone(),
                            args: s.args.clone(),
                            properties: s.properties.clone(),
                            at: s.at,
                        })
                    };
                    let Some(one) = one else { continue };
                    match out.iter_mut().find(|(k, _)| *k == key) {
                        Some((_, bucket)) => bucket.push(one),
                        None => out.push((key, vec![one])),
                    }
                }
            }
        }
    }
    out
}

/// The rule's findings and how many keys it examined. `None`: the rule asserts nothing (the gate's finding is the caller's).
pub fn asserts_nothing(cross: &Cross) -> Option<String> {
    (cross.sides.len() != 2 || (!cross.complete && !cross.no_orphans)).then(|| advice(cross))
}

/// `CrossProjectBuilder.assertionAdvice()`: the class's text, whether or not the rule asserts.
pub fn advice(cross: &Cross) -> String {
    if cross.sides.len() != 2 {
        return format!(
            "this crossProject has {} side(s) and needs exactly two, so it compares nothing. Add the missing .side(name, ...) call.",
            cross.sides.len()
        );
    }
    "this crossProject asserts nothing: call .beComplete(), .haveNoOrphans(), or .beBijective()."
        .to_string()
}

/// How a crossProject rule's findings are written: under its sentence, `crossProject [a <-> b]`.
struct Writer<'r> {
    rule: &'r Rule,
    sentence: String,
}

impl Writer<'_> {
    /// A finding about `element`; `own`: a remedy of its own, which makes it about the rule itself.
    fn finding(
        &self,
        element: &str,
        file: &str,
        line: u32,
        message: String,
        own: Option<String>,
    ) -> Finding {
        let rule = self.rule;
        let about_the_rule = own.is_some();
        Finding {
            rule: self.sentence.clone(),
            rule_id: rule.id.clone(),
            severity: "error",
            element: element.to_string(),
            file: file.to_string(),
            line,
            kind: if about_the_rule {
                "configuration"
            } else {
                "violation"
            },
            message,
            because: rule.because.clone(),
            suggestion: own.or_else(|| rule.suggestion.clone()),
            docs: if about_the_rule {
                None
            } else {
                rule.docs.clone()
            },
            code_frame: None,
            measured: None,
            related_files: None,
            identity: None,
            framed: false,
            keys: Some(if about_the_rule {
                crate::shapes::SLICE_META
            } else {
                crate::shapes::NO_FRAME
            }),
        }
    }

    /// A finding about each subject a side gives `key` (or about the key, where none stands for it).
    fn key_findings(&self, keyed: &Keyed, key: &str, message: &str, found: &mut Vec<Finding>) {
        let subjects = keyed
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, s)| s.as_slice())
            .unwrap_or(&[]);
        if subjects.is_empty() {
            found.push(self.finding(key, "", 0, message.to_string(), None));
        } else {
            for subject in subjects {
                found.push(self.finding(
                    &subject.element,
                    &subject.file,
                    subject.line,
                    message.to_string(),
                    None,
                ));
            }
        }
    }
}

/// The crossProject's findings over its two sides' subjects (`subjects`), and how many subjects it
/// examined. A rule of other than two sides is said by [`asserts_nothing`] before it is judged.
pub fn judge(
    rule: &Rule,
    cross: &Cross,
    subjects: &mut dyn FnMut(&Rule) -> Vec<Subject>,
) -> (Vec<Finding>, [usize; 2]) {
    let [side_a, side_b] = cross.sides.as_slice() else {
        return (Vec::new(), [0, 0]);
    };
    let writer = Writer {
        rule,
        sentence: format!("crossProject [{} <-> {}]", side_a.0, side_b.0),
    };
    let unbound = unbound(&writer, cross, &side_a.0, &side_b.0);
    if !unbound.is_empty() {
        return (unbound, [0, 0]);
    }
    let a = keyed(&side_a.1, subjects);
    let b = keyed(&side_b.1, subjects);
    let examined = [a.len(), b.len()];
    let (mut empty, mut false_declarations) = (Vec::new(), Vec::new());
    for ((side, _), is_empty) in [(side_a, a.is_empty()), (side_b, b.is_empty())] {
        let declared_empty = cross.expect_empty.contains(side);
        if is_empty && !declared_empty {
            empty.push(writer.finding(
                side,
                "",
                0,
                format!("crossProject side '{side}' matched 0 subjects — a pairing over an empty side certifies nothing. Fix the selector, or call .expectEmpty('{side}') if an empty side is valid here."),
                Some(format!("Fix the '{side}' selector so it matches at least one subject, or call .expectEmpty('{side}') if an empty side is the point — that asserts it, and fails the day the side fills up.")),
            ));
        }
        if !is_empty && declared_empty {
            false_declarations.push(writer.finding(
                side,
                "",
                0,
                format!("crossProject side '{side}' was declared empty with .expectEmpty('{side}'), and now matches subjects — so the declaration no longer describes this rule."),
                Some(format!("Remove .expectEmpty('{side}') so the side is compared like any other, or narrow the '{side}' selector if it was meant to stay empty.")),
            ));
        }
    }
    if !empty.is_empty() {
        empty.append(&mut false_declarations);
        return (empty, examined);
    }
    let mut found = false_declarations;
    let has = |keyed: &Keyed, key: &str| keyed.iter().any(|(k, _)| k == key);
    if cross.complete {
        for (key, _) in a.iter().filter(|(k, _)| !has(&b, k)) {
            let message = format!("{} \"{key}\" has no matching {}", side_a.0, side_b.0);
            writer.key_findings(&a, key, &message, &mut found);
        }
    }
    if cross.no_orphans {
        for (key, _) in b.iter().filter(|(k, _)| !has(&a, k)) {
            let message = format!("{} \"{key}\" has no matching {}", side_b.0, side_a.0);
            writer.key_findings(&b, key, &message, &mut found);
        }
    }
    for (side, keyed) in [(&side_a.0, &a), (&side_b.0, &b)] {
        if !cross.distinct_keys.contains(side) {
            continue;
        }
        for (key, subjects) in keyed.iter().filter(|(_, s)| s.len() > 1) {
            let message = format!(
                "{side} maps {} distinct subjects to the key \"{key}\" — over-normalization can mask a real mismatch",
                subjects.len()
            );
            writer.key_findings(keyed, key, &message, &mut found);
        }
    }
    (found, examined)
}

/// A declaration about a side the rule does not have binds to nothing: a finding about each, once.
fn unbound(writer: &Writer, cross: &Cross, a: &str, b: &str) -> Vec<Finding> {
    let mut declared: Vec<&String> = Vec::new();
    for side in cross.expect_empty.iter().chain(&cross.distinct_keys) {
        if !declared.contains(&side) {
            declared.push(side);
        }
    }
    let known = format!("'{a}' and '{b}'");
    declared
        .iter()
        .filter(|n| !cross.sides.iter().any(|(side, _)| side == **n))
        .map(|side| {
            writer.finding(
                side,
                "",
                0,
                format!("this rule declares something about a side named '{side}', but its sides are {known} — so the declaration binds to nothing and asserts nothing."),
                Some(format!("Correct the side name to one of {known}, or remove the declaration.")),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A side over a builder written outside eess-ts: keyed by what the host's key function gave
    /// each subject, a finding about one standing where its node does, or named by its key.
    #[test]
    fn a_side_over_a_builder_written_outside_is_keyed_by_what_the_host_gave() {
        let project = json!({ "chain": [{ "name": "project", "from": "@nielspeter/eess-ts", "args": ["tsconfig.json"] }] });
        let outside = json!({ "outside": { "subjects": [
            { "keys": ["UserService"], "place": null },
            { "keys": ["OrderService", "Orders"], "place": { "element": "OrderService", "file": "/p/src/o.ts", "line": 3 } },
        ] } });
        let plan = json!({ "chain": [
            { "name": "crossProject", "from": "@nielspeter/eess-ts", "args": [project] },
            { "name": "side", "args": ["services", outside, { "host": 0, "description": "" }] },
            { "name": "side", "args": ["registry", ["UserService", "Ghost"]] },
            { "name": "should", "args": [] },
            { "name": "beBijective", "args": [] },
        ] });
        let mut registry = Registry::new(0);
        let rule = crate::eval::rule_of("x", &plan, &HashMap::new(), &mut registry).unwrap();
        let cross = rule.cross.as_ref().unwrap();
        let (found, held) = judge(&rule, cross, &mut |_| Vec::new());
        assert_eq!(held, [3, 2]);
        let said: Vec<(&str, &str, u32, &str)> = found
            .iter()
            .map(|f| {
                (
                    f.element.as_str(),
                    f.file.as_str(),
                    f.line,
                    f.message.as_str(),
                )
            })
            .collect();
        assert_eq!(
            said,
            vec![
                (
                    "OrderService",
                    "/p/src/o.ts",
                    3,
                    "services \"OrderService\" has no matching registry"
                ),
                (
                    "OrderService",
                    "/p/src/o.ts",
                    3,
                    "services \"Orders\" has no matching registry"
                ),
                (
                    "Ghost",
                    "",
                    0,
                    "registry \"Ghost\" has no matching services"
                ),
            ]
        );
    }
}

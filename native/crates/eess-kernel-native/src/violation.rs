//! `violation.ts`: the one shape every finding has, and what is derived from it.
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Error,
    Warn,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warn => "warn",
        }
    }
}

/// `ArchViolation`. A field JavaScript leaves `undefined` is `None` (or `false`) here.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Violation {
    /// The rule as a sentence.
    pub rule: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<String>,
    pub element: String,
    /// `""` for a finding about the rule itself.
    pub file: String,
    pub line: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub related_files: Option<Vec<String>>,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub identity: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured_unit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub because: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code_frame: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub docs: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub severity: Option<Severity>,
    /// A configuration finding: it reports that the rule enforces nothing, and no filter removes it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub bypass_filters: bool,
    /// The last line of what the finding at `line` is about, where a waiver above any line up to it waives it: the `def` of a
    /// function whose finding is at its first decorator (bug 0859). 0: `line` alone. Read where the finding is made, never
    /// serialised.
    #[serde(skip)]
    pub to_line: u32,
    /// The keys of the host's object for this finding, in order, as the JavaScript constructor that
    /// made it writes them (finding 4496); `None`: `createViolation`'s, the form the host has always
    /// built. How the object is written, not what the finding says: never serialised; what the
    /// filters stamp on later is written after these keys ([`host_object`]).
    #[serde(skip)]
    pub keys: Option<Vec<&'static str>>,
    /// Its `element`, `file`, `line` and `message` as the host's object holds them, where one is
    /// not of the kind this finding holds it as (a hand-written predicate's cause: findings 5711,
    /// 5735): what a report writes of each. Never serialised.
    #[serde(skip)]
    pub written: Option<std::sync::Arc<Written>>,
    /// The deterministic fix the finding carries (`ArchViolation.fix`, plan 0066), as the host
    /// handed it to a command that applies fixes (`check --fix`). Never serialised.
    #[serde(skip)]
    pub fix: Option<crate::apply_fixes::Fix>,
}

/// What JavaScript throws writing a member (`${symbol}`, `JSON.stringify` of a bigint).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thrown {
    pub name: String,
    pub message: String,
}

impl std::fmt::Display for Thrown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.name, self.message)
    }
}

/// A member of a finding as the host wrote it: as a report's text writes it (`${v.element}`,
/// `String(v.line)`), and as `JSON.stringify` writes it (`None`: left out, as it leaves out
/// `undefined`, a function and a symbol), or what each throws. `held`: a member the host holds (an
/// object, a function, a symbol, a bigint), which it writes each time a report reads it
/// ([`MemberWriter`], finding 5758); `text` and `json` are then not read.
#[derive(Clone, Debug, PartialEq)]
pub struct WrittenMember {
    pub text: Result<String, Thrown>,
    pub json: Result<Option<Value>, Thrown>,
    pub held: Option<u64>,
    /// For a `file` the host holds: what the waiver scan's lookup of it throws (`isAbsolute` of an
    /// object, finding 5850), thrown where the scan reads that file.
    pub lookup: Option<Thrown>,
    /// For a `file` the host holds where no source-text registry exists: the waiver scan reads it
    /// from the disk (`fs.readFileSync`), which the host makes there (finding 5864).
    pub disk: bool,
    /// For a `file` the host holds that is falsy (`0n`): the terminal format's `v.file ?` reads it
    /// as no location, where `v.file === ''` does not (finding 5874).
    pub falsy: bool,
    /// For a `file` the host holds under a source-text registry that cannot be read: the scan's
    /// refusal, whose cause writes the file there (finding 5874).
    pub refused: Option<Unreadable>,
}

/// What `sourceLookup()(file)` answers for any file under a registry that cannot be read: its
/// cause around `'${file}'`, and its remedy (finding 5874).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    pub before: String,
    pub after: String,
    pub remedy: String,
}

impl Default for WrittenMember {
    /// A member the host holds at no place yet: written as nothing, read from nowhere.
    fn default() -> Self {
        Self {
            text: Ok(String::new()),
            json: Ok(None),
            held: None,
            lookup: None,
            disk: false,
            falsy: false,
            refused: None,
        }
    }
}

/// The members of a finding the host wrote as other kinds ([`Violation::written`]), by name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    pub members: Vec<(&'static str, WrittenMember)>,
}

impl Written {
    /// The member `key`, where the host wrote it as another kind.
    pub fn member(&self, key: &str) -> Option<&WrittenMember> {
        self.members.iter().find(|(k, _)| *k == key).map(|(_, m)| m)
    }
}

/// How a report reads a member the host holds (finding 5758): as a template literal does (`${v}`,
/// and a `RegExp`'s `test(v)`), as `String(v)` does, or as `+` with text does (`v + '…'`, which asks
/// `valueOf` first); a `file` as `path.relative(cwd, v.file)` reads it, or as the waiver scan reads
/// it from the disk (`fs.readFileSync(v.file, 'utf-8')`, what it throws discarded: findings 5863,
/// 5864); a message as GitHub's `${escapeGitHub(v.message)}` writes it, its own `replace` called
/// (finding 5863).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Writing {
    Template,
    String,
    Concat,
    Relative,
    Read,
    GitHub,
}

impl Writing {
    /// The host's name for it.
    pub fn name(self) -> &'static str {
        match self {
            Writing::Template => "text",
            Writing::String => "string",
            Writing::Concat => "concat",
            Writing::Relative => "relative",
            Writing::Read => "read",
            Writing::GitHub => "github",
        }
    }
}

/// The host that holds a finding's members a report reads, asked each time one is read, as stock's
/// formats read the caller's own value there (finding 5758): what it writes, or what JavaScript
/// threw writing it.
pub trait MemberWriter {
    /// What `how` writes of the member the host holds at `held`.
    fn text(&self, held: u64, how: Writing) -> Result<String, Thrown>;
    /// What `JSON.stringify` writes of it as the member `key` of an object (`toJSON(key)`); `None`:
    /// left out.
    fn json(&self, held: u64, key: &str) -> Result<Option<Value>, Thrown>;
    /// The writes the run made so far (`(stream, text)`, in order), handed over before a report
    /// that reads a member the host holds: the host makes them before it writes one, as stock's
    /// writes come before its report reads the member (finding 5759).
    fn before(&self, writes: &[(&'static str, &str)]);
    /// The waiver scan's `fs.readFileSync(v, 'utf-8')` of a `file` the host holds (finding 5864):
    /// the text it read, or `None` where what it threw is discarded (finding 5874).
    fn read(&self, held: u64) -> Result<Option<String>, Thrown> {
        self.text(held, Writing::Read).map(|_| None)
    }
    /// A block waiver's `violationLine >= comment.line && violationLine <= comment.endLine` of a
    /// `line` the host holds, as JavaScript compares it (its `valueOf`, finding 5873).
    fn within(&self, _held: u64, _from: u32, _to: u32) -> Result<bool, Thrown> {
        Err(unheld())
    }
    /// Keeps the `file` the host holds at `held` as the run's kept file `kept`, a waiver having
    /// applied to it: stock's `recordCommentSuppression(ruleId, v.file)` keeps the caller's value
    /// for the rest of the run (finding 5887).
    fn keep(&self, _held: u64, _kept: u64) -> Result<(), Thrown> {
        Err(unheld())
    }
    /// What `how` writes of the run's kept file `kept` ([`MemberWriter::keep`]), in a later report.
    fn kept_text(&self, _kept: u64, _how: Writing) -> Result<String, Thrown> {
        Err(unheld())
    }
    /// What `JSON.stringify` writes of the run's kept file `kept` as the member `key` of an object;
    /// `None`: left out.
    fn kept_json(&self, _kept: u64, _key: &str) -> Result<Option<Value>, Thrown> {
        Err(unheld())
    }
    /// The rule's `describe()`, the caller's `describeRule().rule`, called on the host where the
    /// filters read it (finding 6202), after the writes made `before` it; `None` where the host does
    /// not describe the rule (the context's sentence stands), else its answer (`None` inside: it has
    /// none) or what it threw.
    fn describe(&self, _before: &[(&'static str, &str)]) -> Option<Result<Option<String>, Thrown>> {
        None
    }
}

/// Whether any of `violations` holds a member the host writes ([`MemberWriter`]).
pub fn holds_written(violations: &[Violation]) -> bool {
    violations.iter().any(|v| {
        v.written
            .as_ref()
            .is_some_and(|w| w.members.iter().any(|(_, m)| m.held.is_some()))
    })
}

/// What a report throws reading a member the host holds with no host to ask.
pub fn unheld() -> Thrown {
    Thrown {
        name: "Error".into(),
        message: "eess-native: a finding's member the host holds, and no host to write it".into(),
    }
}

impl Violation {
    /// The text a report writes for the member `key` (`element`, `file`, `line`, `message`) where
    /// the host wrote it as another kind ([`Violation::written`]); `None`: this finding's own.
    pub fn written_text(&self, key: &str) -> Option<&str> {
        self.written
            .as_ref()?
            .member(key)?
            .text
            .as_ref()
            .ok()
            .map(String::as_str)
    }

    /// The text `how` writes of the member `key` where the host wrote it as another kind, a member
    /// it holds written by `writer` there and then (finding 5758); `None`: this finding's own.
    pub fn member_text(
        &self,
        key: &str,
        how: Writing,
        writer: Option<&dyn MemberWriter>,
    ) -> Option<Result<String, Thrown>> {
        let member = self.written.as_ref()?.member(key)?;
        Some(match (member.held, writer) {
            (Some(held), Some(w)) => w.text(held, how),
            (Some(_), None) => Err(unheld()),
            (None, _) => member.text.clone(),
        })
    }

    /// The text a report writes for `key`: [`Violation::member_text`], else `own`.
    pub fn text_of(
        &self,
        key: &str,
        own: &str,
        how: Writing,
        writer: Option<&dyn MemberWriter>,
    ) -> Result<String, Thrown> {
        self.member_text(key, how, writer)
            .unwrap_or_else(|| Ok(own.to_string()))
    }

    /// What `JSON.stringify` writes of the member `key` where the host wrote it as another kind
    /// (`None` inside: left out); `None`: this finding's own.
    pub fn member_json(
        &self,
        key: &str,
        writer: Option<&dyn MemberWriter>,
    ) -> Option<Result<Option<Value>, Thrown>> {
        let member = self.written.as_ref()?.member(key)?;
        Some(match (member.held, writer) {
            (Some(held), Some(w)) => w.json(held, key),
            (Some(_), None) => Err(unheld()),
            (None, _) => member.json.clone(),
        })
    }

    /// The place of the member `key` where the host holds it (finding 5758).
    pub fn held(&self, key: &str) -> Option<u64> {
        self.written.as_ref()?.member(key)?.held
    }

    /// `v.file === ''`: no location. A `file` the host holds is never `''` (findings 5863, 5864).
    pub fn has_no_file(&self) -> bool {
        self.file.is_empty() && self.held("file").is_none()
    }

    /// `!v.file`, as the terminal format reads it (`v.file ? … : …`): a `file` the host holds is a
    /// location unless it is falsy (`0n`, finding 5874).
    pub fn file_is_falsy(&self) -> bool {
        self.file.is_empty()
            && self
                .written
                .as_ref()
                .and_then(|w| w.member("file"))
                .is_none_or(|m| m.held.is_none() || m.falsy)
    }

    /// What the waiver scan's lookup of this finding's `file` throws, where the host holds the file
    /// (finding 5850); `None` for a file of the finding's own, or one whose lookup throws nothing.
    pub fn file_lookup_throws(&self) -> Option<&Thrown> {
        self.written.as_ref()?.member("file")?.lookup.as_ref()
    }

    /// `String(v.line)`, as the host's object holds it.
    pub fn line_text(&self) -> String {
        self.written_text("line")
            .map_or_else(|| self.line.to_string(), str::to_string)
    }

    /// `v.severity ?? 'error'`
    pub fn severity_or_error(&self) -> Severity {
        self.severity.unwrap_or(Severity::Error)
    }
    pub fn is_error(&self) -> bool {
        self.severity_or_error() == Severity::Error
    }
}

/// `createViolation`'s keys (`packages/ts/src/core/violation.ts`), each written whatever its value:
/// the form of a finding whose constructor is not named ([`Violation::keys`] `None`).
const CREATED: [&str; 10] = [
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "message",
    "because",
    "suggestion",
    "docs",
    "codeFrame",
];

/// The member `key` of the host's object, `null` for one the finding has no value for.
fn member(v: &Violation, key: &str) -> Value {
    let text = |s: &Option<String>| s.as_deref().map_or(Value::Null, Value::from);
    match key {
        "rule" => Value::from(v.rule.as_str()),
        "ruleId" => text(&v.rule_id),
        "element" => Value::from(v.element.as_str()),
        "file" => Value::from(v.file.as_str()),
        "line" => Value::from(v.line),
        "relatedFiles" => v
            .related_files
            .as_ref()
            .map_or(Value::Null, |f| Value::from(f.clone())),
        "message" => Value::from(v.message.as_str()),
        "identity" => text(&v.identity),
        "measured" => v.measured.map_or(Value::Null, Value::from),
        "measuredUnit" => text(&v.measured_unit),
        "because" => text(&v.because),
        "codeFrame" => text(&v.code_frame),
        "suggestion" => text(&v.suggestion),
        "docs" => text(&v.docs),
        "severity" => v.severity.map_or(Value::Null, |s| Value::from(s.as_str())),
        "bypassFilters" => Value::from(v.bypass_filters),
        _ => Value::Null,
    }
}

/// The keys a constructor writes, in its order, for this finding: `shape` names them, a key ending in
/// `?` only when the finding has a value for it (a spread like `...(x ? { identity: x } : {})`).
pub fn written_keys(shape: &'static [&'static str], v: &Violation) -> Vec<&'static str> {
    shape
        .iter()
        .filter_map(|key| match key.strip_suffix('?') {
            Some(key) => (!member(v, key).is_null()).then_some(key),
            None => Some(*key),
        })
        .collect()
}

/// A key a later step writes (`{ ...v, key }`, or `v.key = …` on a key the object lacks): after the
/// keys the object has. Nothing changes for a finding in `createViolation`'s form, which has them.
pub fn add_key(v: &mut Violation, key: &'static str) {
    if let Some(keys) = v.keys.as_mut()
        && !keys.contains(&key)
    {
        keys.push(key);
    }
}

/// The finding as the host's `ArchViolation` object (finding 4496): exactly its keys, in its
/// constructor's order, `null` for a key written as `undefined`. Then what was set after the
/// constructor, in the order eess sets it: `applyFilters`'s stamp (`ruleId`, `because`,
/// `suggestion`, `docs`), a member the constructor did not write, `stampSeverity`'s `severity`
/// (`{ ...v, severity }`) and `bypassFilters`. A finding whose constructor is not named takes
/// `createViolation`'s keys, the form the host has always built.
pub fn host_object(v: &Violation) -> Value {
    let keys: &[&str] = v.keys.as_deref().unwrap_or(&CREATED);
    let mut out = Map::new();
    for key in keys {
        out.insert((*key).to_string(), member(v, key));
    }
    // A member with a value the keys do not name (none, when every step that writes one says so):
    // written, so nothing the finding holds is lost, in the order `createViolation`'s form has it.
    let later = [
        "ruleId",
        "because",
        "suggestion",
        "docs",
        "codeFrame",
        "relatedFiles",
        "identity",
        "measured",
        "measuredUnit",
        "severity",
    ];
    for key in later {
        if !out.contains_key(key) && !member(v, key).is_null() {
            out.insert(key.to_string(), member(v, key));
        }
    }
    if v.bypass_filters && !out.contains_key("bypassFilters") {
        out.insert("bypassFilters".to_string(), Value::Bool(true));
    }
    Value::Object(out)
}

/// A finding as an answer hands it to the host: its object ([`host_object`]) with `keys`, the order
/// to write its members in (finding 4496). A host writes exactly the keys `keys` names, `null` as
/// `undefined`.
pub fn host_answer(v: &Violation) -> Value {
    with_keys(host_object(v))
}

/// `object` with `keys`, its own keys in order: how a host writes it.
pub fn with_keys(object: Value) -> Value {
    match object {
        Value::Object(mut map) => {
            let keys: Vec<Value> = map.keys().map(|k| Value::from(k.as_str())).collect();
            map.insert("keys".to_string(), Value::Array(keys));
            Value::Object(map)
        }
        other => other,
    }
}

/// `severityFor`: a configuration finding is an error whatever the rule's severity.
pub fn severity_for(violation: &Violation, fallback: Severity) -> Severity {
    if violation.bypass_filters {
        Severity::Error
    } else {
        fallback
    }
}

/// `stampSeverity` (each dialect's `execute-rule.ts`): `{ ...v, severity }`.
pub fn stamp_severity(violations: &mut [Violation], severity: Severity) {
    for v in violations {
        v.severity = Some(severity_for(v, v.severity.unwrap_or(severity)));
        add_key(v, "severity");
    }
}

/// `remedyRepeatsMessage`
pub fn remedy_repeats_message(violation: &Violation) -> bool {
    violation.suggestion.as_deref() == Some(violation.message.as_str())
}

/// `subjectOf`
pub fn subject_of(violation: &Violation) -> String {
    violation
        .identity
        .clone()
        .unwrap_or_else(|| format!("{}::{}", violation.element, violation.message))
}

fn group_key(violation: &Violation) -> String {
    format!("{}::{}", violation.rule, subject_of(violation))
}

/// One entry per subject two findings of one rule share (`identityCollisions`).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Collision {
    pub rule: String,
    pub subject: String,
    pub findings: usize,
}

/// `disambiguateIdentities`: the second and later findings on one subject get `#n` identities, so
/// a baseline can tell them apart.
pub fn disambiguate_identities(
    violations: Vec<Violation>,
    collisions: &mut Vec<Collision>,
) -> Vec<Violation> {
    let mut order: Vec<String> = Vec::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for v in &violations {
        let key = group_key(v);
        match counts.get_mut(&key) {
            Some(n) => *n += 1,
            None => {
                counts.insert(key.clone(), 1);
                order.push(key);
            }
        }
    }
    if counts.values().all(|n| *n < 2) {
        return violations;
    }
    for key in &order {
        let count = counts[key];
        if count > 1 {
            let split = key.find("::").unwrap_or(0);
            collisions.push(Collision {
                rule: key[..split].to_string(),
                subject: key[split + 2..].to_string(),
                findings: count,
            });
        }
    }
    let mut taken: HashSet<String> = order.iter().cloned().collect();
    let mut seen: HashMap<String, usize> = HashMap::new();
    violations
        .into_iter()
        .map(|mut v| {
            let key = group_key(&v);
            if counts[&key] < 2 {
                return v;
            }
            let occurrence = seen.entry(key).or_insert(0);
            *occurrence += 1;
            if *occurrence == 1 {
                return v;
            }
            let subject = subject_of(&v);
            let mut suffix = *occurrence - 1;
            let mut candidate = format!("{subject}#{suffix}");
            while taken.contains(&format!("{}::{candidate}", v.rule)) {
                suffix += 1;
                candidate = format!("{subject}#{suffix}");
            }
            taken.insert(format!("{}::{candidate}", v.rule));
            v.identity = Some(candidate);
            add_key(&mut v, "identity");
            v
        })
        .collect()
}

/// The `ArchViolation` members a host's object may hold, as the keys a finding is written with.
const MEMBERS: [&str; 16] = [
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "relatedFiles",
    "message",
    "identity",
    "measured",
    "measuredUnit",
    "because",
    "codeFrame",
    "suggestion",
    "docs",
    "severity",
    "bypassFilters",
];

/// A finding a host's own condition returned (a function the adopter wrote, called back across the
/// seam, ADR-025 clause 6), written with exactly the keys the host's object had, in its order
/// (`keys`; absent, the object's own keys): the object the host made, which a test runner prints
/// (finding 4501). A key that is not an `ArchViolation` member is not carried.
pub fn from_host(object: &Value, keys: Option<&Value>) -> Result<Violation, String> {
    // Read where it lies, not copied first (finding 6184).
    let mut v = Violation::deserialize(object)
        .map_err(|e| format!("a finding the host returned is not one: {e}"))?;
    let names: Vec<String> = match keys.and_then(Value::as_array) {
        Some(keys) => keys
            .iter()
            .filter_map(|k| k.as_str().map(str::to_string))
            .collect(),
        None => object
            .as_object()
            .map(|o| o.keys().cloned().collect())
            .unwrap_or_default(),
    };
    v.keys = Some(member_keys(names.iter().map(String::as_str)));
    Ok(v)
}

/// The `ArchViolation` members among `names`, in their order: the keys a host's finding is written
/// with ([`from_host`]).
pub fn member_keys<'n>(names: impl Iterator<Item = &'n str>) -> Vec<&'static str> {
    names
        .filter_map(|n| MEMBERS.iter().find(|m| **m == n).copied())
        .collect()
}

/// `UNSUPPRESSABLE` (`unsuppressable.ts`)
pub const UNSUPPRESSABLE: &str = "This finding cannot be suppressed: not by .warn(), .asSeverity('warn'), .excluding(), a `// eess-exclude` comment, a baseline, or diff-aware mode. A preset's overrides: { id: 'off' } does remove it, by deleting the rule entirely — that is not a suppression, it is a permanent decision that never expires.";

/// `DECLARE_INSTEAD`
pub const DECLARE_INSTEAD: &str = "If the rule genuinely has nothing to check, declare that instead — a declaration is an assertion that expires, where deleting the rule is not.";

/// A finding as the host's object, written as `tests/eess_pool/record.mjs` writes eess's: each
/// `[key, value]` in order.
#[cfg(test)]
pub(crate) fn host_entries(v: &Violation) -> Value {
    match host_object(v) {
        Value::Object(map) => map
            .into_iter()
            .map(|(k, x)| Value::from(vec![Value::from(k), x]))
            .collect(),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// eess's `disambiguateIdentities` (`tests/eess_pool/record.mjs`), each finding given as the
    /// host's object with its keys: each finding it answers as the host's object (every member a
    /// finding may carry among them) and the collisions recorded, for
    /// subjects found once, twice and three times, a suffix already taken, and rules and
    /// identities holding `::`.
    #[test]
    fn identities_are_disambiguated_as_eess_does() {
        let doc: Value =
            serde_json::from_str(include_str!("../tests/eess_pool/violation.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        for case in doc["disambiguated"].as_array().unwrap() {
            let set: Vec<Violation> = case["given"]
                .as_array()
                .unwrap()
                .iter()
                .map(|g| from_host(&g["object"], Some(&g["keys"])).unwrap())
                .collect();
            let mut collisions = Vec::new();
            let out: Vec<Value> = disambiguate_identities(set, &mut collisions)
                .iter()
                .map(host_entries)
                .collect();
            assert_eq!(Value::from(out), case["out"], "{case}");
            let collisions: Vec<Value> = collisions
                .iter()
                .map(|c| serde_json::json!({ "rule": c.rule, "subject": c.subject, "findings": c.findings }))
                .collect();
            assert_eq!(Value::from(collisions), case["collisions"], "{case}");
        }
    }

    fn keys_of(v: &Value) -> Vec<&str> {
        v.as_object()
            .map(|o| o.keys().map(String::as_str).collect())
            .unwrap_or_default()
    }

    /// A finding whose constructor is not named is written in `createViolation`'s form, every key
    /// whatever its value, then what it has beyond them (finding 4496).
    #[test]
    fn a_finding_without_keys_is_written_as_create_violation_writes_it() {
        let v = Violation {
            rule: "r".into(),
            identity: Some("i".into()),
            severity: Some(Severity::Error),
            ..Violation::default()
        };
        assert_eq!(
            keys_of(&host_object(&v)),
            [
                "rule",
                "ruleId",
                "element",
                "file",
                "line",
                "message",
                "because",
                "suggestion",
                "docs",
                "codeFrame",
                "identity",
                "severity"
            ]
        );
    }

    /// A named constructor's keys, in its order, `?` only with a value; what a stamp adds after them.
    #[test]
    fn a_shaped_finding_keeps_its_constructors_keys_and_what_was_added_after() {
        let mut v = Violation {
            rule: "r".into(),
            because: None,
            ..Violation::default()
        };
        v.keys = Some(written_keys(
            &[
                "rule",
                "element",
                "file",
                "line",
                "message",
                "because",
                "identity?",
            ],
            &v,
        ));
        add_key(&mut v, "ruleId");
        add_key(&mut v, "because");
        stamp_severity(std::slice::from_mut(&mut v), Severity::Warn);
        let host = host_object(&v);
        assert_eq!(
            keys_of(&host),
            [
                "rule", "element", "file", "line", "message", "because", "ruleId", "severity"
            ]
        );
        assert!(host["because"].is_null());
        assert_eq!(
            keys_of(&host_answer(&v)).last().copied(),
            Some("keys"),
            "the answer names the order"
        );
    }
}

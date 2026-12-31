//! `collect-result.ts` and `source-empty.ts`: the receipt (ADR-014). A verdict is its violations
//! and the evidence of what was examined; without evidence, an empty list proves nothing.
use serde::{Deserialize, Serialize};

use crate::emitter::{
    Flag, contradictory_evidence_violation, no_receipt_violation, pass_without_evidence_violation,
    said_in, source_empty_violation,
};
use crate::missing::Declared;
use crate::notes::Looked;
use crate::violation::{Severity, Violation};

/// `Evidence`. A flag JavaScript leaves `undefined` is `false`; `undecided` absent is `0`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Evidence {
    pub examined: i64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub source_empty: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub declared_empty: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub not_run: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dead_glob: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    pub undecided: i64,
    /// What each rule of the receipt declares missing, a line for each that declares anything.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub declared_missing: Option<Box<Declared>>,
    /// How much each rule of the receipt looked at, where its dialect says so (plan 1285).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub looked: Option<Box<Each<Looked>>>,
    /// Why the rule examined nothing, where its dialect knows: said in the kernel's finding of that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why_nothing: Option<Box<WhyNothing>>,
    /// The files that held a subject the rule examined, each by the path a finding names it by; `None` where who judged it
    /// does not say. For the terminal alone ([`crate::filters::Looked`]): a receipt is written without it.
    #[serde(skip)]
    pub files: Option<std::sync::Arc<std::collections::BTreeSet<String>>>,
}

impl Evidence {
    /// The evidence of one rule, which looked at so much.
    pub fn looked(looked: Looked) -> Evidence {
        Evidence {
            examined: i64::try_from(looked.examined).unwrap_or(i64::MAX),
            looked: Each::of(vec![looked]),
            ..Evidence::default()
        }
    }
}

/// What a receipt says of each of its rules, an entry for each of which there is any: behind a pointer in the evidence, which
/// every receipt and every thrown error holds and few have any of.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Each<T>(Vec<T>);

impl<T> Each<T> {
    /// `rules`, or none where there are none.
    pub fn of(rules: Vec<T>) -> Option<Box<Each<T>>> {
        (!rules.is_empty()).then(|| Box::new(Each(rules)))
    }

    pub fn rules(&self) -> impl Iterator<Item = &T> {
        self.0.iter()
    }
}

/// Why a rule examined nothing, as its dialect says it (plan 0686, task 42).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WhyNothing {
    /// Its source loaded nothing: a sentence, which follows what the kernel says of that.
    Loaded(String),
    /// Its source holds something and none of it is selected: said in place of the kernel's own list of what that may be (bug
    /// 0858).
    Selected {
        /// What passes nothing, and of how much: `none of the 4 functions in the 2 Python files read passes …`.
        why: String,
        /// What to do where something should have passed: `correct the filter`.
        mend: String,
    },
    /// A selector of it is broken, so that the absence the rule asserts was never checked: what `cardinalitySelectorFault()`
    /// answers (ADR-010, bug 0460). Said only of a rule that asserts cardinality, of which it outranks every declaration.
    Broken {
        /// The selector, as the rule writes it: `resideIn('src/**')`.
        origin: String,
        /// Why it selects nothing, as a clause with no stop.
        cause: String,
        /// What to do, a sentence.
        remedy: String,
    },
}

fn is_zero(n: &i64) -> bool {
    *n == 0
}

impl Evidence {
    pub fn examined(examined: i64) -> Self {
        Self {
            examined,
            ..Self::default()
        }
    }
}

/// `CollectResult`: violations with their evidence. `evidence: None` is a plain array, the thing
/// `hasEvidence` refuses.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CollectResult {
    pub violations: Vec<Violation>,
    #[serde(default)]
    pub evidence: Option<Evidence>,
}

impl CollectResult {
    /// `collectResult(violations, evidence)`
    pub fn new(violations: Vec<Violation>, evidence: Evidence) -> Self {
        Self {
            violations,
            evidence: Some(evidence),
        }
    }
    /// The receipt `value` holds, read where it lies (`serde_json::from_value` takes it whole, so a
    /// caller that keeps it copies it first: tens of megabytes for a rule of many findings,
    /// finding 6184).
    /// A host may hand its findings as columns ([`Columns`]) rather than as objects.
    pub fn of_json(value: &serde_json::Value) -> Result<Self, serde_json::Error> {
        Received::deserialize(value)?
            .receipt()
            .map_err(serde::de::Error::custom)
    }
    /// A request's members, its `receipt` read straight into a receipt rather than into a `Value`
    /// (finding 6184: a receipt of 100,000 findings read into `Value`s, each an `IndexMap`, took
    /// most of a terminal's time and memory). Every other member is read as `serde_json` reads a
    /// request's, in order. `None` where `text` is not such a request, holds no receipt or two, its
    /// receipt is not one, or one of its findings bypasses the filters (which the terminal reads as
    /// the host wrote it): such a request is read as any is.
    pub fn in_request(text: &str) -> Option<(serde_json::Map<String, serde_json::Value>, Self)> {
        let read: WithOne<Received> = serde_json::from_str(text).ok()?;
        let receipt = read.one?.receipt().ok()?;
        if receipt.violations.iter().any(|v| v.bypass_filters) {
            return None;
        }
        Some((read.members, receipt))
    }
    /// A list of findings read from `list` where it lies, as a receipt's are read (bug 0710: a
    /// formatter wrapped the list in a receipt first, which copied it whole).
    pub fn violations_of_json(
        list: &serde_json::Value,
    ) -> Result<Vec<Violation>, serde_json::Error> {
        Vec::<Violation>::deserialize(list)
    }
    /// A hand-assembled array: no receipt.
    pub fn bare(violations: Vec<Violation>) -> Self {
        Self {
            violations,
            evidence: None,
        }
    }
    /// The receipt as `JSON.stringify` gives the array-with-evidence: the violations, and the
    /// evidence's fields beside them (a flag that is `undefined` is absent).
    pub fn flat_json(&self) -> serde_json::Value {
        let mut out = serde_json::json!({ "violations": self.violations });
        if let (Some(evidence), Some(map)) = (&self.evidence, out.as_object_mut())
            && let serde_json::Value::Object(fields) = serde_json::json!(evidence)
        {
            map.extend(fields);
        }
        out
    }
    pub fn len(&self) -> usize {
        self.violations.len()
    }
    pub fn is_empty(&self) -> bool {
        self.violations.is_empty()
    }
}

/// `mergeCollectResults`: one receipt for several builders, refusing the ways a merged pass can lie.
pub fn merge_collect_results(parts: &[CollectResult]) -> CollectResult {
    merge_collect_results_in(parts, &crate::words::TYPESCRIPT)
}

/// [`merge_collect_results`], what it finds said in the `words` of the host that wrote the rules (plan 0686, task 114).
pub fn merge_collect_results_in(
    parts: &[CollectResult],
    words: &crate::words::Words,
) -> CollectResult {
    let mut merged = merged(parts, words);
    // What a rule declares, and how much it looked at, is said of it whatever the others are.
    let each = || parts.iter().filter_map(|part| part.evidence.as_ref());
    let declared = each().filter_map(|evidence| evidence.declared_missing.as_deref());
    let looked = each().filter_map(|evidence| evidence.looked.as_deref());
    if let Some(evidence) = &mut merged.evidence {
        evidence.declared_missing = Each::of(declared.flat_map(Each::rules).cloned().collect());
        evidence.looked = Each::of(looked.flat_map(Each::rules).cloned().collect());
    }
    merged
}

fn merged(parts: &[CollectResult], words: &crate::words::Words) -> CollectResult {
    let mut violations: Vec<Violation> = parts
        .iter()
        .flat_map(|p| p.violations.iter().cloned())
        .collect();
    let Some(evidence) = parts
        .iter()
        .map(|p| p.evidence.as_ref())
        .collect::<Option<Vec<&Evidence>>>()
    else {
        violations.push(said_in(words, no_receipt_violation()));
        return CollectResult::new(violations, Evidence::examined(0));
    };
    let summed: i64 = evidence.iter().map(|e| e.examined).sum();
    if let Some(at) = (0..parts.len())
        .find(|&i| evidence[i].not_run && (evidence[i].examined > 0 || !parts[i].is_empty()))
    {
        violations.push(said_in(
            words,
            contradictory_evidence_violation(evidence[at].examined, parts[at].len(), Flag::NotRun),
        ));
        return CollectResult::new(violations, Evidence::examined(summed));
    }
    if evidence.iter().any(|e| e.source_empty && e.examined == 0) {
        violations.push(said_in(words, source_empty_violation()));
        return CollectResult::new(
            violations,
            Evidence {
                examined: summed,
                source_empty: summed == 0,
                ..Evidence::default()
            },
        );
    }
    let dead = (0..parts.len())
        .filter(|&i| {
            evidence[i].examined == 0
                && parts[i].is_empty()
                && !evidence[i].not_run
                && !evidence[i].declared_empty
                && !evidence[i].source_empty
        })
        .count();
    if dead > 0 && parts.len() > 1 {
        violations.push(said_in(words, pass_without_evidence_violation()));
        return CollectResult::new(violations, Evidence::examined(summed));
    }
    let any_source_empty = evidence.iter().any(|e| e.source_empty);
    let declared_empty = !any_source_empty
        && summed == 0
        && evidence.iter().any(|e| !e.not_run)
        && evidence.iter().all(|e| e.not_run || e.declared_empty);
    CollectResult::new(
        violations,
        Evidence {
            examined: summed,
            source_empty: any_source_empty,
            declared_empty,
            ..Evidence::default()
        },
    )
}

/// `withSourceEmpty`: a source that loaded nothing outranks whatever the rule over it concluded.
pub fn with_source_empty(loaded_nothing: bool, receipt: CollectResult) -> CollectResult {
    if !loaded_nothing {
        return receipt;
    }
    let evidence = receipt.evidence.clone().unwrap_or_default();
    if receipt.evidence.is_some() && evidence.examined == 0 {
        return CollectResult::new(
            receipt.violations,
            Evidence {
                examined: 0,
                source_empty: true,
                declared_empty: evidence.declared_empty,
                not_run: evidence.not_run,
                dead_glob: None,
                undecided: evidence.undecided,
                declared_missing: evidence.declared_missing,
                looked: evidence.looked,
                why_nothing: None,
                files: evidence.files,
            },
        );
    }
    merge_collect_results(&[
        CollectResult::new(
            Vec::new(),
            Evidence {
                source_empty: true,
                ..Evidence::default()
            },
        ),
        receipt,
    ])
}

/// The columns of a host's answer that hands a receipt's (`{"columns": {…}}`, finding 6184), each
/// finding read as the [`Violation`] its object reads as ([`Columns::row`]), its texts read where
/// they lie in `text`. `Err`: no such answer.
pub fn columns_answered(text: &str) -> Result<Columns<'_>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answer<'a> {
        #[serde(borrow)]
        columns: Columns<'a>,
    }
    let answer: Answer =
        serde_json::from_str(text).map_err(|e| format!("columns that are not ones: {e}"))?;
    answer.columns.checked()
}

/// A request read with its member [`OneMember::KEY`] read as `T` and every other as a value
/// ([`CollectResult::in_request`]: its receipt; [`in_formatter_call`]: its arguments).
struct WithOne<T> {
    members: serde_json::Map<String, serde_json::Value>,
    one: Option<T>,
}

/// The member of a request [`WithOne`] reads as its own type.
trait OneMember {
    const KEY: &'static str;
}

impl OneMember for Received<'_> {
    const KEY: &'static str = "receipt";
}

impl OneMember for Args {
    const KEY: &'static str = "args";
}

/// A receipt as a host hands one: its findings as objects (`violations`), each read as a
/// [`Violation`] is, or as columns (`columns`, finding 6184), and its evidence.
#[derive(Deserialize)]
struct Received<'a> {
    #[serde(default)]
    violations: Option<Vec<Violation>>,
    #[serde(default, borrow)]
    columns: Option<Columns<'a>>,
    #[serde(default)]
    evidence: Option<Evidence>,
    /// Its columns are the host's to hand when the terminal asks (`eess-seam`'s `asked_receipt`):
    /// not read here.
    #[serde(default)]
    ask: bool,
}

impl Received<'_> {
    fn receipt(self) -> Result<CollectResult, String> {
        if self.ask {
            return Err("a receipt whose columns are asked for".to_string());
        }
        let violations = match (self.violations, self.columns) {
            (Some(violations), None) => violations,
            (None, Some(columns)) => columns.checked()?.violations(),
            (None, None) => return Err("missing field `violations`".to_string()),
            (Some(_), Some(_)) => {
                return Err("a receipt with both its findings and their columns".to_string());
            }
        };
        Ok(CollectResult {
            violations,
            evidence: self.evidence,
        })
    }
}

/// A receipt's findings as a host hands them when each is a plain object (finding 6184): `n`
/// findings, and one column per member any of them has, the member of each finding in order
/// (`null` where it has none) or `{"all": <member>}` where every finding's is the same. A member
/// no column names is one no finding has. Each finding is the [`Violation`] its object reads as:
/// a column holds what `JSON.stringify` writes of the member, read as the member is read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Columns<'a> {
    n: usize,
    #[serde(default, borrow)]
    rule: Column<Text<'a>>,
    #[serde(default, borrow)]
    rule_id: Column<Text<'a>>,
    #[serde(default, borrow)]
    element: Column<Text<'a>>,
    #[serde(default, borrow)]
    file: Column<Text<'a>>,
    #[serde(default)]
    line: Column<u32>,
    #[serde(default)]
    related_files: Column<Vec<String>>,
    #[serde(default, borrow)]
    message: Column<Text<'a>>,
    #[serde(default, borrow)]
    identity: Column<Text<'a>>,
    #[serde(default)]
    measured: Column<f64>,
    #[serde(default, borrow)]
    measured_unit: Column<Text<'a>>,
    #[serde(default, borrow)]
    because: Column<Text<'a>>,
    #[serde(default, borrow)]
    code_frame: Column<Text<'a>>,
    #[serde(default, borrow)]
    suggestion: Column<Text<'a>>,
    #[serde(default, borrow)]
    docs: Column<Text<'a>>,
    #[serde(default)]
    severity: Column<Severity>,
}

/// A text a column holds: where the host's answer wrote it as it is (no escape), read where it
/// lies there, else copied (finding 6184: 200,000 texts, each made and freed, were a fifth of a
/// terminal's time in the engine).
#[derive(Clone)]
struct Text<'a>(std::borrow::Cow<'a, str>);

impl<'de: 'a, 'a> Deserialize<'de> for Text<'a> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> serde::de::Visitor<'de> for Read {
            type Value = std::borrow::Cow<'de, str>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a text")
            }
            fn visit_borrowed_str<E>(self, text: &'de str) -> Result<Self::Value, E> {
                Ok(std::borrow::Cow::Borrowed(text))
            }
            // A text JSON wrote with an escape, copied out of it.
            fn visit_str<E>(self, text: &str) -> Result<Self::Value, E> {
                Ok(std::borrow::Cow::Owned(text.to_string()))
            }
        }
        d.deserialize_str(Read).map(Text)
    }
}

impl Columns<'_> {
    /// How many findings.
    pub fn len(&self) -> usize {
        self.n
    }

    pub fn is_empty(&self) -> bool {
        self.n == 0
    }
    /// The columns, each of `n` findings: a column of another length is no column of them.
    fn checked(self) -> Result<Self, String> {
        let n = self.n;
        for (name, len) in [
            ("rule", self.rule.len()),
            ("ruleId", self.rule_id.len()),
            ("element", self.element.len()),
            ("file", self.file.len()),
            ("line", self.line.len()),
            ("relatedFiles", self.related_files.len()),
            ("message", self.message.len()),
            ("identity", self.identity.len()),
            ("measured", self.measured.len()),
            ("measuredUnit", self.measured_unit.len()),
            ("because", self.because.len()),
            ("codeFrame", self.code_frame.len()),
            ("suggestion", self.suggestion.len()),
            ("docs", self.docs.len()),
            ("severity", self.severity.len()),
        ] {
            if let Some(len) = len.filter(|len| *len != n) {
                return Err(format!(
                    "a column `{name}` of {len} findings in a receipt of {n}"
                ));
            }
        }
        Ok(self)
    }
    /// The `k`-th finding (`k` below `n`).
    pub fn row(&self, k: usize) -> Violation {
        let owned = |c: &Column<Text<'_>>| c.opt(k).map(str::to_string);
        Violation {
            rule: self.rule.text(k).to_string(),
            rule_id: owned(&self.rule_id),
            element: self.element.text(k).to_string(),
            file: self.file.text(k).to_string(),
            line: self.line.cell(k).unwrap_or_default(),
            related_files: self.related_files.cell(k),
            message: self.message.text(k).to_string(),
            identity: owned(&self.identity),
            measured: self.measured.cell(k),
            measured_unit: owned(&self.measured_unit),
            because: owned(&self.because),
            code_frame: owned(&self.code_frame),
            suggestion: owned(&self.suggestion),
            docs: owned(&self.docs),
            severity: self.severity.cell(k),
            ..Violation::default()
        }
    }
    /// The `k`-th finding's `rule`, `element`, `file` and `message`, where they lie: `""` where it
    /// has none, as a [`Violation`] reads it.
    pub fn rule_of(&self, k: usize) -> &str {
        self.rule.text(k)
    }
    pub fn element_of(&self, k: usize) -> &str {
        self.element.text(k)
    }
    pub fn file_of(&self, k: usize) -> &str {
        self.file.text(k)
    }
    pub fn message_of(&self, k: usize) -> &str {
        self.message.text(k)
    }
    /// The files the findings name, each once, in the order first named (one, where all name the
    /// same, without reading each).
    pub fn files(&self) -> Vec<&str> {
        match &self.file {
            Column::Each(_) => {
                let mut seen = std::collections::HashSet::new();
                let mut files = Vec::new();
                for k in 0..self.n {
                    let file = self.file.text(k);
                    if seen.insert(file) {
                        files.push(file);
                    }
                }
                files
            }
            Column::Absent | Column::All(_) if self.n > 0 => vec![self.file.text(0)],
            Column::Absent | Column::All(_) => Vec::new(),
        }
    }
    /// The `k`-th finding's `line`: `0` where it has none.
    pub fn line_of(&self, k: usize) -> u32 {
        self.line.cell_ref(k).copied().unwrap_or_default()
    }
    /// The `k`-th finding's `codeFrame`.
    pub fn code_frame_of(&self, k: usize) -> Option<&str> {
        self.code_frame.opt(k)
    }
    /// The `k`-th finding's `identity`, `measured`, `measuredUnit`, `relatedFiles` and `severity`.
    pub fn identity_of(&self, k: usize) -> Option<&str> {
        self.identity.opt(k)
    }
    pub fn measured_of(&self, k: usize) -> Option<f64> {
        self.measured.cell_ref(k).copied()
    }
    pub fn measured_unit_of(&self, k: usize) -> Option<&str> {
        self.measured_unit.opt(k)
    }
    pub fn related_files_of(&self, k: usize) -> Option<&[String]> {
        self.related_files.cell_ref(k).map(Vec::as_slice)
    }
    pub fn severity_of(&self, k: usize) -> Option<Severity> {
        self.severity.cell_ref(k).copied()
    }
    /// The findings, in order.
    pub fn violations(&self) -> Vec<Violation> {
        (0..self.n).map(|k| self.row(k)).collect()
    }
    /// Whether `v` is the `k`-th finding with, at most, the members a filter stamps where it had
    /// none (`ruleId`, `because`, `suggestion`, `docs`) added: compared where the columns hold it,
    /// not on a copy (finding 6184). Every member is named, so a member added to `Violation` is a
    /// compile error here until it is compared.
    pub fn stamped_into(&self, k: usize, v: &Violation) -> bool {
        let Violation {
            rule,
            rule_id,
            element,
            file,
            line,
            related_files,
            message,
            identity,
            measured,
            measured_unit,
            because,
            code_frame,
            suggestion,
            docs,
            severity,
            bypass_filters,
            // How far what it is about goes, for its waivers, which are read before a column holds it.
            to_line: _,
            // How the object is written, not what the finding says.
            keys: _,
            written,
            fix,
        } = v;
        // A member the filters stamp where it was absent.
        let stamped = |c: &Column<Text<'_>>, after: &Option<String>| {
            c.opt(k)
                .is_none_or(|before| after.as_deref() == Some(before))
        };
        k < self.n
            && rule == self.rule.text(k)
            && stamped(&self.rule_id, rule_id)
            && element == self.element.text(k)
            && file == self.file.text(k)
            && *line == self.line.cell_ref(k).copied().unwrap_or_default()
            && related_files.as_ref() == self.related_files.cell_ref(k)
            && message == self.message.text(k)
            && identity.as_deref() == self.identity.opt(k)
            && *measured == self.measured.cell_ref(k).copied()
            && measured_unit.as_deref() == self.measured_unit.opt(k)
            && stamped(&self.because, because)
            && code_frame.as_deref() == self.code_frame.opt(k)
            && stamped(&self.suggestion, suggestion)
            && stamped(&self.docs, docs)
            && severity.as_ref() == self.severity.cell_ref(k)
            && !*bypass_filters
            && written.is_none()
            && fix.is_none()
    }
    /// The members of the `k`-th finding a filter stamps where it has none: `ruleId`, `because`,
    /// `suggestion`, `docs`.
    pub fn stamps(&self, k: usize) -> [Option<&str>; 4] {
        [
            self.rule_id.opt(k),
            self.because.opt(k),
            self.suggestion.opt(k),
            self.docs.opt(k),
        ]
    }
}

impl Column<Text<'_>> {
    /// The text of the `k`-th finding: `""` where it has none, as a [`Violation`] reads it.
    fn text(&self, k: usize) -> &str {
        self.opt(k).unwrap_or("")
    }
    /// The text of the `k`-th finding, where it has one.
    fn opt(&self, k: usize) -> Option<&str> {
        self.cell_ref(k).map(|t| t.0.as_ref())
    }
}

/// One member of every finding ([`Columns`]): none has it, each its own (`None`: this one has
/// none), or all the same.
#[derive(Default)]
enum Column<T> {
    #[default]
    Absent,
    Each(Vec<Option<T>>),
    All(Option<T>),
}

impl<T: Clone> Column<T> {
    /// How many findings it holds a member of, where it holds one each.
    fn len(&self) -> Option<usize> {
        match self {
            Column::Each(each) => Some(each.len()),
            Column::Absent | Column::All(_) => None,
        }
    }

    /// The member of the `k`-th finding.
    fn cell(&self, k: usize) -> Option<T> {
        self.cell_ref(k).cloned()
    }
    /// The member of the `k`-th finding, where it lies.
    fn cell_ref(&self, k: usize) -> Option<&T> {
        match self {
            Column::Absent => None,
            Column::All(value) => value.as_ref(),
            Column::Each(each) => each.get(k).and_then(Option::as_ref),
        }
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Column<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> serde::de::Visitor<'de> for Read<T> {
            type Value = Column<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a column: a list, or {\"all\"}")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> Result<Column<T>, A::Error> {
                let mut each = Vec::with_capacity(seq.size_hint().unwrap_or(0));
                while let Some(cell) = seq.next_element::<Option<T>>()? {
                    each.push(cell);
                }
                Ok(Column::Each(each))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Column<T>, A::Error> {
                let mut all = None;
                while let Some(key) = map.next_key::<String>()? {
                    if key != "all" || all.is_some() {
                        return Err(serde::de::Error::custom("a column that is not one"));
                    }
                    all = Some(map.next_value::<Option<T>>()?);
                }
                all.map(Column::All)
                    .ok_or_else(|| serde::de::Error::custom("a column that is not one"))
            }
        }
        d.deserialize_any(Read(std::marker::PhantomData))
    }
}

impl<'de, T: Deserialize<'de> + OneMember> Deserialize<'de> for WithOne<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Members<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de> + OneMember> serde::de::Visitor<'de> for Members<T> {
            type Value = WithOne<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a request")
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut members: A,
            ) -> Result<WithOne<T>, A::Error> {
                let mut read = WithOne {
                    members: serde_json::Map::new(),
                    one: None,
                };
                while let Some(key) = members.next_key::<String>()? {
                    if key == T::KEY {
                        if read.one.is_some() {
                            return Err(serde::de::Error::custom(format!(
                                "a request with two {}",
                                T::KEY
                            )));
                        }
                        read.one = Some(members.next_value()?);
                    } else {
                        // As `serde_json`'s own reading of an object: a key given twice keeps its
                        // place and takes its last value.
                        let value = members.next_value()?;
                        read.members.insert(key, value);
                    }
                }
                Ok(read)
            }
        }
        d.deserialize_map(Members(std::marker::PhantomData))
    }
}

/// A formatter's call read with the findings it is handed read straight into [`Violation`]s (bug
/// 0710: read into `Value`s first, then into findings, they were most of the call's time): the
/// request's members, its `args` with the first written in place of what was read of it (`null` for
/// a list; a receipt's other members, `evidence` among them, as values), and the findings. `None`
/// where `text` is not such a request, or one of its findings does not read as one: such a request
/// is read as any is.
pub fn in_formatter_call(
    text: &str,
) -> Option<(serde_json::Map<String, serde_json::Value>, Vec<Violation>)> {
    let read: WithOne<Args> = serde_json::from_str(text).ok()?;
    let Args(first, mut rest) = read.one?;
    let (violations, place) = match first {
        Handed::List(list) => (list, serde_json::Value::Null),
        Handed::Receipt(list, members) => (list, serde_json::Value::Object(members)),
    };
    rest.insert(0, place);
    let mut members = read.members;
    members.insert("args".to_string(), serde_json::Value::Array(rest));
    Some((members, violations))
}

/// What a formatter is handed: a list of findings, or a receipt's findings and its other members.
enum Handed {
    List(Vec<Violation>),
    Receipt(Vec<Violation>, serde_json::Map<String, serde_json::Value>),
}

impl<'de> Deserialize<'de> for Handed {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> serde::de::Visitor<'de> for Read {
            type Value = Handed;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a list of findings or a receipt")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut items: A,
            ) -> Result<Handed, A::Error> {
                let mut list = Vec::new();
                while let Some(v) = items.next_element::<Violation>()? {
                    list.push(v);
                }
                Ok(Handed::List(list))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut members: A,
            ) -> Result<Handed, A::Error> {
                let (mut list, mut rest) = (None, serde_json::Map::new());
                while let Some(key) = members.next_key::<String>()? {
                    if key == "violations" {
                        if list.is_some() {
                            return Err(serde::de::Error::custom("a receipt with two lists"));
                        }
                        list = Some(members.next_value::<Vec<Violation>>()?);
                    } else {
                        let value = members.next_value()?;
                        rest.insert(key, value);
                    }
                }
                let list =
                    list.ok_or_else(|| serde::de::Error::custom("a receipt with no list"))?;
                Ok(Handed::Receipt(list, rest))
            }
        }
        d.deserialize_any(Read)
    }
}

/// A call's arguments: the first [`Handed`], the rest as values.
struct Args(Handed, Vec<serde_json::Value>);

impl<'de> Deserialize<'de> for Args {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> serde::de::Visitor<'de> for Read {
            type Value = Args;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a call's arguments")
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(
                self,
                mut items: A,
            ) -> Result<Args, A::Error> {
                let first = items
                    .next_element::<Handed>()?
                    .ok_or_else(|| serde::de::Error::custom("a call with no arguments"))?;
                let mut rest = Vec::new();
                while let Some(v) = items.next_element()? {
                    rest.push(v);
                }
                Ok(Args(first, rest))
            }
        }
        d.deserialize_seq(Read)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A receipt handed to a host: its findings, and its evidence's fields beside them; a bare
    /// list has no evidence to write.
    #[test]
    fn a_receipt_is_written_flat() {
        let receipt = CollectResult::new(
            Vec::new(),
            Evidence {
                examined: 2,
                source_empty: true,
                ..Evidence::default()
            },
        );
        assert_eq!(
            receipt.flat_json(),
            serde_json::json!({ "violations": [], "examined": 2, "sourceEmpty": true })
        );
        assert_eq!(
            CollectResult::bare(Vec::new()).flat_json(),
            serde_json::json!({ "violations": [] })
        );
    }

    /// A receipt whose findings are handed as columns is the receipt of the same findings handed
    /// as objects, every member of every shape read alike: absent, `null`, the same in all, each
    /// its own (finding 6184); read from the text of a request and from its `Value` alike. A
    /// column of another length, an unknown column, a cell of the wrong kind, or both forms, is no
    /// receipt.
    #[test]
    fn a_host_s_columns_are_read_where_they_lie_or_refused() {
        // A text JSON wrote as it is is read where it lies; one with an escape is read out of it.
        let text = r#"{"columns":{"n":2,"element":["a","b\nc"],"file":{"all":"f.ts"}}}"#;
        let columns = columns_answered(text).unwrap();
        assert_eq!(
            (columns.len(), columns.is_empty()),
            (2, false),
            "two findings"
        );
        assert_eq!(columns.element_of(0), "a");
        assert_eq!(columns.element_of(1), "b\nc");
        assert_eq!(columns.files(), ["f.ts"]);
        assert!(
            columns_answered(r#"{"columns":{"n":0}}"#)
                .unwrap()
                .is_empty()
        );
        // What is not an answer of columns is refused, by what it is not.
        for (text, says) in [
            ("{", "columns that are not ones"),
            (r#"{"columns":{"n":1,"element":[7]}}"#, "a text"),
            (r#"{"columns":{"n":1,"element":true}}"#, "a column"),
            (
                r#"{"columns":{"n":2,"element":["a"]}}"#,
                "a column `element` of 1",
            ),
        ] {
            let refused = columns_answered(text).err().unwrap_or_default();
            assert!(refused.contains(says), "{text}: {refused}");
        }
    }

    #[test]
    fn a_receipt_handed_as_columns_is_the_receipt_of_its_objects() {
        let objects = r#"{"violations":[
            {"rule":"r","element":"a","file":"","line":0,"message":"m"},
            {"rule":"r","ruleId":"x/y","element":"b","file":"b.ts","line":4294967295,"message":"n",
             "relatedFiles":["c.ts"],"identity":"i","measured":1.5,"measuredUnit":"ms","because":"w",
             "codeFrame":"f","suggestion":"s","docs":"d","severity":"warn"},
            {"element":"c","line":1,"measured":null,"severity":"error"},
            {"rule":"r","element":"a","file":"","line":0,"message":"m"}],
            "evidence":{"examined":3,"undecided":1}}"#;
        let columns = r#"{"columns":{"n":4,"rule":["r","r",null,"r"],"ruleId":[null,"x/y",null,null],
            "element":["a","b","c","a"],"file":["","b.ts",null,""],"line":[0,4294967295,1,0],
            "relatedFiles":[null,["c.ts"],null,null],"message":["m","n",null,"m"],
            "identity":[null,"i",null,null],"measured":[null,1.5,null,null],
            "measuredUnit":[null,"ms",null,null],"because":[null,"w",null,null],
            "codeFrame":[null,"f",null,null],"suggestion":[null,"s",null,null],
            "docs":[null,"d",null,null],"severity":[null,"warn","error",null]},
            "evidence":{"examined":3,"undecided":1}}"#;
        let of = |text: &str| -> Result<CollectResult, String> {
            let value: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
            CollectResult::of_json(&value).map_err(|e| e.to_string())
        };
        let expected = of(objects).unwrap();
        assert_eq!(expected.violations[2].file, "", "absent: the default");
        assert_eq!(of(columns).unwrap(), expected);
        let request = format!(r#"{{"op":"terminal","receipt":{columns},"rule":{{}}}}"#);
        assert_eq!(CollectResult::in_request(&request).unwrap().1, expected);
        let none = of(r#"{"columns":{"n":2}}"#).unwrap();
        assert_eq!(none.violations, vec![Violation::default(); 2]);
        assert_eq!(none.evidence, None);
        let all = of(r#"{"columns":{"n":2,"rule":{"all":"r"},"docs":{"all":null}}}"#).unwrap();
        let r = Violation {
            rule: "r".to_string(),
            ..Violation::default()
        };
        assert_eq!(all.violations, vec![r.clone(), r]);
        for refused in [
            r#"{"columns":{"n":2,"rule":["r"]}}"#,
            r#"{"columns":{"n":1,"bypassFilters":[true]}}"#,
            r#"{"columns":{"n":1,"line":[-1]}}"#,
            r#"{"columns":{"n":1,"rule":{"all":"r","each":1}}}"#,
            r#"{"columns":{"n":1,"rule":{}}}"#,
            r#"{"columns":{"n":0},"violations":[]}"#,
            r#"{"evidence":null}"#,
        ] {
            assert!(of(refused).is_err(), "a receipt: {refused}");
            let request = format!(r#"{{"op":"terminal","receipt":{refused}}}"#);
            assert!(
                CollectResult::in_request(&request).is_none(),
                "read: {refused}"
            );
        }
    }

    /// A finding is its columns' row with, at most, a stamp added where the row had none: the row
    /// itself, and it stamped, are; a stamp changed where the row had one, or any other member
    /// changed, is not (finding 6184).
    #[test]
    fn a_finding_is_its_row_stamped_at_most() {
        let value: serde_json::Value = serde_json::from_str(
            r#"{"columns":{"n":2,"rule":{"all":"r"},"ruleId":[null,"x/y"],"element":["a","b"],
            "line":[0,3],"measured":[null,1.5],"severity":[null,"warn"]}}"#,
        )
        .unwrap();
        let columns = Columns::deserialize(&value["columns"])
            .unwrap()
            .checked()
            .unwrap();
        for k in 0..2 {
            let row = columns.row(k);
            assert!(columns.stamped_into(k, &row));
            let mut stamped = row.clone();
            stamped.because = Some("why".into());
            stamped.docs = Some("d".into());
            assert!(columns.stamped_into(k, &stamped));
            let mut id = row.clone();
            id.rule_id = Some("other/id".into());
            assert_eq!(
                columns.stamped_into(k, &id),
                k == 0,
                "a stamp where it had one"
            );
            for changed in [
                Violation {
                    element: "z".into(),
                    ..row.clone()
                },
                Violation {
                    line: 9,
                    ..row.clone()
                },
                Violation {
                    measured: Some(2.0),
                    ..row.clone()
                },
                Violation {
                    severity: None,
                    measured: None,
                    line: 7,
                    ..row.clone()
                },
                Violation {
                    bypass_filters: true,
                    ..row.clone()
                },
                Violation {
                    code_frame: Some("f".into()),
                    ..row.clone()
                },
            ] {
                assert!(!columns.stamped_into(k, &changed), "{changed:?}");
            }
            assert_eq!(
                columns.stamps(k)[0].map(str::to_string),
                row.rule_id,
                "the stamps read where they lie"
            );
        }
        assert!(
            !columns.stamped_into(2, &columns.row(0)),
            "no third finding"
        );
    }

    /// A request's receipt read straight into one is the receipt read from its `Value`, and every
    /// other member is read as `serde_json` reads it, in order, a key given twice included
    /// (finding 6184); a request this does not read that way is left to be read as any is.
    #[test]
    fn a_receipt_read_in_its_request_is_the_receipt_read_from_its_value() {
        let text = r#"{"version":"eess-plan/1","op":"terminal","env":{"A":"1"},"op":"terminal",
            "receipt":{"violations":[{"rule":"r","element":"e","file":"","line":3,"message":"m",
            "ruleId":"x/y","extra":{"deep":[1,{"a":null}]}},{"rule":"r","element":"f","file":"a.ts",
            "line":0,"message":"n","severity":"warn"}],"evidence":{"examined":2,"undecided":1}},
            "rule":{"describe":"d"}}"#;
        let whole: serde_json::Value = serde_json::from_str(text).unwrap();
        let mut members = whole.as_object().unwrap().clone();
        let receipt = members.remove("receipt").unwrap();
        let (read, typed) = CollectResult::in_request(text).unwrap();
        assert_eq!(read, members);
        assert_eq!(
            read.keys().collect::<Vec<_>>(),
            ["version", "op", "env", "rule"]
        );
        assert_eq!(typed, CollectResult::of_json(&receipt).unwrap());
        for refused in [
            r#"{"op":"terminal"}"#,
            r#"[1]"#,
            r#"{"receipt":{"violations":[]},"receipt":{"violations":[]}}"#,
            r#"{"receipt":{"violations":[{"rule":"r","bypassFilters":true}]}}"#,
            r#"{"receipt":{"violations":[{"rule":"r","element":{"$member":{"held":0}}}]}}"#,
            r#"{"receipt":{"violations":[{"rule":"r","rule":"s"}]}}"#,
            r#"{"receipt":{"violations":[{"rule":"r","line":-1}]}}"#,
        ] {
            assert!(
                CollectResult::in_request(refused).is_none(),
                "read straight: {refused}"
            );
        }
    }
}

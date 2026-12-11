//! The gate's `states`, `closed`, `numbers`, `titles` and `done` rules.
use crate::num::usize_of;
use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::docs::{Allowed, CauseKind, D, FieldSpec, RegionKind, unread_field_message};
use crate::fields::Form;
use crate::findings::{self as kernel, Ctx, Undecided, md_violation};
use crate::glob::Glob;
use crate::re::{Re, collapse, units};
use crate::{RuleOut, World, corpus_rule, line};

pub struct Lane {
    pub name: &'static str,
    pub root: &'static str,
    pub done: &'static [&'static str],
    pub boards: &'static [&'static str],
    pub states: &'static [&'static str],
    pub terminal: &'static [&'static str],
}

/// `scripts/lib/ledger-lanes.mjs`
pub const LANES: [Lane; 3] = [
    Lane {
        name: "plans",
        root: "work/plans/**",
        done: &["/completed/", "/wont-do/", "/archived/"],
        boards: &["ROADMAP.md", "README.md"],
        states: &["Draft", "Ready", "Open", "Done", "Won't-do"],
        terminal: &["Done", "Won't-do"],
    },
    Lane {
        name: "bugs",
        root: "work/bugs/**",
        done: &["/fixed/", "/rejected/"],
        boards: &["BUGS.md", "README.md"],
        states: &["Draft", "Ready", "Fixed", "Rejected", "Parked"],
        terminal: &["Fixed", "Rejected"],
    },
    Lane {
        name: "proposals",
        root: "work/proposals/**",
        done: &["/promoted/", "/rejected/"],
        boards: &["PROPOSALS.md", "README.md"],
        states: &["Draft", "Promoted", "Rejected"],
        terminal: &["Promoted", "Rejected"],
    },
];

/// `liveRecordIn(lane)`, with its description.
pub struct LiveIn {
    root: Glob,
    done: Vec<Glob>,
    boards: Vec<Glob>,
    pub description: String,
    pub root_glob: &'static str,
}

impl LiveIn {
    pub fn new(lane: &Lane) -> Self {
        let done: Vec<String> = lane.done.iter().map(|f| format!("**{f}**")).collect();
        let boards: Vec<String> = lane.boards.iter().map(|b| format!("**/{b}")).collect();
        let description = format!(
            "are live and reside in folder {} and not ({}) and not ({})",
            lane.root,
            done.iter()
                .map(|g| format!("reside in folder {g}"))
                .collect::<Vec<_>>()
                .join(" or "),
            boards
                .iter()
                .map(|g| format!("reside in file {g}"))
                .collect::<Vec<_>>()
                .join(" or "),
        );
        Self {
            root: Glob::fixed(lane.root),
            done: done.iter().map(|g| Glob::fixed(g)).collect(),
            boards: boards.iter().map(|g| Glob::fixed(g)).collect(),
            description,
            root_glob: lane.root,
        }
    }
    pub fn test(&self, d: &D) -> bool {
        !d.frozen
            && self.root.is_match(&d.rel)
            && !self.done.iter().any(|g| g.is_match(&d.rel))
            && !self.boards.iter().any(|g| g.is_match(&d.rel))
    }
}

/// `foldApostrophe`
pub fn fold_apostrophe(v: &str) -> String {
    crate::re::trim_str(v).replace('’', "'")
}

/// `scopeDiagnosis` for a rule with one `inDocuments` scope.
pub fn scope_diagnosis(
    scope: &str,
    matched: usize,
    documents: usize,
    before: usize,
    noun: &str,
) -> Option<String> {
    const LAPSE: &str = "(the declaration lapses the first time this rule examines an element)";
    if matched == 0 {
        return Some(format!(
            "inDocuments({scope}) matched none of the corpus's {documents} documents — the document predicate is dead; fix it, or declare .expectEmpty() if no document is meant to match yet {LAPSE}"
        ));
    }
    if before == 0 {
        return None;
    }
    Some(format!(
        "the scope matched {matched} of {documents} documents, and they hold none of the {before} {noun} the rest of this rule selects — declare .expectEmpty() if that is expected {LAPSE}"
    ))
}

/// `sectionDeclarationFindings` for one declared section name.
pub fn section_declaration_findings(
    w: &World,
    ctx: &Ctx,
    visible: &[usize],
    name: &str,
    depth: Option<u64>,
    miss_reason: &str,
    cited: &HashSet<(usize, usize)>,
) -> Vec<Value> {
    let mut out = Vec::new();
    let mut reported: HashSet<(usize, usize)> = cited.clone();
    let near_miss = |found: &str| {
        found != name && collapse(found).to_lowercase() == collapse(name).to_lowercase()
    };
    for &i in visible {
        let d = &w.ds[i];
        let mut report = |line: usize, element: String, message: String, suggestion: String| {
            if !reported.insert((i, line)) {
                return;
            }
            out.push(md_violation(
                &ctx.with_suggestion(&suggestion),
                &element,
                &d.file,
                line,
                &message,
                Some(&d.text),
            ));
        };
        for s in &d.m.sections {
            if !near_miss(&s.name) {
                continue;
            }
            report(
                usize_of(s.line),
                format!("{} → section \"{}\" (near miss)", d.rel, s.name),
                format!(
                    "the heading \"{}\" is not the declared section \"{name}\", so {miss_reason}",
                    s.name
                ),
                format!("write it \"{name}\""),
            );
        }
        let at_depth = depth.is_none_or(|k| d.has_section(name, Some(k)));
        for (n_line, kind, heading, n_depth, note) in
            d.heading_notes(name, if at_depth { None } else { depth })
        {
            if kind == "near miss" {
                continue;
            }
            if kind == "depth" {
                let declared = depth.unwrap_or(0);
                report(
                    n_line,
                    format!("{} → section \"{heading}\" (depth {n_depth})", d.rel),
                    format!("{note}, and this rule reads depth {declared}"),
                    format!(
                        "make it a depth-{declared} heading, or declare the depth this document uses"
                    ),
                );
            } else {
                report(
                    n_line,
                    format!("{} → section \"{heading}\" (in a {kind})", d.rel),
                    format!("{note}, so this rule does not read it"),
                    format!("move the heading out of the {kind}, or write it as text"),
                );
            }
        }
    }
    out
}

// ---------- states ----------

/// The lanes `STATE_RULES` names (`corpus/state-in-vocabulary-<lane>`), one receipt member each.
fn has_state_rule(lane: &Lane) -> bool {
    lane.name == "plans" || lane.name == "bugs"
}
pub fn state_lanes() -> impl Iterator<Item = &'static str> {
    LANES.iter().filter(|l| has_state_rule(l)).map(|l| l.name)
}

/// `corpus/state-in-vocabulary` over one lane, filtered: each State that is not in the lane's
/// words, and each State written in a form the rule does not read; with how many it read.
fn state_vocabulary(
    w: &World,
    lane: &Lane,
    live_in: &LiveIn,
    items: &mut Vec<Value>,
) -> (Vec<Value>, usize) {
    let spec = FieldSpec::new(
        "State",
        &[Form::Bold],
        Some(lane.states),
        RegionKind::Whole,
        None,
    );
    let ctx = Ctx::new(
        format!(
            "that are in documents that {} should resolve against the vocabulary",
            live_in.description
        ),
        crate::rule_ids::state_in_vocabulary(lane.name),
        &format!(
            "a {} record's State is read by the ledger only in the lane's own words",
            lane.name
        ),
        Some(&format!(
            "write the State as one of: {}",
            lane.states.join(", ")
        )),
    );
    let vocabulary: HashSet<String> = lane.states.iter().map(|s| fold_apostrophe(s)).collect();
    let says = format!(
        "does not resolve against the vocabulary ({} terms)",
        vocabulary.len()
    );
    let mut base = Vec::new();
    let mut unnamed = Vec::new();
    let (mut count, mut matched) = (0usize, 0usize);
    for d in w.ds {
        if !live_in.test(d) {
            continue;
        }
        matched += 1;
        for t in spec.read(&w.g, d, false) {
            count += 1;
            items.push(json!({ "lane": lane.name, "file": d.rel, "line": t.line, "label": t.label, "form": t.form.name(), "raw": t.raw, "value": t.value }));
            if vocabulary.contains(&fold_apostrophe(&t.value)) {
                continue;
            }
            let place = format!("({}, line {})", t.label, t.line);
            let message = if t.value.is_empty() {
                let read = collapse(&t.raw);
                format!(
                    "{place} has no value this rule can read{}",
                    if read.is_empty() {
                        String::new()
                    } else {
                        format!(" in '{read}'")
                    }
                )
            } else {
                format!("'{}' {place} {says}", t.value)
            };
            base.push(md_violation(
                &ctx,
                &format!("{}:{}", d.rel, t.line),
                &d.file,
                t.line,
                &message,
                None,
            ));
        }
        // `unnamedFormFindings`
        for u in spec.unread(&w.g, d, false) {
            unnamed.push(md_violation(
                &ctx,
                &format!("{}:{}", d.rel, u.line),
                &d.file,
                u.line,
                &unread_field_message(&u),
                None,
            ));
        }
    }
    base.extend(unnamed);
    if count == 0 {
        let before = if matched == 0 {
            0
        } else {
            w.ds.iter().map(|d| spec.read(&w.g, d, false).len()).sum()
        };
        match scope_diagnosis(&live_in.description, matched, w.ds.len(), before, "terms") {
            Some(diagnosis) => base.push(kernel::dead_glob(&ctx, &diagnosis)),
            None => base.push(kernel::zero_examined(&ctx)),
        }
    }
    let filtered = w.filters(base, &ctx);
    w.lane_part("state-vocabulary", lane.name, &filtered, count, false);
    (filtered, count)
}

/// `corpus/state-present`, filtered: each live record of the two lanes without a State field
/// under its `## Status`; with how many it selected.
fn state_present(w: &World, live: &[LiveIn], items: &mut Vec<Value>) -> (Vec<Value>, usize) {
    let ctx = Ctx::new(
        format!(
            "that {} or {} should have a State field",
            live[0].description, live[1].description
        ),
        crate::rule_ids::corpus::STATE_PRESENT,
        "a record with no State is counted by the ledger and never refused (bug 0444)",
        Some("write the record's State as `- **State:** <word>` under its `## Status` section"),
    );
    let spec = FieldSpec::new(
        "State",
        &[Form::Bold],
        None,
        RegionKind::Section,
        Some("Status"),
    );
    let selected: Vec<usize> = (0..w.ds.len())
        .filter(|i| live.iter().any(|l| l.test(&w.ds[*i])))
        .collect();
    let mut base = Vec::new();
    let mut cited: HashSet<(usize, usize)> = HashSet::new();
    for &i in &selected {
        let d = &w.ds[i];
        items.push(json!({ "present": d.rel }));
        for c in spec.verdict(&w.g, d, None).causes {
            base.push(md_violation(
                &ctx, &c.element, &d.file, c.line, &c.message, None,
            ));
            cited.extend(c.cites.iter().map(|l| (i, *l)));
        }
    }
    if !selected.is_empty() {
        base.extend(section_declaration_findings(
            w,
            &ctx,
            &selected,
            "Status",
            None,
            "this rule does not read it",
            &cited,
        ));
    } else {
        base.push(kernel::zero_examined(&ctx));
    }
    let present = w.filters(base, &ctx);
    w.part("state-present", &present, selected.len(), false);
    (present, selected.len())
}

pub fn states(w: &World) -> RuleOut {
    let mut items = Vec::new();
    let mut findings = Vec::new();
    let mut examined = Vec::new();
    let two: Vec<&Lane> = LANES.iter().filter(|l| has_state_rule(l)).collect();
    let live: Vec<LiveIn> = two.iter().map(|l| LiveIn::new(l)).collect();
    for (lane, live_in) in two.iter().zip(&live) {
        let (filtered, count) = state_vocabulary(w, lane, live_in, &mut items);
        examined.push(count);
        findings.extend(filtered);
    }
    let vocabulary_findings = findings.len();
    let (present, selected) = state_present(w, &live, &mut items);
    w.group("statePresent", &present);
    w.group("stateViolations", &findings);
    let total = vocabulary_findings + present.len();
    findings.extend(present);
    let summary = line(
        "states",
        &format!(
            "{} State line(s) in {} record(s) · {}",
            two.iter()
                .zip(&examined)
                .map(|(l, n)| format!("{n} {}", l.name))
                .collect::<Vec<_>>()
                .join(" · "),
            selected,
            if total == 0 {
                "✓ each in its lane's words".to_string()
            } else {
                format!("✗ {total} finding(s)")
            }
        ),
    );
    RuleOut {
        items,
        findings,
        summary,
    }
}

// ---------- closed ----------

/// What `corpus/closed-records-sit-in-done-folders` reads: the plans and bugs lanes, each with
/// where its live records are, its State field, and its terminal States as a pattern.
struct ClosedRule {
    live: Vec<LiveIn>,
    specs: Vec<FieldSpec>,
    one_of: Vec<String>,
    wholes: Vec<Re>,
}

/// A live record as the rule reads it: closed, open, or undecided by the causes it cannot read.
enum Closing {
    Closed,
    Open,
    Undecided(Vec<Undecided>),
}

impl ClosedRule {
    fn new() -> ClosedRule {
        let two: Vec<&Lane> = LANES
            .iter()
            .filter(|l| l.name == "plans" || l.name == "bugs")
            .collect();
        let one_of: Vec<String> = two
            .iter()
            .map(|l| format!("^({})$", l.terminal.join("|")))
            .collect();
        ClosedRule {
            live: two.iter().map(|l| LiveIn::new(l)).collect(),
            specs: two
                .iter()
                .map(|l| {
                    FieldSpec::new(
                        "State",
                        &[Form::Bold],
                        Some(l.states),
                        RegionKind::Whole,
                        None,
                    )
                })
                .collect(),
            wholes: one_of
                .iter()
                .map(|source| Re::built(&format!("^(?:{source})$"), ""))
                .collect(),
            one_of,
        }
    }

    fn ctx(&self) -> Ctx {
        let rule = format!(
            "that {} should not exist",
            self.live
                .iter()
                .zip(&self.one_of)
                .map(|(l, r)| format!("{} and have a State field matching /{r}/", l.description))
                .collect::<Vec<_>>()
                .join(" or ")
        );
        Ctx::new(
            rule,
            crate::rule_ids::corpus::CLOSED_RECORDS_SIT_IN_DONE_FOLDERS,
            "a closed record left in a live folder reads as open work (the close ritual's move)",
            Some("move the record to its lane's done folder, or correct its State"),
        )
    }

    /// `or(and(live, closing), and(live, closing))`, strong Kleene: `None` for a record that is
    /// live in neither lane.
    fn closing(&self, w: &World, d: &D) -> Option<Closing> {
        let mut is_live = false;
        let mut causes: Vec<Undecided> = Vec::new();
        for k in 0..self.live.len() {
            if !self.live[k].test(d) {
                continue;
            }
            is_live = true;
            let ok = |v: &str| self.wholes[k].test(&units(v));
            let allowed = Allowed {
                ok: &ok,
                says: format!("does not match /{}/", self.one_of[k]),
            };
            let v = self.specs[k].verdict(&w.g, d, Some(&allowed));
            let unreadable: Vec<Undecided> = if v.resolved && v.occ.is_some() {
                Vec::new()
            } else {
                v.causes
                    .iter()
                    .filter(|c| c.kind == CauseKind::Unreadable)
                    .map(|c| Undecided {
                        file: d.file.clone(),
                        line: c.line,
                        element: c.element.clone(),
                        message: c.message.clone(),
                    })
                    .collect()
            };
            if !unreadable.is_empty() {
                causes.extend(unreadable);
            } else if v.has {
                return Some(Closing::Closed);
            }
        }
        if !is_live {
            None
        } else if causes.is_empty() {
            Some(Closing::Open)
        } else {
            Some(Closing::Undecided(causes))
        }
    }

    /// `selectorFaultWhenEmpty`: an absence rule that examined nothing over a source that loaded
    /// asks `mdSelectorFault` why, over its positive selector sites (each lane's
    /// `resideInFolder(root)`; the done folders and boards sit under `not`).
    fn selector_fault(&self, w: &World) -> Option<crate::builder::SelectorFault> {
        let sites: Vec<(String, String)> = self
            .live
            .iter()
            .map(|l| {
                (
                    l.root_glob.to_string(),
                    format!("resideInFolder(\"{}\")", l.root_glob),
                )
            })
            .collect();
        corpus_rule::selector_fault_over(&sites, &loaded_paths(w), w.files, &not_ignored)
    }
}

pub fn closed(w: &World) -> RuleOut {
    let rule = ClosedRule::new();
    let ctx = rule.ctx();
    let mut items = Vec::new();
    let mut kept: Vec<usize> = Vec::new();
    let mut undecided: Vec<Undecided> = Vec::new();
    for (i, d) in w.ds.iter().enumerate() {
        match rule.closing(w, d) {
            None => {}
            Some(Closing::Closed) => {
                kept.push(i);
                items.push(json!({ "file": d.rel, "closed": true }));
            }
            Some(Closing::Undecided(causes)) => {
                items.push(json!({ "file": d.rel, "closed": { "undecided": causes.iter().map(|c| c.message.clone()).collect::<Vec<_>>() } }));
                undecided.extend(causes);
            }
            Some(Closing::Open) => items.push(json!({ "file": d.rel, "closed": false })),
        }
    }
    let live_records = items.len();
    let mut base: Vec<Value> = kept
        .iter()
        .map(|&i| {
            md_violation(
                &ctx,
                &w.ds[i].rel,
                &w.ds[i].file,
                1,
                &format!("{} should not exist", w.ds[i].rel),
                None,
            )
        })
        .collect();
    let fresh = kernel::undecided_violations(&undecided, &ctx, &base);
    let undecided_count = fresh.len();
    base.extend(fresh);
    let fault = if kept.is_empty() && !w.ds.is_empty() {
        rule.selector_fault(w)
    } else {
        None
    };
    if let Some(fault) = &fault {
        base.push(kernel::cardinality_selector_fault(&ctx, fault));
    }
    let findings = w.filters(base, &ctx);
    w.part(
        "closed",
        &findings,
        kept.len(),
        fault.is_none() && kept.is_empty() && undecided_count == 0,
    );
    w.group("closedLive", &findings);
    let summary = line(
        "closed",
        &format!(
            "{} closed record(s) in a live folder, of {} live record(s) · {} undecided cause(s) · {}",
            kept.len(),
            live_records,
            undecided_count,
            if findings.is_empty() {
                "✓ every closed record sits in a done folder".to_string()
            } else {
                format!("✗ {} finding(s)", findings.len())
            }
        ),
    );
    RuleOut {
        items,
        findings,
        summary,
    }
}

// ---------- numbers ----------

/// The comparison `uniqueByCondition` lists the other holders by.
fn by_location(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    fn parts(s: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut start = 0;
        let bytes = s.as_bytes();
        for i in 1..=bytes.len() {
            if (i == bytes.len() || bytes[i].is_ascii_digit() != bytes[start].is_ascii_digit())
                && s.is_char_boundary(i)
            {
                out.push(&s[start..i]);
                start = i;
            }
        }
        out
    }
    let js = |x: &str, y: &str| x.encode_utf16().cmp(y.encode_utf16());
    let (pa, pb) = (parts(a), parts(b));
    for (x, y) in pa.iter().zip(pb.iter()) {
        if x == y {
            continue;
        }
        let digit = |s: &str| s.as_bytes().first().is_some_and(u8::is_ascii_digit);
        if digit(x) && digit(y) {
            let strip = |s: &'_ str| -> String {
                let t = s.trim_start_matches('0');
                if t.is_empty() {
                    "0".to_string()
                } else {
                    t.to_string()
                }
            };
            let (nx, ny) = (strip(x), strip(y));
            if nx.len() != ny.len() {
                return nx.len().cmp(&ny.len());
            }
            if nx != ny {
                return nx.cmp(&ny);
            }
        }
        return if js(x, y) == Ordering::Less {
            Ordering::Less
        } else {
            Ordering::Greater
        };
    }
    if pa.len() != pb.len() {
        return pa.len().cmp(&pb.len());
    }
    js(a, b)
}

pub fn record_number_re() -> Re {
    Re::fixed(r"(?:^|\/)(\d{3,4})-[^/]*(?:\/README)?\.md$", "")
}

pub fn record_number(re: &Re, rel: &str) -> String {
    let text = units(rel);
    re.exec(&text, 0)
        .and_then(|m| m.groups.first().copied().flatten())
        .map_or(String::new(), |(s, e)| crate::re::string(&text[s..e]))
}

pub fn numbers(w: &World) -> RuleOut {
    let ctx = Ctx::new(
        "that reside in folder work/** and are numbered records should be unique by record number"
            .to_string(),
        crate::rule_ids::corpus::RECORD_NUMBER_UNIQUE,
        "a number names one record; two records under one number make a citation ambiguous",
        Some("renumber the newer record with `npm run next-number`"),
    );
    let folder = Glob::fixed("work/**");
    let re = record_number_re();
    let mut items = Vec::new();
    let mut groups: Vec<(String, Vec<usize>)> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for (i, d) in w.ds.iter().enumerate() {
        if !folder.is_match(&d.rel) {
            continue;
        }
        let number = record_number(&re, &d.rel);
        if number.is_empty() {
            continue;
        }
        items.push(json!({ "file": d.rel, "number": number }));
        match at.get(&number) {
            Some(&k) => groups[k].1.push(i),
            None => {
                at.insert(number.clone(), groups.len());
                groups.push((number, vec![i]));
            }
        }
    }
    let mut base = Vec::new();
    for (_, group) in &groups {
        if group.len() < 2 {
            continue;
        }
        for &i in group {
            let mut others: Vec<String> = group
                .iter()
                .filter(|j| **j != i)
                .map(|j| format!("{}:1", w.ds[*j].rel))
                .collect();
            others.sort_by(|a, b| by_location(a, b));
            let listed = others
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            let more = if others.len() > 10 {
                format!(" and {} more", others.len() - 10)
            } else {
                String::new()
            };
            let count = format!(
                "{} other{}",
                others.len(),
                if others.len() == 1 { "" } else { "s" }
            );
            let d = &w.ds[i];
            base.push(md_violation(
                &ctx,
                &d.rel,
                &d.file,
                1,
                &format!(
                    "{} has the same record number as {count}: {listed}{more}",
                    d.rel
                ),
                None,
            ));
        }
    }
    if items.is_empty() {
        base.push(kernel::zero_examined(&ctx));
    }
    let findings = w.filters(base, &ctx);
    w.part("numbers", &findings, items.len(), false);
    w.group("recordNumbers", &findings);
    let summary = line(
        "numbers",
        &format!(
            "{} record number(s), one per numbered record under work/ · {}",
            items.len(),
            if findings.is_empty() {
                "✓ no number claimed twice".to_string()
            } else {
                format!("✗ {} finding(s)", findings.len())
            }
        ),
    );
    RuleOut {
        items,
        findings,
        summary,
    }
}

// ---------- titles ----------

struct TitleLane {
    lane: &'static str,
    folder: &'static str,
    board: Option<&'static str>,
    digits: usize,
    title: &'static str,
}

/// The lanes of `NUMBER_IN_TITLE_LANES`, one receipt member each.
pub fn title_lanes() -> impl Iterator<Item = &'static str> {
    TITLE_LANES.iter().map(|l| l.lane)
}

const TITLE_LANES: [TitleLane; 5] = [
    TitleLane {
        lane: "adr",
        folder: "adr/**",
        board: None,
        digits: 3,
        title: r"^ADR-(?<value>\d{3}):",
    },
    TitleLane {
        lane: "bugs",
        folder: "work/bugs/**",
        board: Some("work/bugs/BUGS.md"),
        digits: 4,
        title: r"^Bug (?<value>\d{4})\b",
    },
    TitleLane {
        lane: "plans",
        folder: "work/plans/**",
        board: Some("work/plans/ROADMAP.md"),
        digits: 4,
        title: r"^Plan (?<value>\d{4}):",
    },
    TitleLane {
        lane: "spikes",
        folder: "work/spikes/**",
        board: None,
        digits: 4,
        title: r"^Spike (?<value>\d{4})(?::| —)",
    },
    TitleLane {
        lane: "proposals",
        folder: "work/proposals/**",
        board: Some("work/proposals/PROPOSALS.md"),
        digits: 3,
        title: r"^Proposal (?<value>\d{3})\b",
    },
];

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Path,
    Title,
    Both,
}

/// The first group `re` takes in `text`, when it takes some.
fn value_of(re: &Re, text: &str) -> Option<String> {
    let t = units(text);
    let m = re.exec(&t, 0)?;
    let (s, e) = m.groups.first().copied().flatten()?;
    (e > s).then(|| crate::re::string(&t[s..e]))
}

/// What a title lane's documents gave: each finding with the side it is on, and how many paths,
/// titles and title values were read, and how many documents judged.
#[derive(Default)]
struct TitleRead<'a> {
    found: Vec<(&'a D, usize, String, Side)>,
    path_read: usize,
    titled: usize,
    title_read: usize,
    judged: usize,
}

/// `agreeWithPath` on one document of a title lane: its number from the path and from the title.
fn read_title<'a>(
    l: &TitleLane,
    (path_re, title_re, path_source): (&Re, &Re, &str),
    d: &'a D,
    read: &mut TitleRead<'a>,
    items: &mut Vec<Value>,
) {
    let from_path = value_of(path_re, &d.rel);
    let title = d.m.title();
    items.push(json!({ "lane": l.lane, "file": d.rel, "path": from_path, "title": title }));
    if from_path.is_none() {
        read.found.push((d, 1, format!("{} holds no value the path pattern reads (/{path_source}/): name the file as the pattern expects, or widen the pattern", d.rel), Side::Path));
    } else {
        read.path_read += 1;
    }
    let Some(title) = title else {
        read.found.push((
            d,
            d.heading_line(),
            d.title_fault().unwrap_or_else(|| "no title".to_string()),
            Side::Both,
        ));
        return;
    };
    read.titled += 1;
    let from_title = value_of(title_re, title);
    if from_title.is_none() {
        read.found.push((
            d,
            d.heading_line(),
            format!(
                "its title \"{title}\" holds no value the title pattern reads (/{}/)",
                l.title
            ),
            Side::Title,
        ));
    } else {
        read.title_read += 1;
    }
    if let (Some(a), Some(b)) = (&from_path, &from_title) {
        read.judged += 1;
        if a != b {
            read.found.push((
                d,
                d.heading_line(),
                format!("the path says {a} and the title says {b}: correct the one that is wrong, by renaming the file or editing the title"),
                Side::Both,
            ));
        }
    }
}

/// Why a title lane that selected documents judged none of them.
fn judged_none(read: &TitleRead, selected: usize, path_source: &str, title: &str) -> String {
    let mut causes: Vec<String> = Vec::new();
    if read.path_read == 0 {
        causes.push(format!(
            "the path pattern /{path_source}/ read none of {selected} paths"
        ));
    }
    if read.titled == 0 {
        causes.push(format!("none of the {selected} documents has a title"));
    } else if read.title_read == 0 {
        causes.push(format!(
            "the title pattern /{title}/ read none of {} titles",
            read.titled
        ));
    }
    if causes.is_empty() {
        causes.push(format!(
            "the path pattern read {} and the title pattern {}, but none on the same document",
            read.path_read, read.title_read
        ));
    }
    format!(
        "selected {selected} documents, judged none: {}",
        causes.join("; ")
    )
}

/// `corpus/record-number-in-title` over one title lane, filtered; with how many it selected.
fn title_lane(w: &World, l: &TitleLane, items: &mut Vec<Value>) -> (Vec<Value>, usize) {
    let path_source = format!(
        r"(?:^|\/)(?<value>\d{{{}}})-[^/]*(?:\/[^/]+)?\.md$",
        l.digits
    );
    let (path_re, title_re) = (Re::built(&path_source, ""), Re::built(l.title, ""));
    let selector = match l.board {
        None => format!("reside in folder {}", l.folder),
        Some(board) => format!(
            "reside in folder {} and not (reside in file {board})",
            l.folder
        ),
    };
    let ctx = Ctx::new(
        format!(
            "that {selector} should agree with their path (/{path_source}/ and the title's /{}/)",
            l.title
        ),
        crate::rule_ids::corpus::RECORD_NUMBER_IN_TITLE,
        "a record names its number twice, in its file name and in its title, and the two drift",
        Some("rename the file or correct the title, so both carry the record's number"),
    );
    let folder = Glob::fixed(l.folder);
    let selected: Vec<&D> =
        w.ds.iter()
            .filter(|d| folder.is_match(&d.rel) && l.board != Some(d.rel.as_str()))
            .collect();
    let mut read = TitleRead::default();
    for d in &selected {
        read_title(l, (&path_re, &title_re, &path_source), d, &mut read, items);
    }
    let none_judged = read.judged == 0 && !selected.is_empty();
    let dead_path = none_judged && read.path_read == 0;
    let dead_title = none_judged && read.titled > 0 && read.title_read == 0;
    let mut base: Vec<Value> = read
        .found
        .iter()
        .filter(|f| !(f.3 == Side::Path && dead_path) && !(f.3 == Side::Title && dead_title))
        .map(|(d, at, message, _)| {
            md_violation(
                &ctx,
                &format!("{}:{at}", d.rel),
                &d.file,
                *at,
                message,
                Some(&d.text),
            )
        })
        .collect();
    if none_judged {
        base.push(kernel::declaration_violation(
            &ctx,
            &format!("agreeWithPath → /{path_source}/"),
            &judged_none(&read, selected.len(), &path_source, l.title),
            &selected[0].file,
            1,
        ));
    }
    if selected.is_empty() {
        base.push(kernel::zero_examined(&ctx));
    }
    (w.filters(base, &ctx), selected.len())
}

/// `corpus/record-number-in-title-lanes`, filtered: a numbered record in no title lane.
fn outside_title_lanes(w: &World) -> Vec<Value> {
    let ctx = Ctx::new(
        format!(
            "that are numbered records and not ({}) should not exist",
            TITLE_LANES
                .iter()
                .map(|l| format!("reside in folder {}", l.folder))
                .collect::<Vec<_>>()
                .join(" or ")
        ),
        crate::rule_ids::corpus::RECORD_NUMBER_IN_TITLE_LANES,
        "a numbered record in no title lane is never judged by corpus/record-number-in-title",
        Some(
            "add the record's lane to NUMBER_IN_TITLE_LANES in scripts/check-corpus.mjs, with the lane's title pattern",
        ),
    );
    let number = record_number_re();
    let adr = Re::fixed(r"^adr\/\d{3}-[^/]*\.md$", "");
    let folders: Vec<Glob> = TITLE_LANES.iter().map(|l| Glob::fixed(l.folder)).collect();
    let outside: Vec<Value> =
        w.ds.iter()
            .filter(|d| {
                (!record_number(&number, &d.rel).is_empty() || adr.test_str(&d.rel))
                    && !folders.iter().any(|f| f.is_match(&d.rel))
            })
            .map(|d| {
                md_violation(
                    &ctx,
                    &d.rel,
                    &d.file,
                    1,
                    &format!("{} should not exist", d.rel),
                    None,
                )
            })
            .collect();
    let outside_examined = outside.len();
    let outside = w.filters(outside, &ctx);
    w.part(
        "outside-title-lanes",
        &outside,
        outside_examined,
        outside_examined == 0,
    );
    outside
}

pub fn titles(w: &World) -> RuleOut {
    let mut items = Vec::new();
    let mut findings = Vec::new();
    let mut examined = Vec::new();
    for l in &TITLE_LANES {
        let (filtered, selected) = title_lane(w, l, &mut items);
        examined.push(selected);
        w.lane_part("title-lane", l.lane, &filtered, selected, false);
        findings.extend(filtered);
    }
    findings.extend(outside_title_lanes(w));
    w.group("numberInTitleFindings", &findings);
    let summary = line(
        "titles",
        &format!(
            "{} record(s) · {}",
            TITLE_LANES
                .iter()
                .zip(&examined)
                .map(|(l, n)| format!("{n} {}", l.lane))
                .collect::<Vec<_>>()
                .join(" · "),
            if findings.is_empty() {
                "✓ each record's number agrees in its file name and its title".to_string()
            } else {
                format!("✗ {} finding(s)", findings.len())
            }
        ),
    );
    RuleOut {
        items,
        findings,
        summary,
    }
}

// ---------- done ----------

struct DoneRule {
    id: &'static str,
    lane: &'static str,
    select: &'static str,
    header: bool,
    /// Each group's values and its folder glob; `None` is the `'rest'` group.
    groups: &'static [(&'static [&'static str], Option<&'static str>)],
}

/// The lanes of the done-folder rules, one receipt member each.
pub fn done_lanes() -> impl Iterator<Item = &'static str> {
    DONE_RULES.iter().map(|r| r.lane)
}

const DONE_RULES: [DoneRule; 3] = [
    DoneRule {
        id: crate::rule_ids::corpus::DONE_FOLDERS_HOLD_DONE_VALUES_PLANS,
        lane: "plans",
        select: "work/plans/completed/**",
        header: false,
        groups: &[
            (&["Draft", "Ready", "Open"], None),
            (&["Done"], Some("work/plans/completed/**")),
        ],
    },
    DoneRule {
        id: crate::rule_ids::corpus::DONE_FOLDERS_HOLD_DONE_VALUES_BUGS,
        lane: "bugs",
        select: "work/bugs/{fixed,rejected}/**",
        header: false,
        groups: &[
            (&["Draft", "Ready", "Parked"], None),
            (&["Fixed"], Some("work/bugs/fixed/**")),
            (&["Rejected"], Some("work/bugs/rejected/**")),
        ],
    },
    DoneRule {
        id: crate::rule_ids::corpus::DONE_FOLDERS_HOLD_DONE_VALUES_PROPOSALS,
        lane: "proposals",
        select: "work/proposals/{promoted,rejected}/**",
        header: true,
        groups: &[
            (&["Draft"], None),
            (&["Promoted"], Some("work/proposals/promoted/**")),
            (&["Rejected"], Some("work/proposals/rejected/**")),
        ],
    },
];

/// The paths of the documents the gate's corpus loaded, for `mdSelectorFault`.
fn loaded_paths<'a>(w: &World<'a>) -> Vec<&'a str> {
    w.ds.iter().map(|d| d.rel.as_str()).collect()
}

/// The gate's corpus has no `ignore`: no path is ignored.
fn not_ignored(_: &str) -> bool {
    false
}

/// One done-folder rule as it judges: its folders' globs, the groups whose folder is dead, the
/// `'rest'` group, its context and its field.
struct DoneJudge<'r> {
    r: &'r DoneRule,
    globs: Vec<Option<Glob>>,
    dead: HashSet<usize>,
    rest: Option<usize>,
    declared: Vec<&'static str>,
    explicit: Vec<&'static str>,
    ctx: Ctx,
    spec: FieldSpec,
}

/// What one selected document gave the rule: whether it was judged, and its value when no group
/// names it and it sits in no group's folder.
struct DoneJudged {
    judged: bool,
    unplaced: Option<String>,
}

impl DoneJudge<'_> {
    fn new(r: &DoneRule) -> DoneJudge<'_> {
        #[expect(
            clippy::expect_used,
            reason = "DONE_RULES names only lanes of the constant LANES"
        )]
        let lane = LANES.iter().find(|l| l.name == r.lane).expect("lane");
        DoneJudge {
            r,
            globs: r.groups.iter().map(|g| g.1.map(Glob::fixed)).collect(),
            dead: HashSet::new(),
            rest: r.groups.iter().position(|g| g.1.is_none()),
            declared: r.groups.iter().flat_map(|g| g.0.iter().copied()).collect(),
            explicit: r.groups.iter().filter_map(|g| g.1).collect(),
            ctx: Ctx::new(
                format!(
                    "that reside in folder {} should agree with their folder (State, folder → value)",
                    r.select
                ),
                r.id,
                &format!(
                    "a {} record in a done folder reads as closed, so its State must say so",
                    r.lane
                ),
                Some("move the record to the folder its State belongs in, or correct its State"),
            ),
            spec: FieldSpec::new(
                "State",
                &[Form::Bold],
                Some(lane.states),
                if r.header {
                    RegionKind::Header
                } else {
                    RegionKind::Whole
                },
                None,
            ),
        }
    }

    /// `prepare`: each group whose folder is dead (md's selector diagnosis first, then a glob that
    /// matches no path) or holds no document, as the rule's own findings; the dead ones kept.
    fn prepare(&mut self, w: &World, loaded: &[&str]) -> Vec<Value> {
        let mut reports: Vec<(String, String)> = Vec::new();
        for (at, (values, folder)) in self.r.groups.iter().enumerate() {
            let (Some(folder), Some(glob)) = (folder, &self.globs[at]) else {
                continue;
            };
            let name = values[0];
            // `deadGlob`: md's selector diagnosis first, then a glob that matches no path.
            let site = [(folder.to_string(), format!("{name}'s folder {folder}"))];
            let message = match corpus_rule::selector_fault_over(
                &site,
                loaded,
                w.files,
                &not_ignored,
            ) {
                Some(f) => format!("{name}'s folder {folder}: {}. {}", f.cause, f.remedy),
                None if w.files.iter().any(|p| glob.is_match(p)) => continue,
                None => format!(
                    "{name}'s folder {folder} matches no path in the corpus; if it is a typo, correct it; if the folder has no record yet, file the first one there, or leave the group out"
                ),
            };
            self.dead.insert(at);
            reports.push((format!("{name}'s folder {folder}"), message));
        }
        for (at, (values, _)) in self.r.groups.iter().enumerate() {
            let Some(glob) = &self.globs[at] else {
                continue;
            };
            if self.dead.contains(&at) || w.ds.iter().any(|d| glob.is_match(&d.rel)) {
                continue;
            }
            reports.push((
                format!("{}'s folders", values[0]),
                format!(
                    "{}'s folders hold no document in the corpus; the group judges nothing",
                    values[0]
                ),
            ));
        }
        reports
            .iter()
            .map(|(element, message)| {
                kernel::declaration_violation(
                    &self.ctx,
                    &format!("agreeWithFolder → {element}"),
                    message,
                    "",
                    0,
                )
            })
            .collect()
    }

    /// The last group whose values hold `raw` (apostrophes folded).
    fn owner_of(&self, raw: &str) -> Option<usize> {
        let key = fold_apostrophe(raw);
        let mut owner = None;
        for (at, (values, _)) in self.r.groups.iter().enumerate() {
            if values.iter().any(|v| fold_apostrophe(v) == key) {
                owner = Some(at);
            }
        }
        owner
    }
    fn belongs(&self, at: usize) -> String {
        match self.r.groups[at].1 {
            None => format!("belongs outside {}", self.explicit.join(", ")),
            Some(folder) => format!("belongs in {folder}"),
        }
    }
    fn folders_of(&self, at: usize) -> String {
        match self.r.groups[at].1 {
            None => format!("{}'s folders ('rest')", self.r.groups[at].0[0]),
            Some(_) => format!("{}'s folders", self.r.groups[at].0[0]),
        }
    }

    /// `judgeValue`: `None` where the rule does not judge (no group binds the folder or names the
    /// value, or the value's group is dead), else the finding when the value is in the wrong place.
    fn placed(
        &self,
        d: &D,
        bound: Option<usize>,
        owner: Option<usize>,
        occ: &crate::docs::Occ,
    ) -> Option<Option<String>> {
        let raw = &occ.value;
        match (bound, owner) {
            (None, None) => None,
            (None, Some(_)) => None, // value → folder is not this rule's direction
            (Some(_), None) => Some(Some(format!(
                "`{raw}` at line {} is none of the declared values ({}); fix the spelling, or add it to a group",
                occ.line,
                self.declared.join(", ")
            ))),
            (Some(b), Some(o)) if b == o => Some(None),
            (Some(_), Some(o)) if self.dead.contains(&o) => None,
            (Some(b), Some(o)) => Some(Some(format!(
                "wrong folder: `{raw}` ({}, line {}) {}; {} is in {}. Move it or change the value.",
                occ.label,
                occ.line,
                self.belongs(o),
                d.rel,
                self.folders_of(b)
            ))),
        }
    }

    /// One selected document: its State against the group its folder binds.
    fn judge(&self, w: &World, d: &D, items: &mut Vec<Value>, base: &mut Vec<Value>) -> DoneJudged {
        let mut out = DoneJudged {
            judged: false,
            unplaced: None,
        };
        let hits: Vec<usize> = (0..self.r.groups.len())
            .filter(|at| self.globs[*at].as_ref().is_some_and(|g| g.is_match(&d.rel)))
            .collect();
        if hits.len() > 1 {
            w.not_ported("done: two groups binding one folder");
            return out;
        }
        let bound = hits.first().copied().or(self.rest);
        let v = self.spec.verdict(&w.g, d, None);
        items.push(json!({ "rule": self.r.id, "file": d.rel, "value": v.occ.as_ref().map(|o| o.value.clone()) }));
        let mut push = |element: &str, at: usize, message: &str| {
            base.push(md_violation(&self.ctx, element, &d.file, at, message, None))
        };
        if let (true, Some(occ)) = (v.resolved, &v.occ) {
            let owner = self.owner_of(&occ.value);
            let element = format!("{}:{}", d.rel, occ.line);
            match self.placed(d, bound, owner, occ) {
                Some(finding) => {
                    out.judged = true;
                    if let Some(message) = finding {
                        push(&element, occ.line, &message);
                    }
                    for c in &v.causes {
                        push(&c.element, c.line, &c.message);
                    }
                }
                None => {
                    if bound.is_none() && owner.is_none() {
                        out.unplaced = Some(occ.value.clone());
                    }
                }
            }
        } else if v.causes.iter().any(|c| c.kind == CauseKind::Unreadable) {
            if bound.is_some() {
                for c in &v.causes {
                    push(&c.element, c.line, &c.message);
                }
            }
        } else if let Some(b) = bound {
            out.judged = true;
            for c in &v.causes {
                push(
                    &c.element,
                    c.line,
                    &format!(
                        "{} is in {} and has {}",
                        d.rel,
                        self.folders_of(b),
                        c.message
                    ),
                );
            }
        }
        out
    }
}

pub fn done(w: &World) -> RuleOut {
    let loaded = loaded_paths(w);
    let mut items = Vec::new();
    let mut findings = Vec::new();
    let mut examined = Vec::new();
    for r in &DONE_RULES {
        let mut rule = DoneJudge::new(r);
        let own = rule.prepare(w, &loaded);
        // `evaluate`
        let select = Glob::fixed(r.select);
        let selected: Vec<&D> = w.ds.iter().filter(|d| select.is_match(&d.rel)).collect();
        let mut base = Vec::new();
        let mut judged = 0usize;
        let mut unplaced: Vec<String> = Vec::new();
        let mut unplaced_count = 0usize;
        for d in &selected {
            let one = rule.judge(w, d, &mut items, &mut base);
            judged += usize::from(one.judged);
            if let Some(raw) = one.unplaced {
                unplaced_count += 1;
                if !unplaced.contains(&raw) {
                    unplaced.push(raw);
                }
            }
        }
        base.extend(own);
        if !selected.is_empty() && judged == 0 {
            let message = if unplaced_count > 0 {
                format!(
                    "{unplaced_count} selected documents carry values no group names ({}) and sit in no group's folders: declare them in a 'rest' group, or select a folder a group binds",
                    unplaced.join(", ")
                )
            } else {
                format!(
                    "selected {} documents, judged none: the field read no value (check its label, forms or region)",
                    selected.len()
                )
            };
            base.push(kernel::declaration_violation(
                &rule.ctx,
                "agreeWithFolder → State",
                &message,
                "",
                0,
            ));
        }
        if selected.is_empty() {
            base.push(kernel::zero_examined(&rule.ctx));
        }
        examined.push(selected.len());
        let filtered = w.filters(base, &rule.ctx);
        w.lane_part("done", r.lane, &filtered, selected.len(), false);
        findings.extend(filtered);
    }
    w.group("doneFolderViolations", &findings);
    let summary = line(
        "done",
        &format!(
            "{} record(s) in done folders · {}",
            DONE_RULES
                .iter()
                .zip(&examined)
                .map(|(r, n)| format!("{n} {}", r.lane))
                .collect::<Vec<_>>()
                .join(" · "),
            if findings.is_empty() {
                "✓ each holds its folder's value".to_string()
            } else {
                format!("✗ {} finding(s)", findings.len())
            }
        ),
    );
    RuleOut {
        items,
        findings,
        summary,
    }
}

#[cfg(test)]
mod selector_fault_tests {
    use super::*;
    use std::cell::RefCell;

    /// The gate's rules over a corpus that loaded `loaded` (path, text) from a repository holding
    /// `files`.
    fn with_world<T>(loaded: &[(&str, &str)], files: &[&str], run: impl FnOnce(&World) -> T) -> T {
        let root = "/repo";
        let ds: Vec<D> = loaded
            .iter()
            .map(|(rel, text)| {
                let (tree, _, not_read) = crate::cmd::corpus::parse_once(text);
                D::new(root, rel, false, text, tree, not_read)
            })
            .collect();
        let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
        let w = World {
            root,
            files: &files,
            ds: &ds,
            docs: &[],
            extracted: &[],
            g: crate::fields::Grammar::new(),
            texts: kernel::Texts {
                root,
                loaded: HashMap::new(),
            },
            not_ported: RefCell::new(Vec::new()),
            parts: RefCell::new(Vec::new()),
            groups: RefCell::new(HashMap::new()),
        };
        run(&w)
    }

    const CLOSED: &str = crate::rule_ids::corpus::CLOSED_RECORDS_SIT_IN_DONE_FOLDERS;
    const UNLOADED: &str = "the repository holds 1 Markdown files under it that the corpus did not load (first: `work/plans/0001-x.md`)";
    const ROOTS_REMEDY: &str = "The corpus's `roots` do not include 1 Markdown files this glob names (first: `work/plans/0001-x.md`). Add the folder to `roots`, or narrow the glob to folders under them.";

    /// `corpus/closed-records-sit-in-done-folders` examined nothing because the plans lane's root
    /// names Markdown the corpus did not load: the kernel's selector-fault finding, not a decline.
    #[test]
    fn closed_reports_the_selector_fault_of_an_unloaded_lane_root() {
        with_world(
            &[("docs/a.md", "# A\n")],
            &["docs/a.md", "work/plans/0001-x.md"],
            |w| {
                let out = closed(w);
                assert!(w.not_ported.borrow().is_empty(), "{:?}", w.not_ported);
                assert_eq!(out.findings.len(), 1, "{:?}", out.findings);
                let f = &out.findings[0];
                assert_eq!(
                    f["message"],
                    format!(
                        "This absence rule examined nothing because its selector resideInFolder(\"work/plans/**\") is broken: {UNLOADED}. It has not been enforcing anything. Correct the selector; do not delete the rule."
                    )
                );
                assert_eq!(f["suggestion"], ROOTS_REMEDY);
                assert_eq!(f["ruleId"], CLOSED);
                assert_eq!(f["element"], CLOSED);
                assert_eq!(f["bypassFilters"], true);
                let parts = w.parts.borrow();
                assert!(
                    !parts[0].2.declared_empty,
                    "not declared empty beside a fault"
                );
            },
        );
    }

    /// A lane root that names nothing in the repository is never a fault (bug 0355's ruling), and
    /// one that names a loaded document is not either.
    #[test]
    fn closed_finds_no_fault_where_the_lane_roots_load_or_name_nothing() {
        with_world(
            &[("work/plans/0001-x.md", "# 0001\n\n- **State:** Open\n")],
            &["work/plans/0001-x.md"],
            |w| {
                let out = closed(w);
                assert!(out.findings.is_empty(), "{:?}", out.findings);
                assert!(w.not_ported.borrow().is_empty(), "{:?}", w.not_ported);
                assert!(w.parts.borrow()[0].2.declared_empty);
            },
        );
    }

    /// `agreeWithFolder`'s `deadGlob`: a group's folder that names only unloaded Markdown is dead,
    /// with md's selector diagnosis as its cause.
    #[test]
    fn done_reports_a_group_folder_that_names_only_unloaded_markdown() {
        with_world(
            &[("docs/a.md", "# A\n")],
            &[
                "docs/a.md",
                "work/plans/0001-x.md",
                "work/plans/completed/0002-y.md",
            ],
            |w| {
                let out = done(w);
                assert!(w.not_ported.borrow().is_empty(), "{:?}", w.not_ported);
                let messages: Vec<&str> = out
                    .findings
                    .iter()
                    .filter(|f| {
                        f["ruleId"] == crate::rule_ids::corpus::DONE_FOLDERS_HOLD_DONE_VALUES_PLANS
                    })
                    .filter_map(|f| f["message"].as_str())
                    .collect();
                let unloaded = "the repository holds 1 Markdown files under it that the corpus did not load (first: `work/plans/completed/0002-y.md`)";
                let remedy = "The corpus's `roots` do not include 1 Markdown files this glob names (first: `work/plans/completed/0002-y.md`). Add the folder to `roots`, or narrow the glob to folders under them.";
                assert!(
                    messages.contains(
                        &format!("Done's folder work/plans/completed/**: {unloaded}. {remedy}")
                            .as_str()
                    ),
                    "{messages:?}"
                );
            },
        );
    }
}

//! eess-md's `docs()` (`builders/docs.ts`): the rule builder over a corpus's documents, its
//! predicates (`resideInFolder`, `resideInFile`, `haveNameMatching`, `haveSection`, `haveTitle`,
//! `areFrozen`, `areLive`, `predicateHaveSection`, `predicates/document.ts`) and conditions
//! (`haveSection`, `haveTable`, `haveTitle`, `notExist`, `conditions/structure.ts`). The run is
//! `corpus_rule.rs`'s, the terminal `builder.rs`'s.
use crate::num::usize_of;
use std::rc::Rc;

use eess_kernel::glob::Glob;
use eess_kernel::words::Language;

use crate::agree_rule::{FolderAgreement, HaveField, PathAgreement};
use crate::builder::{Ctx, Found, Receipt, RunError, md_violation};
use crate::corpus_rule::{
    self, Chain, Cond, GlobTree, Leaf, M, NameOf, Pat, Pred, Run, SectionDecl,
};
use crate::host::Host;
use crate::lift::Satisfying;
use crate::link_rule::MdCorpus;
use crate::model::{self, NotesQuery};
use serde_json::Value;

/// A document predicate of eess-md's.
#[derive(Clone)]
pub enum DocLeaf {
    /// `resideInFolder(glob)` (`folder` true) or `resideInFile(glob)`.
    Located {
        folder: bool,
        glob: String,
        m: Rc<Glob>,
    },
    NameMatching(Pat),
    /// `haveSection(name, { depth })` before `.should()`, and `predicateHaveSection`.
    HaveSection {
        name: NameOf,
        depth: Option<u64>,
    },
    /// `haveTitle(name?)` before `.should()`.
    Titled(Option<NameOf>),
    Frozen,
    Live,
    /// `haveField(spec)` before `.should()`, and `predicateHaveField`.
    HaveField(Rc<HaveField>),
    /// `haveSection(name, { satisfying })` before `.should()`.
    Satisfying(Rc<Satisfying>),
    /// A hand-written predicate, evaluated by the host (`host.rs`).
    Host(Rc<HostLeaf>),
}

/// A hand-written predicate the host evaluates: its id in the plan, its description, and, once
/// bound before the run, the host's answer for every document of the corpus.
pub struct HostLeaf {
    pub id: u64,
    pub description: String,
    /// Whether it has `undecided` (the plan's `undecided`, finding 5665).
    pub undecided: bool,
    /// Whether its `undecided` is present, if not truthy (`null`, `false`: the plan's `undecided`
    /// is `false`), which `inDocuments(p)` reads (`p.undecided === undefined`, finding 5714).
    pub defined: bool,
    /// The host's answers bound before the run, by document, and how they were asked
    /// (`host::Reading::asked`): a reader that asks otherwise asks the host (finding 5738).
    pub values: std::cell::RefCell<Option<(&'static str, Vec<crate::host::Answer>)>>,
    /// The predicate of an `inDocuments` lift: the host keeps its answers per document, as the
    /// lift's memo does (`host::Asked::Documents`).
    pub memo: std::cell::Cell<bool>,
    /// The predicate of an `inDocuments` lift that has no `undecided`, whose `test()` refuses a
    /// cause and ends the rule: no document after it is asked (`host::Asked::Documents`, finding
    /// 5849).
    pub refuses: std::cell::Cell<bool>,
}

impl HostLeaf {
    /// The predicate's answer for document `d`: bound before the run, or asked when the rule
    /// reaches the document (the rule is read again once the host has answered).
    fn judge(&self, c: &MdCorpus, d: usize) -> M {
        // Bound as the selection asks it; a reader that asks otherwise asks the host (finding 5738).
        let asked = crate::host::current_reading().asked();
        let bound = self
            .values
            .borrow()
            .as_ref()
            .filter(|(how, _)| *how == asked)
            .and_then(|(_, v)| v.get(d).cloned());
        if let Some(answer) = bound {
            return crate::host::read(answer);
        }
        let asked = crate::host::Asked::Documents {
            memo: self.memo.get(),
            refuses: self.refuses.get(),
        };
        crate::host::HostPred::registered(self.id, asked)
            .want(&c.docs[d].rel)
            .unwrap_or(M::Pending)
    }
}

impl std::fmt::Debug for DocLeaf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", Leaf::<usize>::description(self))
    }
}

impl DocLeaf {
    /// A glob this reader cannot compile is an error naming it.
    pub fn located(folder: bool, glob: &str) -> Result<DocLeaf, String> {
        Ok(DocLeaf::Located {
            folder,
            glob: glob.to_string(),
            m: Rc::new(corpus_rule::picomatch(glob)?),
        })
    }
}

fn at_depth(depth: Option<u64>) -> String {
    depth.map_or(String::new(), |d| format!(" at depth {d}"))
}

fn basename(rel: &str) -> &str {
    &rel[rel.rfind('/').map_or(0, |i| i + 1)..]
}

/// `titleFault`
pub fn title_fault(c: &MdCorpus, d: usize, name: Option<&NameOf>) -> Option<String> {
    let name = name.map(NameOf::name);
    model::title_fault(&c.models[d], name.as_ref(), c.not_read[d].as_ref())
}

/// `hasSection`
pub fn has_section(c: &MdCorpus, d: usize, name: &NameOf, depth: Option<u64>) -> bool {
    c.models[d].sections.iter().any(|s| {
        depth.is_none_or(|k| s.depth == k) && c.models[d].answers(&s.name, |n| name.matches(n))
    })
}

impl Leaf<usize> for DocLeaf {
    fn description(&self) -> String {
        match self {
            DocLeaf::Located {
                folder: true, glob, ..
            } => format!("reside in folder {glob}"),
            DocLeaf::Located {
                folder: false,
                glob,
                ..
            } => format!("reside in file {glob}"),
            DocLeaf::NameMatching(p) => format!("have name matching {}", p.written()),
            DocLeaf::HaveSection { name, depth } => {
                format!("have section \"{}\"{}", name.written(), at_depth(*depth))
            }
            DocLeaf::Titled(None) => "have a title".to_string(),
            DocLeaf::Titled(Some(n)) => format!("have the title \"{}\"", n.written()),
            DocLeaf::Frozen => "are frozen".to_string(),
            DocLeaf::Live => "are live".to_string(),
            DocLeaf::HaveField(h) => h.description(),
            DocLeaf::Satisfying(h) => h.description(),
            DocLeaf::Host(h) => h.description.clone(),
        }
    }
    fn judge(&self, c: &MdCorpus, &d: &usize) -> M {
        M::of(match self {
            DocLeaf::Host(h) => return h.judge(c, d),
            DocLeaf::Satisfying(h) => return h.membership(c, d),
            DocLeaf::HaveField(h) => return h.membership(c, d),
            DocLeaf::Located { m, .. } => m.is_match(&c.docs[d].rel),
            DocLeaf::NameMatching(p) => p.test(basename(&c.docs[d].rel)),
            DocLeaf::HaveSection { name, depth } => has_section(c, d, name, *depth),
            DocLeaf::Titled(n) => title_fault(c, d, n.as_ref()).is_none(),
            DocLeaf::Frozen => c.frozen[d],
            DocLeaf::Live => !c.frozen[d],
        })
    }
    fn globs(&self) -> Option<GlobTree> {
        match self {
            DocLeaf::Located { glob, .. } => Some(GlobTree::site(glob)),
            _ => None,
        }
    }
    /// `predicateHaveField` can be undecided; `haveSection(name, { satisfying })` when its
    /// predicate can; a hand-written one as the host says (finding 5665).
    fn can_be_undecided(&self) -> bool {
        match self {
            DocLeaf::HaveField(_) => true,
            DocLeaf::Satisfying(s) => corpus_rule::undecided_defined(&s.p),
            DocLeaf::Host(h) => h.undecided,
            _ => false,
        }
    }
    fn undecided_defined(&self) -> bool {
        match self {
            DocLeaf::Host(h) => h.defined,
            DocLeaf::Satisfying(s) => corpus_rule::undecided_defined(&s.p),
            _ => self.can_be_undecided(),
        }
    }
    fn origin_label(&self) -> Option<String> {
        match self {
            DocLeaf::Located { folder, glob, .. } => Some(format!(
                "{}(\"{glob}\")",
                if *folder {
                    "resideInFolder"
                } else {
                    "resideInFile"
                }
            )),
            _ => None,
        }
    }
    fn sections(&self) -> Option<Vec<SectionDecl>> {
        match self {
            DocLeaf::HaveSection { name, depth } => Some(vec![SectionDecl {
                name: name.clone(),
                depth: *depth,
            }]),
            DocLeaf::HaveField(h) => h.field.region.clone().map(|r| vec![r]),
            DocLeaf::Satisfying(h) => Some(h.declarations(true)),
            _ => None,
        }
    }
}

/// A document condition of eess-md's.
#[derive(Clone)]
pub enum DocCond {
    /// A hand-written condition whose `evaluate` is `() => []`, stood in for by its text.
    Empty(String),
    /// `beUniqueBy(key, what)` with a key that reads one property of the document (`stand_in.rs`).
    UniqueBy {
        prop: DocProp,
        what: String,
    },
    /// `beUniqueBy(key, what)` with the caller's own key, called back on each document.
    UniqueByHost {
        key: Rc<crate::host::HostCall>,
        what: String,
    },
    HaveSection {
        name: NameOf,
        depth: Option<u64>,
    },
    HaveTable {
        section: Option<NameOf>,
        columns: Vec<Pat>,
    },
    HaveTitle(Option<NameOf>),
    NotExist,
    HaveField(Rc<HaveField>),
    Folder(Rc<FolderAgreement>),
    Path(Rc<PathAgreement>),
    Satisfying(Rc<Satisfying>),
    /// `haveTableRowsSatisfying({ section, columns, row })` with one of the preset's row checks.
    TableRows(Rc<TableRows>),
    /// A hand-written condition, evaluated by the host over the selection (`host.rs`).
    Host {
        id: u64,
        description: String,
        /// Marked as asserting cardinality (`marksAssertsCardinality`), as `notExist()` is.
        cardinality: bool,
    },
}

/// A document's text-valued property, as a stood-in key reads it.
#[derive(Clone, Copy, Debug)]
pub enum DocProp {
    RelPath,
    File,
    Text,
}

impl DocProp {
    pub fn of(name: &str) -> Option<DocProp> {
        Some(match name {
            "relPath" => DocProp::RelPath,
            "file" => DocProp::File,
            "text" => DocProp::Text,
            _ => return None,
        })
    }
    fn read(self, c: &MdCorpus, d: usize) -> String {
        match self {
            DocProp::RelPath => c.docs[d].rel.clone(),
            DocProp::File => c.file(d),
            DocProp::Text => c.docs[d].text.to_string(),
        }
    }
}

/// A row check of `adrEnforcement`'s (`rules/adr.ts`): the row's tier, or the files its mechanism
/// cites.
#[derive(Clone, Debug)]
pub enum RowCheck {
    Tier(Vec<u64>),
    Citations,
    /// The caller's own `row`, called back on each row's view (`MdRow`), its messages what it
    /// returned (`host.rs`).
    Host(Rc<HostRow>),
}

/// The caller's own `row` of `haveTableRowsSatisfying`, and how a refusal of what it answered
/// names it to its author.
#[derive(Debug)]
pub struct HostRow {
    pub call: Rc<crate::host::HostCall>,
    /// The step as the rule's host writes it (`haveTableRowsSatisfying`,
    /// `have_table_rows_satisfying`).
    pub step: String,
    /// The language the function is written in: a value it answered is shown in its words.
    pub language: Language,
}

/// What the caller's `row` answered for a row, as the row's faults: a list of texts, an empty one
/// for a row that is as it should be. `Err`: what it answered that is none, as a refusal shows it
/// (bug 1112). An answer of another kind is never "no fault": the row would pass unjudged.
fn faults(answer: &Value, language: Language) -> Result<Vec<String>, String> {
    let Value::Array(members) = answer else {
        return Err(crate::host::shown(answer, language));
    };
    members
        .iter()
        .map(|member| {
            member.as_str().map(str::to_string).ok_or_else(|| {
                format!("a list that holds {}", crate::host::shown(member, language))
            })
        })
        .collect()
}

/// `haveTableRowsSatisfying(opts)`
#[derive(Debug)]
pub struct TableRows {
    pub section: Option<NameOf>,
    /// `ColumnSpec`: each role and its column pattern, in order.
    pub columns: Vec<(String, Pat)>,
    pub row: RowCheck,
}

impl TableRows {
    /// The row's messages. `row` is the row as `matchTableRows` gives it in document `d`.
    fn problems(
        &self,
        c: &MdCorpus,
        d: usize,
        row: &serde_json::Value,
        cells: &[String],
    ) -> Vec<String> {
        let get = &row["get"];
        let clause = cells.first().map_or("", String::as_str);
        let cell = |role: &str| get[role].as_str().unwrap_or("").to_string();
        match &self.row {
            // Not while this reading waits for another answer: the selection may not be the one
            // eess-md hands the condition (finding 4696); the rule is read again.
            RowCheck::Host(_) if crate::host::pending() => Vec::new(),
            RowCheck::Host(f) => {
                let Some(view) = crate::rows_rule::view(c, d, row) else {
                    return Vec::new();
                };
                // Not answered yet: the row is asked of, and the rule is read again.
                let Some(answer) = f.call.want_as_written(&view) else {
                    return Vec::new();
                };
                faults(&answer, f.language).unwrap_or_else(|answered| {
                    crate::host::decline(format!(
                        "value-not-data: {step}()'s `row` answered {answered} for row {at} of the table in {rel}. It answers a list of texts, one for each fault of the row, and an empty list for a row that is as it should be. An answer of another kind is not read as no fault, since the row would pass without having been judged: correct the function.",
                        step = f.step,
                        at = row["rowIndex"].as_u64().unwrap_or(0) + 1,
                        rel = c.docs[d].rel,
                    ));
                    Vec::new()
                })
            }
            RowCheck::Tier(tiers) => {
                let tier = cell("tier");
                let digit = tier
                    .chars()
                    .find(|c| ('1'..='5').contains(c))
                    .and_then(|c| c.to_digit(10))
                    .map(u64::from);
                if digit.is_some_and(|d| tiers.contains(&d)) {
                    Vec::new()
                } else {
                    vec![format!(
                        "clause \"{clause}\" has no valid tier (1–5): got \"{tier}\""
                    )]
                }
            }
            RowCheck::Citations => {
                let re = crate::re::Re::fixed(r"`([A-Za-z0-9_./-]+\.[A-Za-z0-9]+)`", "g");
                let mech = crate::re::units(&cell("mechanism"));
                let mut out = Vec::new();
                let mut at = 0;
                while at <= mech.len() {
                    let Some(m) = re.exec(&mech, at) else { break };
                    at = if m.end == m.start { m.end + 1 } else { m.end };
                    let Some(Some((a, b))) = m.groups.first() else {
                        continue;
                    };
                    let p = crate::re::string(&mech[*a..*b]);
                    if crate::adr::names_a_file(&p) && !c.files.contains(&p) {
                        out.push(format!("clause \"{clause}\" cites missing file `{p}`"));
                    }
                }
                out
            }
        }
    }
}

impl std::fmt::Debug for DocCond {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.description())
    }
}

/// `columnsText`
fn columns_text(columns: &[Pat]) -> String {
    columns
        .iter()
        .map(Pat::written)
        .collect::<Vec<_>>()
        .join(", ")
}

impl Cond for DocCond {
    fn description(&self) -> String {
        match self {
            DocCond::Empty(d) => d.clone(),
            DocCond::UniqueBy { what, .. } | DocCond::UniqueByHost { what, .. } => {
                format!("be unique by {what}")
            }
            DocCond::HaveSection { name, depth } => {
                format!("have section \"{}\"{}", name.written(), at_depth(*depth))
            }
            DocCond::HaveTable { section, columns } => {
                format!(
                    "have a table with columns {}{}",
                    columns_text(columns),
                    section
                        .as_ref()
                        .filter(|s| s.is_truthy())
                        .map_or(String::new(), |s| format!(
                            " in section \"{}\"",
                            s.written()
                        ))
                )
            }
            DocCond::HaveTitle(None) => "have a title".to_string(),
            DocCond::HaveTitle(Some(n)) => format!("have the title \"{}\"", n.written()),
            DocCond::NotExist => "not exist".to_string(),
            DocCond::HaveField(h) => h.description(),
            DocCond::Folder(a) => a.description(),
            DocCond::Path(a) => a.description(),
            DocCond::Satisfying(h) => h.description(),
            DocCond::TableRows(_) => "have table rows satisfying the row validator".to_string(),
            DocCond::Host { description, .. } => description.clone(),
        }
    }
    fn sections(&self) -> Option<Vec<SectionDecl>> {
        match self {
            DocCond::HaveField(h) => h.field.region.clone().map(|r| vec![r]),
            DocCond::Satisfying(h) => Some(h.declarations(h.depth.is_some())),
            DocCond::HaveSection {
                name,
                depth: Some(k),
            } => Some(vec![SectionDecl {
                name: name.clone(),
                depth: Some(*k),
            }]),
            _ => None,
        }
    }
    fn not_exist(&self) -> bool {
        matches!(
            self,
            DocCond::NotExist
                | DocCond::Host {
                    cardinality: true,
                    ..
                }
        )
    }
}

/// `missing section` with the notes of the headings that do not count, which it cites.
fn missing_section(c: &MdCorpus, d: usize, name: &NameOf, depth: Option<u64>, ctx: &Ctx) -> Found {
    let notes = model::heading_notes(
        &c.models[d],
        &NotesQuery {
            name: name.name(),
            depth,
            from: None,
            to: None,
        },
    );
    let notes: Vec<&serde_json::Value> = notes.as_array().into_iter().flatten().collect();
    let text: String = notes
        .iter()
        .map(|n| format!("; {}", n["note"].as_str().unwrap_or("")))
        .collect();
    let mut f = md_violation(
        ctx,
        &c.docs[d].rel,
        &c.file(d),
        1,
        &format!(
            "missing section \"{}\"{}{text}",
            name.written(),
            at_depth(depth)
        ),
        Some(&c.docs[d].text),
        None,
    );
    f.cites = notes
        .iter()
        .map(|n| usize_of(n["line"].as_u64().unwrap_or(0)))
        .collect();
    f
}

/// `Condition.evaluate` for a document condition.
pub fn evaluate(cond: &DocCond, c: &MdCorpus, docs: &[usize], ctx: &Ctx) -> Vec<Found> {
    evaluate_with(cond, c, docs, ctx, None, &std::cell::RefCell::new(None))
}

/// `beUniqueBy(key, what)` over the selected documents, each keyed by `key`.
fn unique_by_findings(
    c: &MdCorpus,
    docs: &[usize],
    ctx: &Ctx,
    what: &str,
    key: impl Fn(&usize) -> String,
) -> Vec<Found> {
    eess_kernel::unique_by::unique_by(
        docs,
        key,
        |&d| c.docs[d].rel.clone(),
        |&d| format!("{}:1", c.docs[d].rel),
        what,
        None,
    )
    .into_iter()
    .map(|(i, message)| {
        md_violation(
            ctx,
            &c.docs[docs[i]].rel,
            &c.file(docs[i]),
            1,
            &message,
            None,
            None,
        )
    })
    .collect()
}

/// `haveTable({ section, columns })` on document `d`: a finding unless a table (in the section,
/// when one is named) has every column.
fn have_table(
    c: &MdCorpus,
    d: usize,
    (section, columns): (Option<&NameOf>, &[Pat]),
    ctx: &Ctx,
) -> Option<Found> {
    let candidates: Vec<&model::Table> = c.models[d]
        .tables
        .iter()
        .filter(|t| {
            section.is_none_or(|s| {
                t.section_path
                    .iter()
                    .any(|h| c.models[d].answers(h, |n| s.matches(n)))
            })
        })
        .collect();
    if candidates.iter().any(|t| {
        columns
            .iter()
            .all(|col| t.header.iter().any(|h| col.test(h)))
    }) {
        return None;
    }
    let line = candidates.first().map_or(1, |t| usize_of(t.line));
    let message = format!(
        "no table with the required columns ({}){}",
        columns_text(columns),
        section
            .filter(|s| s.is_truthy())
            .map_or(String::new(), |s| format!(
                " in section \"{}\"",
                s.written()
            ))
    );
    Some(md_violation(
        ctx,
        &c.docs[d].rel,
        &c.file(d),
        line,
        &message,
        Some(&*c.docs[d].text),
        None,
    ))
}

/// `haveTableRowsSatisfying` on document `d`: each problem the caller's `row` (or the rule's own
/// check) finds in a row of the first table with the columns.
///
/// Each row is read apart from the others (`apart`): a row the host has not answered for does not
/// keep the next from being asked of, so one round asks of every row of every document (bug 1111).
fn table_row_findings(
    c: &MdCorpus,
    d: usize,
    t: &TableRows,
    ctx: &Ctx,
    apart: &mut crate::host::Apart,
) -> Vec<Found> {
    let rel = &c.docs[d].rel;
    let q = model::RowsQuery {
        section: t.section.as_ref().map(NameOf::name),
        columns: t
            .columns
            .iter()
            .map(|(r, p)| (r.clone(), p.recompiled(&p.source, &p.flags)))
            .collect(),
        first: true,
    };
    let mut out = Vec::new();
    for row in model::table_rows(&c.models[d], &q)
        .as_array()
        .into_iter()
        .flatten()
    {
        let cells: Vec<String> = row["cells"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(str::to_string))
            .collect();
        let index = row["rowIndex"].as_u64().unwrap_or(0);
        let line = c.models[d]
            .tables
            .get(usize_of(row["table"].as_u64().unwrap_or(0)))
            .map_or(1, |x| usize_of(x.line));
        let element = format!(
            "{rel} ({}row {})",
            t.section
                .as_ref()
                .filter(|s| s.is_truthy())
                .map_or(String::new(), |s| format!("{} ", s.written())),
            index + 1
        );
        apart.next();
        for message in t.problems(c, d, row, &cells) {
            out.push(md_violation(
                ctx,
                &element,
                &c.file(d),
                line,
                &message,
                Some(&*c.docs[d].text),
                None,
            ));
        }
    }
    out
}

/// [`evaluate`], with the host that evaluates a hand-written condition; what it could not answer
/// is left in `failed`.
pub fn evaluate_with(
    cond: &DocCond,
    c: &MdCorpus,
    docs: &[usize],
    ctx: &Ctx,
    host: Option<&Host>,
    failed: &std::cell::RefCell<Option<String>>,
) -> Vec<Found> {
    if let DocCond::UniqueByHost { key, what } = cond {
        // The caller's key, called back once per document; what it returned is the group.
        let args: Vec<Value> = docs
            .iter()
            .map(|&d| serde_json::json!({ "$document": c.docs[d].rel }))
            .collect();
        if let Err(e) = key.prefetch(host, &args) {
            failed.replace(Some(match e {
                RunError::Unsupported(w) | RunError::Config(w) => w,
            }));
            return Vec::new();
        }
        return unique_by_findings(c, docs, ctx, what, |&d| {
            key.known(&serde_json::json!({ "$document": c.docs[d].rel }))
                .unwrap_or_default()
                .to_string()
        });
    }
    if let DocCond::Path(a) = cond
        && let Err(e) = a.prefetch(c, docs, host)
    {
        failed.replace(Some(match e {
            RunError::Unsupported(w) | RunError::Config(w) => w,
        }));
        return Vec::new();
    }
    if let DocCond::Host { id, .. } = cond {
        let Some(host) = host else {
            failed.replace(Some(
                "a hand-written condition, and no host to evaluate it".into(),
            ));
            return Vec::new();
        };
        let elements: Vec<Value> = docs
            .iter()
            .map(|&d| Value::String(c.docs[d].rel.clone()))
            .collect();
        return match host.evaluate(*id, &elements, ctx) {
            Ok(found) => found,
            Err(e) => {
                failed.replace(Some(e));
                Vec::new()
            }
        };
    }
    if let DocCond::TableRows(t) = cond {
        let mut apart = crate::host::Apart::begin();
        return docs
            .iter()
            .flat_map(|&d| table_row_findings(c, d, t, ctx, &mut apart))
            .collect();
    }
    let mut out = Vec::new();
    for &d in docs {
        let rel = &c.docs[d].rel;
        let text = Some(&*c.docs[d].text);
        match cond {
            DocCond::Empty(_) | DocCond::UniqueBy { .. } | DocCond::UniqueByHost { .. } => {}
            DocCond::HaveSection { name, depth } => {
                if !has_section(c, d, name, *depth) {
                    out.push(missing_section(c, d, name, *depth, ctx));
                }
            }
            DocCond::HaveTable { section, columns } => {
                out.extend(have_table(c, d, (section.as_ref(), columns), ctx));
            }
            DocCond::HaveTitle(name) => {
                if let Some(fault) = title_fault(c, d, name.as_ref()) {
                    let line = c.models[d].sections.first().map_or(1, |s| usize_of(s.line));
                    out.push(md_violation(ctx, rel, &c.file(d), line, &fault, text, None));
                }
            }
            DocCond::NotExist => out.push(md_violation(
                ctx,
                rel,
                &c.file(d),
                1,
                &format!("{rel} should not exist"),
                None,
                None,
            )),
            DocCond::HaveField(_)
            | DocCond::TableRows(_)
            | DocCond::Folder(_)
            | DocCond::Path(_)
            | DocCond::Satisfying(_)
            | DocCond::Host { .. } => {}
        }
    }
    match cond {
        DocCond::UniqueBy { prop, what } => {
            unique_by_findings(c, docs, ctx, what, |&d| prop.read(c, d))
        }
        DocCond::HaveField(h) => h.evaluate(c, docs, ctx),
        DocCond::Folder(a) => a.evaluate(c, docs, ctx),
        DocCond::Path(a) => a.evaluate(c, docs, ctx),
        DocCond::Satisfying(h) => h.evaluate(c, docs, ctx, &|d| {
            missing_section(c, d, &h.name, h.depth, ctx)
        }),
        _ => out,
    }
}

/// `docs(corpus)` and its chain.
pub type DocRule = Chain<DocLeaf, DocCond>;

/// `.violations()`
pub fn violations(rule: &DocRule, c: &MdCorpus) -> Result<Receipt, RunError> {
    violations_with(rule, c, None)
}

/// Asks the host about every document of the corpus for the rule's first predicate, when it is a
/// hand-written one: eess-md hands it every document. Any other hand-written predicate (a later
/// one, one inside `and`/`or`/`not` or a lift) is asked about a document when the rule reaches it.
pub(crate) fn bind_hosts(
    rule: &DocRule,
    c: &MdCorpus,
    host: Option<&Host>,
) -> Result<(), RunError> {
    let Some(Pred::Leaf(DocLeaf::Host(h))) = rule.preds.first() else {
        return Ok(());
    };
    if h.values.borrow().is_some() {
        return Ok(());
    }
    let paths: Vec<String> = c.docs.iter().map(|d| d.rel.clone()).collect();
    let answers = crate::host::HostPred::registered(
        h.id,
        crate::host::Asked::Documents {
            memo: false,
            refuses: false,
        },
    );
    // Asked as the selection reads its own predicates (`partition`, finding 5713).
    let _reading = crate::host::reading_of(rule.preds.iter().any(Pred::can_be_undecided::<usize>));
    let read = crate::host::current_reading();
    answers.fill(host, read, &paths)?;
    let values = paths
        .iter()
        .map(|p| {
            let answer = answers.known_as_given(p);
            answer.unwrap_or(crate::host::Answer::M(M::Throws))
        })
        .collect();
    h.values.replace(Some((read.asked(), values)));
    Ok(())
}

/// [`violations`], with the host that evaluates the rule's hand-written functions.
pub fn violations_with(
    rule: &DocRule,
    c: &MdCorpus,
    host: Option<&Host>,
) -> Result<Receipt, RunError> {
    bind_hosts(rule, c, host)?;
    // The agreements start before the run (`prepare`, with its refusals) and report after it.
    for cond in &rule.conds {
        match cond {
            DocCond::Folder(a) => a.start(c)?,
            DocCond::Path(a) => a.start(),
            _ => {}
        }
    }
    let own = |ctx: &Ctx, _: &Receipt| -> (Vec<Found>, usize) {
        let found = rule
            .conds
            .iter()
            .flat_map(|cond| match cond {
                DocCond::Folder(a) => a.findings(ctx),
                DocCond::Path(a) => a.findings(c, ctx),
                _ => Vec::new(),
            })
            .collect();
        (found, 0)
    };
    // `visibleDocuments`: what the rule's own predicates select, but those that read a section name.
    let reading: Vec<&Pred<DocLeaf>> = rule
        .preds
        .iter()
        .filter(|p| p.leaf().is_none_or(|l| l.sections().is_none()))
        .collect();
    let all: Vec<usize> = (0..c.docs.len()).collect();
    let visible = corpus_rule::partition(c, &all, &reading).0;
    let locate = |&d: &usize| (d, 1usize);
    let run = Run {
        elements: all,
        noun: "documents",
        locate: &locate,
        visible: Some(visible),
        own_sections: Vec::new(),
        miss_reason: "this rule does not read it",
        extra: Some(&own),
    };
    let failed = std::cell::RefCell::new(None);
    let receipt = corpus_rule::violations(rule, c, &run, &|cond, docs, ctx| {
        evaluate_with(cond, c, docs, ctx, host, &failed)
    })?;
    match failed.into_inner() {
        Some(why) => Err(RunError::Unsupported(why)),
        None => Ok(receipt),
    }
}

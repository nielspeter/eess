//! eess-md's `sections()` (`builders/sections.ts`): the rule builder over every section of a
//! corpus's documents, its predicates (`areNamed`, `areAtDepth`, `areInSection`, `haveSubsection`,
//! the holdings `haveContent`, `haveCodeBlock`, `haveListItem`, `haveLink`, `haveCodePointer`,
//! `predicates/section.ts`) and conditions (`haveSubsection`, `haveTable`, the holdings,
//! `notExist`, `conditions/section.ts`), with `model/section-holds.ts`. A section is
//! `(document, index in its document's sections)`.
use crate::num::usize_of;
use std::collections::HashSet;

use crate::builder::{Ctx, Found, Receipt, RunError, md_violation};
use crate::corpus_rule::{self, Chain, Cond, Leaf, M, NameOf, Pat, Run, SectionDecl, Undecided};
use crate::link_rule::{self, MdCorpus};
use crate::model::{self, NotesQuery, Section};

pub type S = (usize, usize);

/// `SectionHolding`
#[derive(Clone, Debug, PartialEq)]
pub enum Holding {
    Content,
    CodeBlock(Option<String>),
    ListItem,
    Link,
    CodePointer,
}

impl Holding {
    /// `holdingText`
    pub fn text(&self) -> String {
        match self {
            Holding::Content => "content".into(),
            Holding::CodeBlock(None) => "a code block".into(),
            Holding::CodeBlock(Some(l)) => format!("a code block tagged \"{l}\""),
            Holding::ListItem => "a list item".into(),
            Holding::Link => "a link".into(),
            Holding::CodePointer => "a code pointer".into(),
        }
    }
}

pub fn section(c: &MdCorpus, (d, i): S) -> &Section {
    &c.models[d].sections[i]
}

/// `contains(section, line)`
fn contains(s: &Section, line: usize) -> bool {
    usize_of(s.line) <= line && line <= usize_of(s.end_line)
}

/// `holds(s, h)`
pub fn holds(c: &MdCorpus, e: S, h: &Holding) -> bool {
    let s = section(c, e);
    let d = e.0;
    match h {
        Holding::Content => crate::parse::with_root!(&*c.tree(d), |root| {
            crate::rules2::holds_content(root, s.line, s.end_line)
        }),
        Holding::CodeBlock(lang) => c.models[d].code_blocks.iter().any(|b| {
            contains(s, usize_of(b.line))
                && lang.as_ref().is_none_or(|l| {
                    b.lang
                        .as_ref()
                        .is_some_and(|x| x.to_lowercase() == l.to_lowercase())
                })
        }),
        Holding::ListItem => c.held(d).list_items.iter().any(|&l| contains(s, l)),
        Holding::Link => c.held(d).links.iter().any(|&l| contains(s, l)),
        Holding::CodePointer => c.held(d).pointers.iter().any(|&l| contains(s, l)),
    }
}

/// `undecidingLinks(s, h)`: the unread links in a section that holds no link.
fn undeciding(c: &MdCorpus, e: S, h: &Holding) -> Vec<usize> {
    if *h != Holding::Link || holds(c, e, h) {
        return Vec::new();
    }
    let s = section(c, e);
    c.links[e.0]
        .unread
        .iter()
        .enumerate()
        .filter(|(_, u)| contains(s, u.line))
        .map(|(i, _)| i)
        .collect()
}

/// `subsectionsOf(section, name, depth)`
fn subsections(c: &MdCorpus, e: S, name: &NameOf, depth: Option<u64>) -> usize {
    let s = section(c, e);
    c.models[e.0]
        .sections
        .iter()
        .filter(|x| {
            depth.is_none_or(|k| x.depth == k)
                && c.models[e.0].answers(&x.name, |n| name.matches(n))
                && x.line > s.line
                && contains(s, usize_of(x.line))
        })
        .count()
}

fn subsection_text(name: &NameOf, depth: Option<u64>) -> String {
    format!(
        "\"{}\"{}",
        name.written(),
        depth.map_or(String::new(), |k| format!(" at depth {k}"))
    )
}

#[derive(Clone, Debug)]
pub enum SectionLeaf {
    Named(NameOf),
    AtDepth(u64),
    InSection(NameOf),
    WithSubsection {
        name: NameOf,
        depth: Option<u64>,
    },
    Holding(Holding),
    Lift(std::rc::Rc<crate::lift::Lift>),
    /// A hand-written predicate, evaluated by the host (`host.rs`) on the section's view.
    Host(std::rc::Rc<crate::host::HostTest<String>>),
}

/// A section as eess-md's `sections()` hands it to a rule (`MdSectionElement`), as data, its
/// document named.
pub fn view(c: &MdCorpus, e: &S) -> serde_json::Value {
    let s = section(c, *e);
    serde_json::json!({
        "name": s.name.as_str(), "depth": s.depth, "line": s.line, "doc": crate::queries::doc_json(c, e.0),
        "sectionPath": crate::piece::strs(&s.section_path), "endLine": s.end_line,
    })
}

impl Leaf<S> for SectionLeaf {
    fn description(&self) -> String {
        match self {
            SectionLeaf::Named(n) => format!("are named \"{}\"", n.written()),
            SectionLeaf::AtDepth(k) => format!("are at depth {k}"),
            SectionLeaf::InSection(n) => format!("are in section \"{}\"", n.written()),
            SectionLeaf::WithSubsection { name, depth } => {
                format!("have subsection {}", subsection_text(name, *depth))
            }
            SectionLeaf::Holding(h) => format!("hold {}", h.text()),
            SectionLeaf::Lift(l) => l.description(),
            SectionLeaf::Host(h) => h.description.clone(),
        }
    }
    fn judge(&self, c: &MdCorpus, &e: &S) -> M {
        let s = section(c, e);
        match self {
            SectionLeaf::Lift(l) => l.judge(c, e.0, usize_of(s.line)),
            SectionLeaf::Host(h) => h.judge(&view(c, &e).to_string()),
            SectionLeaf::Named(n) => M::of(c.models[e.0].answers(&s.name, |x| n.matches(x))),
            SectionLeaf::AtDepth(k) => M::of(s.depth == *k),
            SectionLeaf::InSection(n) => M::of(
                s.section_path
                    .iter()
                    .any(|h| c.models[e.0].answers(h, |x| n.matches(x))),
            ),
            SectionLeaf::WithSubsection { name, depth } => {
                M::of(subsections(c, e, name, *depth) > 0)
            }
            SectionLeaf::Holding(h) => {
                let sites = undeciding(c, e, h);
                if sites.is_empty() {
                    return M::of(holds(c, e, h));
                }
                M::Unknown(
                    sites
                        .iter()
                        .map(|&i| {
                            let u = &c.links[e.0].unread[i];
                            // `unreadLinkReason(u)`: the finding's message without its consequence.
                            let reason = unread_reason(&crate::rules2::unread_link_finding(&c.docs[e.0].rel, &c.file(e.0), u, ""));
                            Undecided {
                                file: c.file(e.0),
                                line: u.line,
                                element: format!("{}:{}", c.docs[e.0].rel, u.line),
                                message: format!("{reason}, so whether its section holds a link cannot be judged. {}", crate::rules2::unread_remedy(u)),
                                written: None,
                            }
                        })
                        .collect(),
                )
            }
        }
    }
    fn sections(&self) -> Option<Vec<SectionDecl>> {
        match self {
            SectionLeaf::Named(n) | SectionLeaf::InSection(n) => Some(vec![SectionDecl {
                name: n.clone(),
                depth: None,
            }]),
            SectionLeaf::WithSubsection { name, depth } => Some(vec![SectionDecl {
                name: name.clone(),
                depth: *depth,
            }]),
            SectionLeaf::Lift(l) => l.sections(),
            _ => None,
        }
    }
    fn globs(&self) -> Option<crate::corpus_rule::GlobTree> {
        if let Self::Host(h) = self {
            return h.globs.clone();
        }
        match self {
            Self::Lift(l) => l.globs(),
            _ => None,
        }
    }
    fn origin_label(&self) -> Option<String> {
        if let Self::Host(h) = self {
            return h.origin.clone();
        }
        match self {
            Self::Lift(l) => l.origin_label(),
            _ => None,
        }
    }
    fn lift(&self) -> Option<&crate::lift::Lift> {
        match self {
            Self::Lift(l) => Some(l),
            _ => None,
        }
    }
    /// Whether the host says it has `undecided` (finding 5665).
    fn host_undecided(&self) -> bool {
        matches!(self, SectionLeaf::Host(h) if h.undecided)
    }
    fn undecided_defined(&self) -> bool {
        match self {
            SectionLeaf::Host(h) => h.defined,
            _ => self.can_be_undecided(),
        }
    }
}

/// `unreadLinkReason(u)`: the message of `unreadLinkFinding` up to its consequence.
fn unread_reason(v: &serde_json::Value) -> String {
    let m = v["message"].as_str().unwrap_or("");
    m.strip_suffix(", ")
        .or_else(|| m.strip_suffix(','))
        .unwrap_or(m)
        .trim_end()
        .to_string()
}

#[derive(Clone, Debug)]
pub enum SectionCond {
    /// A hand-written condition whose `evaluate` is `() => []`, stood in for by its text.
    Empty(String),
    Subsection {
        name: NameOf,
        depth: Option<u64>,
    },
    Table(Vec<Pat>),
    Holds(Holding),
    NotExist,
    /// A hand-written condition, evaluated by the host (`host.rs`) on the selected sections' views.
    Host {
        id: u64,
        description: String,
    },
}

impl Cond for SectionCond {
    fn description(&self) -> String {
        match self {
            SectionCond::Empty(d) => d.clone(),
            SectionCond::Subsection { name, depth } => {
                format!("have subsection {}", subsection_text(name, *depth))
            }
            SectionCond::Table(cols) => format!(
                "have a table with columns {}",
                cols.iter().map(Pat::written).collect::<Vec<_>>().join(", ")
            ),
            SectionCond::Holds(h) => format!("hold {}", h.text()),
            SectionCond::NotExist => "not exist".into(),
            SectionCond::Host { description, .. } => description.clone(),
        }
    }
    fn sections(&self) -> Option<Vec<SectionDecl>> {
        match self {
            SectionCond::Subsection { name, depth } => Some(vec![SectionDecl {
                name: name.clone(),
                depth: *depth,
            }]),
            _ => None,
        }
    }
    fn not_exist(&self) -> bool {
        matches!(self, SectionCond::NotExist)
    }
}

/// `haveSubsection(name, depth)` on a section that has none: the finding, citing the headings
/// that nearly are one.
fn missing_subsection(
    c: &MdCorpus,
    e: S,
    (name, depth): (&NameOf, Option<u64>),
    found: &dyn Fn(S, String, bool) -> Found,
) -> Found {
    let s = section(c, e);
    let notes = model::heading_notes(
        &c.models[e.0],
        &NotesQuery {
            name: name.name(),
            depth,
            from: Some(s.line + 1),
            to: Some(s.end_line),
        },
    );
    let notes: Vec<&serde_json::Value> = notes.as_array().into_iter().flatten().collect();
    let text: String = notes
        .iter()
        .map(|n| format!("; {}", n["note"].as_str().unwrap_or("")))
        .collect();
    let mut f = found(
        e,
        format!(
            "section \"{}\" has no subsection {}{text}",
            s.name,
            subsection_text(name, depth)
        ),
        true,
    );
    f.cites = notes
        .iter()
        .map(|n| usize_of(n["line"].as_u64().unwrap_or(0)))
        .collect();
    f
}

/// `holds(what)`: each section that does not hold it; one that may, through a link this reader
/// cannot read, is reported by that link (once per site) instead.
fn holds_findings(
    c: &MdCorpus,
    els: &[S],
    h: &Holding,
    found: &dyn Fn(S, String, bool) -> Found,
) -> Vec<Found> {
    let mut reported: HashSet<String> = HashSet::new();
    let mut unread = Vec::new();
    let mut missing = Vec::new();
    for &e in els {
        if holds(c, e, h) {
            continue;
        }
        let sites = undeciding(c, e, h);
        if sites.is_empty() {
            missing.push(e);
            continue;
        }
        for i in sites {
            let u = &c.links[e.0].unread[i];
            if reported.insert(link_rule::unread_site_key(&c.file(e.0), u)) {
                unread.push(link_rule::unread_link_finding(
                    c,
                    e.0,
                    u,
                    "so this rule cannot judge whether its section holds a link.",
                ));
            }
        }
    }
    let what = h.text();
    let what = what
        .strip_prefix("a ")
        .or_else(|| what.strip_prefix("an "))
        .unwrap_or(&what)
        .to_string();
    unread.extend(missing.into_iter().map(|e| {
        let name = &section(c, e).name;
        found(
            e,
            if *h == Holding::Content {
                format!("section \"{name}\" is empty")
            } else {
                format!("section \"{name}\" holds no {what}")
            },
            true,
        )
    }));
    unread
}

fn evaluate(cond: &SectionCond, c: &MdCorpus, els: &[S], ctx: &Ctx) -> Vec<Found> {
    let at = |e: S| format!("{}:{}", c.docs[e.0].rel, section(c, e).line);
    let found = |e: S, message: String, text: bool| {
        md_violation(
            ctx,
            &at(e),
            &c.file(e.0),
            usize_of(section(c, e).line),
            &message,
            text.then_some(&*c.docs[e.0].text),
            None,
        )
    };
    match cond {
        SectionCond::Empty(_) | SectionCond::Host { .. } => Vec::new(),
        SectionCond::Subsection { name, depth } => els
            .iter()
            .filter(|&&e| subsections(c, e, name, *depth) == 0)
            .map(|&e| missing_subsection(c, e, (name, *depth), &found))
            .collect(),
        SectionCond::Table(cols) => els
            .iter()
            .filter(|&&e| {
                let s = section(c, e);
                !c.models[e.0].tables.iter().any(|t| {
                    contains(s, usize_of(t.line))
                        && cols.iter().all(|col| t.header.iter().any(|h| col.test(h)))
                })
            })
            .map(|&e| {
                found(
                    e,
                    format!(
                        "section \"{}\" has no table with the required columns ({})",
                        section(c, e).name,
                        cols.iter().map(Pat::written).collect::<Vec<_>>().join(", ")
                    ),
                    true,
                )
            })
            .collect(),
        SectionCond::Holds(h) => holds_findings(c, els, h, &found),
        SectionCond::NotExist => els
            .iter()
            .map(|&e| found(e, format!("{} should not exist", at(e)), false))
            .collect(),
    }
}

pub type SectionRule = Chain<SectionLeaf, SectionCond>;

/// Every section of the corpus, document by document (`getElements`).
pub fn all(c: &MdCorpus) -> Vec<S> {
    (0..c.docs.len())
        .flat_map(|d| (0..c.models[d].sections.len()).map(move |i| (d, i)))
        .collect()
}

pub fn violations(rule: &SectionRule, c: &MdCorpus) -> Result<Receipt, RunError> {
    violations_with(rule, c, None)
}

/// The rule's hand-written predicates, each asked about the sections it is handed (`host.rs`).
pub fn bind_hosts(
    rule: &SectionRule,
    c: &MdCorpus,
    elements: &[S],
    host: Option<&crate::host::Host>,
) -> Result<(), RunError> {
    crate::host::bind_views(
        c,
        &rule.preds,
        elements,
        host,
        |l| match l {
            SectionLeaf::Host(h) => Some(&**h),
            _ => None,
        },
        |e| view(c, e),
    )
}

/// [`violations`], with the host that evaluates the rule's hand-written functions.
pub fn violations_with(
    rule: &SectionRule,
    c: &MdCorpus,
    host: Option<&crate::host::Host>,
) -> Result<Receipt, RunError> {
    let elements = all(c);
    bind_hosts(rule, c, &elements, host)?;
    let failed: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    let locate = |&e: &S| (e.0, usize_of(section(c, e).line));
    let run = Run {
        elements,
        noun: "sections",
        unit: None,
        of: None,
        locate: &locate,
        visible: None,
        own_sections: Vec::new(),
        miss_reason: "this rule does not read it",
        extra: None,
    };
    let receipt = corpus_rule::violations(rule, c, &run, &|cond, els, ctx| {
        if let SectionCond::Host { id, .. } = cond {
            let views: Vec<serde_json::Value> = els.iter().map(|e| view(c, e)).collect();
            return match host.map(|h| h.evaluate(*id, &views, ctx)) {
                Some(Ok(found)) => found,
                Some(Err(e)) => {
                    failed.borrow_mut().get_or_insert(e);
                    Vec::new()
                }
                None => {
                    failed.borrow_mut().get_or_insert(
                        "a hand-written condition, and no host to evaluate it".into(),
                    );
                    Vec::new()
                }
            };
        }
        evaluate(cond, c, els, ctx)
    })?;
    match failed.into_inner() {
        Some(why) => Err(RunError::Unsupported(why)),
        None => Ok(receipt),
    }
}

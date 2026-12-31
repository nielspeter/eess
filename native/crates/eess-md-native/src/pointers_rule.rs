//! eess-md's `pointers()` (`builders/pointers.ts`): the rule builder over the code pointers of a
//! corpus's documents (`extractPointers`), its predicates `areLive`/`areFrozen` and conditions
//! `resolve` (`conditions/pointer-resolve.ts`, the gate's judge in `pointers.rs`) and `notExist`.
//! A pointer is `(document, index in its document's pointers)`.
use crate::builder::{Ctx, Found, Receipt, RunError, md_violation};
use crate::corpus_rule::{self, Chain, Cond, Leaf, M, Run};
use crate::lift::Lift;
use crate::link_rule::MdCorpus;
use crate::pointers::{Pointer, PointerJudge};

/// `(document, index, line)`
pub type P = (usize, usize, usize);

#[derive(Clone, Debug)]
pub enum PointerLeaf {
    Live,
    Frozen,
    Lift(std::rc::Rc<Lift>),
    /// A hand-written predicate, evaluated by the host (`host.rs`) on the pointer's view.
    Host(std::rc::Rc<crate::host::HostTest<String>>),
}

/// A pointer as eess-md's `pointers()` hands it to a rule (`MdPointer`), as data, its document named.
pub fn view(c: &MdCorpus, &(d, i, _): &P) -> serde_json::Value {
    let p = &c.pointers(d)[i];
    serde_json::json!({
        "path": p.path, "startLine": crate::queries::js_num(p.start_line), "endLine": crate::queries::js_num(p.end_line),
        "raw": p.raw, "line": p.line, "pathStart": p.path_start, "pathEnd": p.path_end,
        "doc": crate::queries::doc_json(c, d),
    })
}

impl Leaf<P> for PointerLeaf {
    fn description(&self) -> String {
        match self {
            PointerLeaf::Live => "are live (not in a frozen folder)".into(),
            PointerLeaf::Frozen => "are frozen (historical record)".into(),
            PointerLeaf::Lift(l) => l.description(),
            PointerLeaf::Host(h) => h.description.clone(),
        }
    }
    fn judge(&self, c: &MdCorpus, e: &P) -> M {
        match self {
            PointerLeaf::Lift(l) => l.judge(c, e.0, e.2),
            PointerLeaf::Host(h) => h.judge(&view(c, e).to_string()),
            _ => M::of(c.frozen[e.0] == matches!(self, PointerLeaf::Frozen)),
        }
    }
    fn sections(&self) -> Option<Vec<crate::corpus_rule::SectionDecl>> {
        match self {
            Self::Lift(l) => l.sections(),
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
        matches!(self, PointerLeaf::Host(h) if h.undecided)
    }
}

/// `PointerResolveOptions`
#[derive(Clone, Debug, Default)]
pub struct ResolveOptions {
    pub exact: bool,
    pub external_roots: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum PointerCond {
    /// A hand-written condition whose `evaluate` is `() => []`, stood in for by its text.
    Empty(String),
    Resolve(ResolveOptions),
    NotExist,
}

impl Cond for PointerCond {
    fn description(&self) -> String {
        match self {
            PointerCond::Empty(d) => d.clone(),
            PointerCond::Resolve(_) => "resolve to a real file and line".into(),
            PointerCond::NotExist => "not exist".into(),
        }
    }
    fn not_exist(&self) -> bool {
        matches!(self, PointerCond::NotExist)
    }
}

pub type PointerRule = Chain<PointerLeaf, PointerCond>;

/// `pointerResolves`' refusal, at the call: external roots over a text corpus.
pub fn refuse(c: &MdCorpus, rule: &PointerRule) -> Result<(), RunError> {
    if c.text
        && rule
            .conds
            .iter()
            .any(|x| matches!(x, PointerCond::Resolve(o) if !o.external_roots.is_empty()))
    {
        let words = &rule.t.words;
        return Err(RunError::Config(format!(
            "pointers().{} over a corpus built by {}: external roots are read from the real disk, so the test would ground on one checkout and skip on another. Test external roots with corpus() over a fixture.",
            words.option_of("resolve", "externalRoots"),
            words.step("corpusFromText")
        )));
    }
    Ok(())
}

pub fn violations(rule: &PointerRule, c: &MdCorpus) -> Result<Receipt, RunError> {
    violations_with(rule, c, None)
}

/// [`violations`], with the host that evaluates the rule's hand-written functions.
pub fn violations_with(
    rule: &PointerRule,
    c: &MdCorpus,
    host: Option<&crate::host::Host>,
) -> Result<Receipt, RunError> {
    refuse(c, rule)?;
    let lists: Vec<&[Pointer]> = (0..c.docs.len()).map(|d| c.pointers(d)).collect();
    let elements: Vec<P> = lists
        .iter()
        .enumerate()
        .flat_map(|(d, l)| l.iter().enumerate().map(move |(i, p)| (d, i, p.line)))
        .collect();
    bind_hosts(rule, c, &elements, host)?;
    let locate = |&(d, _, line): &P| (d, line);
    let read = |rel: &str| c.read_file(rel);
    let evaluate = |cond: &PointerCond, els: &[P], ctx: &Ctx| -> Vec<Found> {
        match cond {
            PointerCond::Empty(_) => Vec::new(),
            PointerCond::NotExist => els
                .iter()
                .map(|&(d, i, _)| {
                    let p = &lists[d][i];
                    let name = format!("{}:{}", c.docs[d].rel, p.line);
                    md_violation(
                        ctx,
                        &name,
                        &c.file(d),
                        p.line,
                        &format!("{name} should not exist"),
                        None,
                        None,
                    )
                })
                .collect(),
            PointerCond::Resolve(o) => {
                let judge = PointerJudge::new(&c.root, &c.files, o.exact, &o.external_roots, &read);
                els.iter()
                    .filter_map(|&(d, i, _)| {
                        let p = &lists[d][i];
                        let file = c.file(d);
                        let (message, fix) = judge.judge(p, &file)?;
                        Some(md_violation(
                            ctx,
                            &format!("{} → {}", c.docs[d].rel, p.raw),
                            &file,
                            p.line,
                            &message,
                            Some(&c.docs[d].text),
                            fix,
                        ))
                    })
                    .collect()
            }
        }
    };
    let run = Run {
        elements,
        noun: "pointers",
        unit: None,
        of: None,
        locate: &locate,
        visible: None,
        own_sections: Vec::new(),
        miss_reason: "this rule does not read it",
        extra: None,
    };
    corpus_rule::violations(rule, c, &run, &evaluate)
}

/// The rule's hand-written predicates, each asked about the pointers it is handed (`host.rs`).
pub fn bind_hosts(
    rule: &PointerRule,
    c: &MdCorpus,
    elements: &[P],
    host: Option<&crate::host::Host>,
) -> Result<(), RunError> {
    crate::host::bind_views(
        c,
        &rule.preds,
        elements,
        host,
        |l| match l {
            PointerLeaf::Host(h) => Some(&**h),
            _ => None,
        },
        |e| view(c, e),
    )
}

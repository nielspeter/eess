//! The lifts of `predicates/in-documents.ts` (plans 0457, 0503): `inDocuments(p)` puts a document
//! predicate onto any element that carries its document, `inSections(p)` a section predicate onto
//! any element on a line of its document, each a scope the rule's diagnosis, section-name scan and
//! attribution read (`corpus_rule.rs`). And `haveSection(name, { satisfying })` (plan 0582,
//! `model/section-any.ts`), which reads the same section verdicts.
use crate::builder::{Ctx, Found, md_violation};
use crate::corpus_rule::{
    Leaf, M, Pred, Scope, SectionDecl, Undecided, any_membership, distinct, undecided_findings,
};
use crate::docs_rule::DocLeaf;
use crate::link_rule::MdCorpus;
use crate::num::usize_of;
use crate::sections_rule::SectionLeaf;

/// A lifted predicate.
#[derive(Clone, Debug)]
pub enum Lift {
    Documents(Pred<DocLeaf>),
    Sections(Pred<SectionLeaf>),
    /// `liftToDocument(p, p.description)`: a document predicate a builder takes as its own
    /// (`mentions().resideInFile()`), not a scope.
    Plain(Pred<DocLeaf>),
}

/// `contains(section, line)`
fn contains(c: &MdCorpus, d: usize, i: usize, line: usize) -> bool {
    let s = &c.models[d].sections[i];
    usize_of(s.line) <= line && line <= usize_of(s.end_line)
}

/// Each section's membership under `p` (`sectionVerdicts`).
fn verdicts(c: &MdCorpus, d: usize, p: &Pred<SectionLeaf>) -> Vec<M> {
    // `membership([p], 'all', section)`: a value that is not a boolean is spread (finding 5665).
    let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
    (0..c.models[d].sections.len())
        .map(|i| p.judge(c, &(d, i)))
        .collect()
}

/// A leaf's declarations, as `sectionDeclarationsOf([p])` reads them: only a predicate registered
/// itself (a combinator keeps no reference to its inputs, bug 0512).
fn declared_by<E, L: Leaf<E>>(p: &Pred<L>) -> Vec<SectionDecl> {
    p.leaf()
        .and_then(super::corpus_rule::Leaf::sections)
        .unwrap_or_default()
}

impl Lift {
    pub fn description(&self) -> String {
        match self {
            Lift::Documents(p) => format!("are in documents that {}", p.description()),
            Lift::Sections(p) => format!("are in sections that {}", p.description()),
            Lift::Plain(p) => p.description(),
        }
    }
    /// The element's membership: its document's verdict, or strong Kleene `any` over the
    /// selected sections that hold its line.
    pub fn judge(&self, c: &MdCorpus, d: usize, line: usize) -> M {
        // `membership([p], 'all', …)` of the document or each section: a value its predicate
        // answered that is not a boolean is spread (finding 5665).
        let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
        match self {
            Lift::Documents(p) | Lift::Plain(p) => match p.judge(c, &d) {
                // `liftToDocument`'s `test`, the lift having no `undecided` as its predicate has
                // none: it refuses the causes `membership` made of a value that is not a boolean
                // (finding 5665).
                M::Unknown(causes) if !self.can_be_undecided() => {
                    crate::host::refuse_in_test(&causes);
                    M::Throws
                }
                m => m,
            },
            Lift::Sections(p) => {
                let v = verdicts(c, d, p);
                let holding: Vec<M> = v
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| contains(c, d, *i, line))
                    .map(|(_, m)| m)
                    .collect();
                any_membership(&holding)
            }
        }
    }
    /// [`Lift::judge`] of each line `0..=last` of document `d`, each section's verdict read once
    /// (finding 5940: a caller asks `inSections(p)` of many lines of one document).
    pub fn judge_lines(&self, c: &MdCorpus, d: usize, last: usize) -> Vec<M> {
        let Lift::Sections(p) = self else {
            return (0..=last).map(|line| self.judge(c, d, line)).collect();
        };
        let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
        let v = verdicts(c, d, p);
        (0..=last)
            .map(|line| {
                let holding: Vec<M> = v
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| contains(c, d, *i, line))
                    .map(|(_, m)| m.clone())
                    .collect();
                any_membership(&holding)
            })
            .collect()
    }
    /// Whether the lift has `undecided`: `inDocuments(p)` and `inSections(p)` have it when `p` has
    /// one at all (`p.undecided === undefined`, findings 5665, 5714).
    pub fn can_be_undecided(&self) -> bool {
        match self {
            Lift::Documents(p) | Lift::Plain(p) => crate::corpus_rule::undecided_defined(p),
            Lift::Sections(p) => crate::corpus_rule::undecided_defined(p),
        }
    }
    pub fn globs(&self) -> Option<crate::corpus_rule::GlobTree> {
        match self {
            Lift::Documents(p) | Lift::Plain(p) => p.globs(),
            Lift::Sections(_) => None,
        }
    }
    pub fn origin_label(&self) -> Option<String> {
        match self {
            Lift::Documents(p) | Lift::Plain(p) => p.leaf().and_then(Leaf::<usize>::origin_label),
            Lift::Sections(_) => None,
        }
    }
    pub fn sections(&self) -> Option<Vec<SectionDecl>> {
        Some(match self {
            Lift::Documents(p) => declared_by(p),
            Lift::Sections(p) => declared_by(p),
            Lift::Plain(_) => return None,
        })
    }
    pub fn scope(&self) -> Option<Scope> {
        Some(match self {
            Lift::Plain(_) => return None,
            Lift::Documents(p) => Scope {
                label: format!("inDocuments({})", p.description()),
                sections: false,
                reads_sections: p
                    .leaf()
                    .is_some_and(|l| Leaf::<usize>::sections(l).is_some()),
            },
            Lift::Sections(p) => Scope {
                label: format!("inSections({})", p.description()),
                sections: true,
                reads_sections: false,
            },
        })
    }
    pub fn doc_membership(&self, c: &MdCorpus, d: usize) -> M {
        // `docMembership`: `membership([p], 'all', doc)`, which spreads a value that is not a
        // boolean (findings 5665, 5713).
        let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
        match self {
            Lift::Documents(p) | Lift::Plain(p) => p.judge(c, &d),
            Lift::Sections(p) => any_membership(&verdicts(c, d, p)),
        }
    }
    pub fn sections_in(&self, c: &MdCorpus, d: usize) -> usize {
        match self {
            Lift::Documents(_) | Lift::Plain(_) => 0,
            Lift::Sections(p) => verdicts(c, d, p).iter().filter(|m| m.is_yes()).count(),
        }
    }
    pub fn attributed(&self, c: &MdCorpus, d: usize, line: usize) -> Option<(String, usize)> {
        let Lift::Sections(p) = self else { return None };
        let mut innermost = None;
        for (i, m) in verdicts(c, d, p).iter().enumerate() {
            if m.is_yes() && contains(c, d, i, line) {
                let s = &c.models[d].sections[i];
                innermost = Some((s.name.to_string(), usize_of(s.line)));
            }
        }
        innermost
    }
}

// ---------------------------------------------------------------- haveSection({ satisfying })

/// `haveSection(name, { depth, satisfying: p })` over one document.
pub struct Satisfying {
    pub name: crate::corpus_rule::NameOf,
    pub depth: Option<u64>,
    pub p: Pred<SectionLeaf>,
}

impl Satisfying {
    fn at(&self) -> String {
        self.depth
            .map_or(String::new(), |k| format!(" at depth {k}"))
    }
    pub fn description(&self) -> String {
        format!(
            "have a section \"{}\"{} satisfying \"{}\"",
            self.name.written(),
            self.at(),
            self.p.description()
        )
    }
    /// `satisfyingReader`: the sections of the name, and the document's verdict.
    fn read(&self, c: &MdCorpus, d: usize) -> (Vec<usize>, M) {
        let matching: Vec<usize> = c.models[d]
            .sections
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                self.depth.is_none_or(|k| s.depth == k)
                    && c.models[d].answers(&s.name, |n| self.name.matches(n))
            })
            .map(|(i, _)| i)
            .collect();
        let v: Vec<M> = matching.iter().map(|&i| self.p.judge(c, &(d, i))).collect();
        (matching, any_membership(&v))
    }
    pub fn membership(&self, c: &MdCorpus, d: usize) -> M {
        self.read(c, d).1
    }
    /// `sectionDeclarationsOf([p], declared)`
    pub fn declarations(&self, with_declared: bool) -> Vec<SectionDecl> {
        let mut all = declared_by(&self.p);
        if with_declared {
            all.push(SectionDecl {
                name: self.name.clone(),
                depth: self.depth,
            });
        }
        distinct(all)
    }
    pub fn evaluate(
        &self,
        c: &MdCorpus,
        docs: &[usize],
        ctx: &Ctx,
        missing: &dyn Fn(usize) -> Found,
    ) -> Vec<Found> {
        let mut found = Vec::new();
        let mut causes: Vec<Undecided> = Vec::new();
        for &d in docs {
            let (matching, m) = self.read(c, d);
            if m.is_yes() {
                continue;
            }
            if matching.is_empty() {
                found.push(missing(d));
                continue;
            }
            if let M::Unknown(u) = m {
                causes.extend(u);
                continue;
            }
            let lines: Vec<usize> = matching
                .iter()
                .map(|&i| usize_of(c.models[d].sections[i].line))
                .collect();
            let listed = lines
                .iter()
                .map(usize::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            let which = if lines.len() == 1 {
                "the section at line"
            } else {
                "the sections at lines"
            };
            let remedy = format!(
                "make any one of these sections satisfy \"{}\"; renaming or removing the heading only moves the document out of a rule that selects it by the section",
                self.p.description()
            );
            let ctx2 = ctx.with_suggestion(Some(ctx.suggestion.clone().unwrap_or(remedy)));
            let message = format!(
                "no section \"{}\"{} satisfies \"{}\" ({which} {listed})",
                self.name.written(),
                self.at(),
                self.p.description()
            );
            let mut f = md_violation(
                &ctx2,
                &c.docs[d].rel,
                &c.file(d),
                lines[0],
                &message,
                Some(&c.docs[d].text),
                None,
            );
            f.cites = lines;
            found.push(f);
        }
        let fresh = undecided_findings(&causes, ctx, &found);
        found.extend(fresh);
        found
    }
}

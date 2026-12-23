//! What every eess-md rule builder over a corpus shares, generic over its element: the kernel's
//! predicates in three values and their combinators (`undecided.ts`, `combinators.ts`), the glob
//! trees a predicate declares and the selector fault they are judged for (`glob-site.ts`,
//! `model/selector-fault.ts`), `RuleBuilder.collectViolations()` with the undecided findings, and
//! `CorpusRuleBuilder`'s additions: the source-empty verdict, the section-name scan
//! (`builders/section-declarations.ts`) and the findings a heading cites.
//!
//! A builder (`docs_rule.rs`, …) names its element type, its leaf predicates (`Leaf`) and its
//! conditions; the order of a run is here and in `builder.rs`.
use crate::num::{u32_of, usize_of};
use std::collections::HashSet;
use std::fmt;
use std::rc::Rc;

use eess_kernel::Violation;
use eess_kernel::glob::Glob;
use eess_kernel::glob_syntax::{
    GlobTextFault, TextBase, glob_text_fault, repo_relative_correction,
};
use eess_kernel::words::Words;

use crate::builder::{self, Ctx, Found, Receipt, RunError, SelectorFault, Terminal, md_violation};
use crate::link_rule::{MdCorpus, SectionName};
use crate::model::{self, NotesQuery};
use crate::re::{Name, Re, collapse};

// ---------------------------------------------------------------- patterns

/// `picomatch(glob)` with its default options: the kernel's matcher, given the glob as written. It
/// drops every leading `./` as picomatch's `parse` does, and matches a text equal to the glob as
/// written (`./a.ts` matches `./a.ts`) as picomatch's `test` does (finding 3801), and negates a
/// glob led by `!` (an odd run of them, not `!(`) as picomatch's `parse` does (finding 5627).
/// A glob this reader cannot compile is an error naming it.
pub fn picomatch(glob: &str) -> Result<Glob, String> {
    Glob::negatable(glob, false)
}

/// A recorded `RegExp`, compiled once and shared by the copies of a chain.
#[derive(Clone)]
pub struct Pat {
    pub source: String,
    pub flags: String,
    pub re: Rc<Re>,
}

impl Pat {
    /// A pattern this reader does not compile is an error naming it.
    pub fn new(source: &str, flags: &str) -> Result<Pat, String> {
        Ok(Pat {
            source: source.to_string(),
            flags: flags.to_string(),
            re: Rc::new(Re::new(source, flags)?),
        })
    }
    /// A pattern written in this program's source.
    pub fn fixed(source: &'static str, flags: &'static str) -> Pat {
        Pat {
            source: source.to_string(),
            flags: flags.to_string(),
            re: Rc::new(Re::fixed(source, flags)),
        }
    }
    /// This pattern anchored (`^(?:…)$`) or with flags dropped (`g`, `y`, `m`), as eess-md
    /// derives one: it compiles, because this one did.
    pub fn derived(&self, source: &str, flags: &str) -> Pat {
        Pat {
            source: source.to_string(),
            flags: flags.to_string(),
            re: Rc::new(self.recompiled(source, flags)),
        }
    }
    /// See [`Pat::derived`].
    pub fn recompiled(&self, source: &str, flags: &str) -> Re {
        #[expect(
            clippy::expect_used,
            reason = "derived from a Pat whose pattern compiled: anchoring it or dropping g, y or m keeps it compiling"
        )]
        Re::new(source, flags).expect("a pattern derived from a compiled one compiles")
    }
    /// `String(re)`
    pub fn written(&self) -> String {
        format!("/{}/{}", self.source, self.flags)
    }
    pub fn test(&self, s: &str) -> bool {
        self.re.test_str(s)
    }
}

impl fmt::Debug for Pat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.written())
    }
}

/// A name as a rule gives it: a string matched exactly, or a pattern (`matchName`).
#[derive(Clone, Debug)]
pub enum NameOf {
    Exact(String),
    Pattern(Pat),
}

impl NameOf {
    pub fn matches(&self, value: &str) -> bool {
        match self {
            NameOf::Exact(s) => s == value,
            NameOf::Pattern(p) => p.test(value),
        }
    }
    /// `String(name)`
    /// Whether JavaScript reads the option as true (`opts.section ? … : ''`): a pattern always,
    /// a name unless it is empty.
    pub fn is_truthy(&self) -> bool {
        !matches!(self, NameOf::Exact(s) if s.is_empty())
    }
    pub fn written(&self) -> String {
        match self {
            NameOf::Exact(s) => s.clone(),
            NameOf::Pattern(p) => p.written(),
        }
    }
    pub fn name(&self) -> Name {
        match self {
            NameOf::Exact(s) => Name::Exact(s.clone()),
            NameOf::Pattern(p) => Name::Pattern(p.recompiled(&p.source, &p.flags)),
        }
    }
    pub fn section_name(&self) -> SectionName {
        match self {
            NameOf::Exact(s) => SectionName::Exact(s.clone()),
            NameOf::Pattern(p) => SectionName::Pattern {
                source: p.source.clone(),
                flags: p.flags.clone(),
            },
        }
    }
}

/// The 1-based indices of the capture groups named `name` in a pattern's source, in order: a
/// pattern may hold the name more than once, in alternatives (ES2025).
pub fn named_group_indices(source: &str, name: &str) -> Vec<usize> {
    let chars: Vec<char> = source.chars().collect();
    let (mut i, mut index, mut class) = (0, 0, false);
    let mut out = Vec::new();
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            '[' if !class => class = true,
            ']' if class => class = false,
            '(' if !class => {
                if chars.get(i + 1) != Some(&'?') {
                    index += 1;
                } else if chars.get(i + 2) == Some(&'<')
                    && !matches!(chars.get(i + 3), Some('=') | Some('!'))
                {
                    index += 1;
                    let rest: String = chars[i + 3..].iter().take_while(|c| **c != '>').collect();
                    if rest == name {
                        out.push(index);
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    out
}

impl Pat {
    /// `re.exec(text)?.groups?.[name]`: the first named group of that name that took part.
    pub fn named(&self, text: &str, name: &str) -> Option<String> {
        let units = crate::re::units(text);
        let m = self.re.exec(&units, 0)?;
        named_group_indices(&self.source, name)
            .into_iter()
            .find_map(|k| m.groups.get(k - 1).copied().flatten())
            .map(|(s, e)| crate::re::string(&units[s..e]))
    }
}

// ---------------------------------------------------------------- three values (ADR-021)

/// `Undecided`: what a predicate could not judge, as its finding names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Undecided {
    pub element: String,
    pub file: String,
    pub line: usize,
    pub message: String,
    /// A cause a hand-written predicate gave whose members are not text, text, a line and text
    /// (findings 5665, 5711): its four members as the host wrote them, `null` for `undefined` and
    /// `{"$null": true}` for `null`; `element` and `message` above are their text as a template
    /// literal writes it. A cause that is itself `null` or `undefined` is `{"$cause": …}`
    /// ([`Undecided::absent`]).
    pub written: Option<std::rc::Rc<serde_json::Map<String, serde_json::Value>>>,
}

impl Undecided {
    /// A cause that is `null` or `undefined` (finding 5711): which, as JavaScript writes it.
    pub fn absent(&self) -> Option<&str> {
        self.written
            .as_ref()
            .and_then(|w| w.get("$cause"))
            .and_then(serde_json::Value::as_str)
    }
}

/// `Membership`
#[derive(Clone, Debug)]
pub enum M {
    Yes,
    No,
    Unknown(Vec<Undecided>),
    /// The predicate read a field an unread element has no value for (`UNKNOWN`, thrown): it
    /// leaves every combinator around it at once, as the exception does.
    Throws,
    /// A hand-written predicate the host has not answered for this element yet: it leaves every
    /// combinator around it at once, and the element reaches nothing further, until the rule is
    /// read again with the answer (`host::HostPred`).
    Pending,
}

impl M {
    pub fn of(b: bool) -> M {
        if b { M::Yes } else { M::No }
    }
    pub fn is_yes(&self) -> bool {
        matches!(self, M::Yes)
    }
    /// The causes, empty when decided.
    pub fn causes(&self) -> &[Undecided] {
        match self {
            M::Unknown(c) => c,
            _ => &[],
        }
    }
}

/// `not(p)`'s input, whose `test()` it negates with `!`: a value that is not a boolean is read by
/// its truthiness (finding 5665).
fn not_input<E, L: Leaf<E>>(p: &Pred<L>, c: &MdCorpus, e: &E) -> M {
    let _reading = crate::host::reading(crate::host::Reading::Not);
    p.judge(c, e)
}

/// `membership(predicates, op, element)`: strong Kleene over decided and undecided inputs.
pub fn fold(ms: impl IntoIterator<Item = M>, all: bool) -> M {
    let mut causes = Vec::new();
    for m in ms {
        match m {
            M::Throws => return M::Throws,
            M::Pending => return M::Pending,
            M::Yes | M::No => {
                if matches!(m, M::Yes) != all {
                    return m;
                }
            }
            M::Unknown(c) => causes.extend(c),
        }
    }
    if !causes.is_empty() {
        M::Unknown(causes)
    } else {
        M::of(all)
    }
}

/// `anyMembership`: true when one is true, else the causes, else false.
pub fn any_membership(ms: &[M]) -> M {
    if ms.iter().any(M::is_yes) {
        return M::Yes;
    }
    if ms.iter().any(|m| matches!(m, M::Pending)) {
        return M::Pending;
    }
    let causes: Vec<Undecided> = ms.iter().flat_map(|m| m.causes().to_vec()).collect();
    if causes.is_empty() {
        M::No
    } else {
        M::Unknown(causes)
    }
}

// ---------------------------------------------------------------- glob trees (`glob-site.ts`)

#[derive(Clone, Debug)]
pub enum GlobChild {
    Node(GlobTree),
    Opaque,
    Site { glob: String, positive: bool },
}

#[derive(Clone, Debug)]
pub struct GlobTree {
    pub all: bool,
    pub children: Vec<GlobChild>,
}

impl GlobTree {
    /// `globNode(leaf)`
    pub fn site(glob: &str) -> GlobTree {
        GlobTree {
            all: false,
            children: vec![GlobChild::Site {
                glob: glob.to_string(),
                positive: true,
            }],
        }
    }
    /// `negateGlobs`: `op` inverts at every node and polarity at every site.
    pub fn negate(&self) -> GlobTree {
        GlobTree {
            all: !self.all,
            children: self
                .children
                .iter()
                .map(|c| match c {
                    GlobChild::Node(n) => GlobChild::Node(n.negate()),
                    GlobChild::Opaque => GlobChild::Opaque,
                    GlobChild::Site { glob, positive } => GlobChild::Site {
                        glob: glob.clone(),
                        positive: !positive,
                    },
                })
                .collect(),
        }
    }
    fn count(&self) -> usize {
        self.children
            .iter()
            .map(|c| match c {
                GlobChild::Node(n) => n.count(),
                GlobChild::Opaque => 0,
                GlobChild::Site { .. } => 1,
            })
            .sum()
    }
    /// The positive sites, in order (`positiveSelectorSites`).
    fn positive_sites(&self, out: &mut Vec<String>) {
        for c in &self.children {
            match c {
                GlobChild::Node(n) => n.positive_sites(out),
                GlobChild::Opaque => {}
                GlobChild::Site { glob, positive } => {
                    if *positive {
                        out.push(glob.clone());
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- predicates

/// A section name a rule reads, at the depth it reads it (`SectionDeclaration`).
#[derive(Clone, Debug)]
pub struct SectionDecl {
    pub name: NameOf,
    pub depth: Option<u64>,
}

impl SectionDecl {
    fn key(&self) -> String {
        let name = match &self.name {
            NameOf::Exact(s) => format!("s:{s}"),
            NameOf::Pattern(p) => format!("re:{}", p.written()),
        };
        match self.depth {
            None => name,
            Some(d) => format!("{name}@{d}"),
        }
    }
}

/// `sectionDeclarationsOf`: each distinct declaration once, in order.
pub fn distinct(decls: impl IntoIterator<Item = SectionDecl>) -> Vec<SectionDecl> {
    let mut seen = HashSet::new();
    decls.into_iter().filter(|d| seen.insert(d.key())).collect()
}

/// What an `inDocuments` or `inSections` scope tells the diagnosis about itself.
pub struct Scope {
    /// What its predicate says it is.
    pub description: String,
    pub sections: bool,
    pub reads_sections: bool,
}

impl Scope {
    /// The scope as its author writes it, with what its predicate says it is.
    fn label(&self, words: &Words) -> String {
        let step = if self.sections {
            "inSections"
        } else {
            "inDocuments"
        };
        format!("{}({})", words.step(step), self.description)
    }
}

/// A builder's own predicate over its element `E`.
pub trait Leaf<E>: Clone {
    fn description(&self) -> String;
    fn judge(&self, c: &MdCorpus, e: &E) -> M;
    fn globs(&self) -> Option<GlobTree> {
        None
    }
    fn origin_label(&self) -> Option<String> {
        None
    }
    /// The section names it declares, when it is registered as reading them (`declaresSections`).
    fn sections(&self) -> Option<Vec<SectionDecl>> {
        None
    }
    /// An `inDocuments`/`inSections` scope.
    fn lift(&self) -> Option<&crate::lift::Lift> {
        None
    }
    /// Whether eess's predicate has `undecided`, which makes a selection holding it three-valued
    /// (`partition`, `kleene`; finding 5665): a lift's, as its predicate has; a hand-written one's,
    /// as the host says.
    fn can_be_undecided(&self) -> bool {
        self.host_undecided() || self.lift().is_some_and(crate::lift::Lift::can_be_undecided)
    }
    /// A hand-written predicate's `undecided`, as the host says it has one.
    fn host_undecided(&self) -> bool {
        false
    }
    /// Whether its `undecided` is present (`p.undecided !== undefined`), as `inDocuments(p)`,
    /// `inSections(p)` and `haveSection(name, { satisfying: p })` read it (finding 5714): a
    /// hand-written one's may be present and not truthy (`null`, `false`).
    fn undecided_defined(&self) -> bool {
        self.can_be_undecided()
    }
}

/// Whether `p.undecided !== undefined` (finding 5714): a leaf's as it says, `and()`'s, `or()`'s and
/// `not()`'s present only where an input's is truthy.
pub fn undecided_defined<E, L: Leaf<E>>(p: &Pred<L>) -> bool {
    match p {
        Pred::Leaf(l) => l.undecided_defined(),
        other => other.can_be_undecided::<E>(),
    }
}

/// A predicate as written: a builder's own, or the kernel's `and`/`or`/`not` over them.
#[derive(Clone, Debug)]
pub enum Pred<L> {
    Leaf(L),
    /// A hand-written predicate whose `test` is `() => false`, stood in for by its text: it
    /// selects nothing (`stand_in.rs`).
    Never(String),
    All(Vec<Pred<L>>),
    Any(Vec<Pred<L>>),
    Not(Box<Pred<L>>),
}

impl<L> Pred<L> {
    /// Every leaf under this predicate, in order.
    pub fn leaves(&self) -> Vec<&L> {
        match self {
            Pred::Leaf(l) => vec![l],
            Pred::Never(_) => Vec::new(),
            Pred::All(ps) | Pred::Any(ps) => ps.iter().flat_map(Pred::leaves).collect(),
            Pred::Not(p) => p.leaves(),
        }
    }

    pub fn description<E>(&self) -> String
    where
        L: Leaf<E>,
    {
        match self {
            Pred::Leaf(l) => l.description(),
            Pred::All(ps) => ps
                .iter()
                .map(Pred::description)
                .collect::<Vec<_>>()
                .join(" and "),
            Pred::Any(ps) => ps
                .iter()
                .map(Pred::description)
                .collect::<Vec<_>>()
                .join(" or "),
            Pred::Not(p) => format!("not ({})", p.description()),
            Pred::Never(d) => d.clone(),
        }
    }
    /// Whether eess's predicate has `undecided`: `and()`, `or()` and `not()` have it when an input
    /// has (finding 5665).
    pub fn can_be_undecided<E>(&self) -> bool
    where
        L: Leaf<E>,
    {
        match self {
            Pred::Leaf(l) => l.can_be_undecided(),
            Pred::Never(_) => false,
            Pred::All(ps) | Pred::Any(ps) => ps.iter().any(Pred::can_be_undecided::<E>),
            Pred::Not(p) => p.can_be_undecided::<E>(),
        }
    }

    pub fn judge<E>(&self, c: &MdCorpus, e: &E) -> M
    where
        L: Leaf<E>,
    {
        // How each input's answer is read (finding 5665): `and()`/`or()` with an input that can
        // be undecided ask `membership` (`kleene`), which spreads a value that is not a boolean;
        // without one, `every`/`some` read its truthiness, as `not()`'s `!` does.
        let three = || self.can_be_undecided::<E>();
        match self {
            Pred::Leaf(l) => l.judge(c, e),
            Pred::All(ps) => {
                let _reading = crate::host::reading_of(three());
                fold(ps.iter().map(|p| p.judge(c, e)), true)
            }
            Pred::Any(ps) => {
                let _reading = crate::host::reading(if three() {
                    crate::host::Reading::Spread { all: false }
                } else {
                    crate::host::Reading::Truthy
                });
                fold(ps.iter().map(|p| p.judge(c, e)), false)
            }
            Pred::Never(_) => M::No,
            Pred::Not(p) => match not_input(p, c, e) {
                M::Yes => M::No,
                M::No => M::Yes,
                u => u,
            },
        }
    }
    pub fn globs<E>(&self) -> Option<GlobTree>
    where
        L: Leaf<E>,
    {
        match self {
            Pred::Leaf(l) => l.globs(),
            Pred::All(ps) | Pred::Any(ps) => Some(GlobTree {
                all: matches!(self, Pred::All(_)),
                children: ps
                    .iter()
                    .map(|p| p.globs().map_or(GlobChild::Opaque, GlobChild::Node))
                    .collect(),
            }),
            Pred::Not(p) => p.globs().map(|g| g.negate()),
            Pred::Never(_) => None,
        }
    }
    pub fn leaf(&self) -> Option<&L> {
        match self {
            Pred::Leaf(l) => Some(l),
            _ => None,
        }
    }
}

/// `partition(elements, predicates)`: the elements every predicate admits, and the causes of those
/// it cannot decide.
pub fn partition<E: Clone, L: Leaf<E>>(
    c: &MdCorpus,
    elements: &[E],
    preds: &[&Pred<L>],
) -> (Vec<E>, Vec<Undecided>) {
    let mut kept = Vec::new();
    let mut undecided = Vec::new();
    let _reading = crate::host::reading_of(preds.iter().any(|p| p.can_be_undecided::<E>()));
    // Each element judged apart: a predicate's call back is asked about every element in one round.
    let mut apart = crate::host::Apart::begin();
    for e in elements {
        apart.next();
        match fold(preds.iter().map(|p| p.judge(c, e)), true) {
            M::Yes => kept.push(e.clone()),
            M::No | M::Throws | M::Pending => {}
            M::Unknown(u) => undecided.extend(u),
        }
    }
    (kept, undecided)
}

/// `undecidedViolations`: one finding per cause, none already reported unsuppressably.
pub fn undecided_findings(undecided: &[Undecided], ctx: &Ctx, already: &[Found]) -> Vec<Found> {
    // `if (undecided.length === 0) return []`: no cause, so nothing reported is keyed (and no
    // member the host holds written) either (finding 5850).
    if undecided.is_empty() {
        return Vec::new();
    }
    let key = |file: &str, line: &str, message: &str| format!("{file}\u{0}{line}\u{0}{message}");
    let mut seen: HashSet<String> = HashSet::new();
    for f in already.iter().filter(|f| f.v.bypass_filters) {
        let k = match &f.written {
            Some(w) => written_key(w),
            None => Some(key(&f.v.file, &f.v.line.to_string(), &f.v.message)),
        };
        let Some(k) = k else { return Vec::new() };
        seen.insert(k);
    }
    let mut out = Vec::new();
    for u in undecided {
        // `keyOf(u)` reads `u.file`: a cause that is `null` or `undefined` throws (finding 5711).
        if let Some(kind) = u.absent() {
            crate::host::throw_reading(kind, "file");
            return out;
        }
        let k = match &u.written {
            Some(w) => written_key(w),
            None => Some(key(&u.file, &u.line.to_string(), &u.message)),
        };
        // What writing a member threw ends it there (findings 5737, 5758).
        let Some(k) = k else { return out };
        if !seen.insert(k) {
            continue;
        }
        let mut found = Found::of(Violation {
            rule: ctx.rule.clone(),
            rule_id: ctx.rule_id.clone(),
            element: u.element.clone(),
            file: u.file.clone(),
            line: u32_of(u.line),
            message: u.message.clone(),
            because: ctx.because.clone(),
            suggestion: Some(format!(
                "Fix the cause the message names, so the rule can judge this subject. {}",
                ctx.words.unsuppressable()
            )),
            docs: ctx.docs.clone(),
            bypass_filters: true,
            ..Violation::default()
        });
        // A cause of other members is the object `undecidedViolations` makes of it: its keys in
        // that order, each member as the cause had it (finding 5665).
        if let Some(w) = &u.written {
            let optional = |k: &str, v: &Option<String>| v.is_some().then(|| k.to_string());
            found.given = Some(
                [
                    Some("rule".to_string()),
                    optional("ruleId", &ctx.rule_id),
                    Some("element".into()),
                    Some("file".into()),
                    Some("line".into()),
                    Some("message".into()),
                    optional("because", &ctx.because),
                    Some("suggestion".into()),
                    optional("docs", &ctx.docs),
                ]
                .into_iter()
                .flatten()
                .collect(),
            );
            found.written = Some(std::rc::Rc::clone(w));
        }
        out.push(found);
    }
    out
}

/// `keyOf(cause)` of a cause of other members: `${file}\0${String(line)}\0${message}`, each member
/// the host holds written by the host there, in that order (finding 5758). `None`: writing one
/// threw, and the reading ends in that throw. A write the host has not made yet is waited for (the
/// rule is read again), and the rest of this reading's writes asked with it.
pub(crate) fn written_key(w: &serde_json::Map<String, serde_json::Value>) -> Option<String> {
    use crate::host::Wrote;
    use eess_kernel::violation::Writing;
    let mut texts = Vec::new();
    for (k, how) in [
        ("file", Writing::Template),
        ("line", Writing::String),
        ("message", Writing::Template),
    ] {
        match w.get(k).map(|v| crate::host::write_member(v, how)) {
            None | Some(Wrote::Waiting) => texts.push(String::new()),
            Some(Wrote::Text(t)) => texts.push(t),
            Some(Wrote::Threw(name, message)) => {
                crate::host::throw_error(name, message);
                return None;
            }
        }
    }
    Some(texts.join("\u{0}"))
}

// ---------------------------------------------------------------- the rule

/// A builder's chain: its predicates and conditions, and the terminal's state.
#[derive(Clone, Debug)]
pub struct Chain<L, C> {
    pub preds: Vec<Pred<L>>,
    pub conds: Vec<C>,
    pub t: Terminal,
}

impl<L, C> Default for Chain<L, C> {
    fn default() -> Self {
        Chain {
            preds: Vec::new(),
            conds: Vec::new(),
            t: Terminal::default(),
        }
    }
}

/// A builder's condition, as the shared run reads it.
pub trait Cond {
    fn description(&self) -> String;
    /// Registered as reading these section names.
    fn sections(&self) -> Option<Vec<SectionDecl>> {
        None
    }
    /// `marksAssertsCardinality`: `notExist()`.
    fn not_exist(&self) -> bool {
        false
    }
}

impl<L, C: Cond> Chain<L, C> {
    pub fn predicate<E>(&mut self, p: Pred<L>)
    where
        L: Leaf<E>,
    {
        self.t.record_predicate(&p.description());
        self.preds.push(p);
    }
    pub fn condition(&mut self, c: C) {
        self.conds.push(c);
    }
    pub fn sentence<E>(&self) -> String
    where
        L: Leaf<E>,
    {
        let p: Vec<String> = self.preds.iter().map(Pred::description).collect();
        let c: Vec<String> = self.conds.iter().map(Cond::description).collect();
        builder::sentence(&p, &c)
    }
    /// `assertsCardinality()`
    pub fn asserts_cardinality(&self) -> bool {
        !self.conds.is_empty() && self.conds.iter().all(Cond::not_exist)
    }
    /// `declaredGlobsOf(predicates, conditions)`, stamped `selector`, each site with its origin.
    pub fn selector_sites<E>(&self) -> Vec<(String, String)>
    where
        L: Leaf<E>,
    {
        let mut out = Vec::new();
        for p in &self.preds {
            out.extend(stamped_sites(
                &p.description(),
                p.globs(),
                p.leaf().and_then(Leaf::origin_label),
            ));
        }
        out
    }
    /// `sectionDeclarationsOf([...predicates, ...conditions], own)`
    pub fn declarations<E>(&self, own: Vec<SectionDecl>) -> Vec<SectionDecl>
    where
        L: Leaf<E>,
    {
        let mut all = Vec::new();
        for p in &self.preds {
            all.extend(p.leaf().and_then(Leaf::sections).unwrap_or_default());
        }
        for c in &self.conds {
            all.extend(c.sections().unwrap_or_default());
        }
        all.extend(own);
        distinct(all)
    }
    fn lifts<E>(&self) -> Vec<&crate::lift::Lift>
    where
        L: Leaf<E>,
    {
        self.preds
            .iter()
            .filter_map(|p| p.leaf())
            .filter_map(|l| l.lift())
            .filter(|l| l.scope().is_some())
            .collect()
    }
    pub fn admitted<E>(&self, c: &MdCorpus) -> Vec<usize>
    where
        L: Leaf<E>,
    {
        admitted(c, &self.lifts())
    }
    pub fn scope_diagnosis<E: Clone>(
        &self,
        c: &MdCorpus,
        elements: &[E],
        noun: &str,
    ) -> Option<String>
    where
        L: Leaf<E>,
    {
        let rest: Vec<&Pred<L>> = self
            .preds
            .iter()
            .filter(|p| {
                p.leaf()
                    .is_none_or(|l| l.lift().is_none_or(|x| x.scope().is_none()))
            })
            .collect();
        scope_diagnosis(
            c,
            &self.lifts(),
            || partition(c, elements, &rest).0.len(),
            noun,
            &self.t.words,
        )
    }
    pub fn attributed<E>(&self, c: &MdCorpus, d: usize, line: usize) -> Option<(String, usize)>
    where
        L: Leaf<E>,
    {
        attributed(c, &self.lifts(), d, line)
    }
    pub fn holds_section_scope<E>(&self) -> bool
    where
        L: Leaf<E>,
    {
        self.lifts()
            .iter()
            .any(|l| l.scope().is_some_and(|s| s.sections))
    }
}

/// One predicate's positive selector sites, each with its origin: the predicate's `originLabel`, or
/// its description, with the glob when it holds more than one (`declaredGlobsOf`).
pub fn stamped_sites(
    description: &str,
    globs: Option<GlobTree>,
    label: Option<String>,
) -> Vec<(String, String)> {
    let Some(tree) = globs else { return Vec::new() };
    let count = tree.count();
    let mut sites = Vec::new();
    tree.positive_sites(&mut sites);
    sites
        .into_iter()
        .map(|g| {
            let origin = label.clone().unwrap_or_else(|| {
                if count > 1 {
                    format!("{description} (\"{g}\")")
                } else {
                    description.to_string()
                }
            });
            (g, origin)
        })
        .collect()
}

/// `admittedDocuments`: the documents every document scope (but one reading a section name)
/// decides true; every document when there is none.
pub fn admitted(c: &MdCorpus, lifts: &[&crate::lift::Lift]) -> Vec<usize> {
    let scopes: Vec<&&crate::lift::Lift> = lifts
        .iter()
        .filter(|l| l.scope().is_some_and(|s| !s.sections && !s.reads_sections))
        .collect();
    (0..c.docs.len())
        .filter(|&d| scopes.iter().all(|l| l.doc_membership(c, d).is_yes()))
        .collect()
}

/// The innermost section a section scope selected holding the line (`attributedSection`).
pub fn attributed(
    c: &MdCorpus,
    lifts: &[&crate::lift::Lift],
    d: usize,
    line: usize,
) -> Option<(String, usize)> {
    let mut found: Option<(String, usize)> = None;
    for l in lifts {
        if let Some(s) = l.attributed(c, d, line)
            && found.as_ref().is_none_or(|f| s.1 > f.1)
        {
            found = Some(s);
        }
    }
    found
}

/// `scopeDiagnosis` for a positive rule that examined nothing; `before` counts what the rest of
/// the rule selects.
pub fn scope_diagnosis(
    c: &MdCorpus,
    lifts: &[&crate::lift::Lift],
    before: impl FnOnce() -> usize,
    noun: &str,
    words: &Words,
) -> Option<String> {
    let scopes: Vec<(&crate::lift::Lift, Scope)> = lifts
        .iter()
        .filter_map(|l| l.scope().map(|s| (*l, s)))
        .collect();
    if scopes.is_empty() {
        return None;
    }
    let n = c.docs.len();
    let dead: Vec<&(&crate::lift::Lift, Scope)> = scopes
        .iter()
        .filter(|(l, _)| !(0..n).any(|d| l.doc_membership(c, d).is_yes()))
        .collect();
    let declare = format!("declare .{}()", words.step("expectEmpty"));
    let lapse = |none: &str| {
        format!(
            "{declare} if no {none} is meant to match yet (the declaration lapses the first time this rule examines an element)"
        )
    };
    if !dead.is_empty() {
        let unjudged = (0..n)
            .filter(|&d| {
                dead.iter()
                    .any(|(l, _)| matches!(l.doc_membership(c, d), M::Unknown(_)))
            })
            .count();
        let note = if unjudged == 0 {
            String::new()
        } else {
            format!(" ({unjudged} could not be judged)")
        };
        let docs: Vec<String> = dead
            .iter()
            .filter(|(_, s)| !s.sections)
            .map(|(_, s)| s.label(words))
            .collect();
        let secs: Vec<String> = dead
            .iter()
            .filter(|(_, s)| s.sections)
            .map(|(_, s)| s.label(words))
            .collect();
        let mut parts = Vec::new();
        if !docs.is_empty() {
            parts.push(format!("{} matched none of the corpus's {n} documents{note} — the document predicate is dead; fix it, or {}", docs.join(", "), lapse("document")));
        }
        if !secs.is_empty() {
            let total: usize = c.models.iter().map(|m| m.sections.len()).sum();
            parts.push(format!(
                "{} selected none of the corpus's {total} sections in {n} documents{} — the section predicate is dead; fix it, or {}",
                secs.join(", "),
                if docs.is_empty() { note.as_str() } else { "" },
                lapse("section")
            ));
        }
        return Some(parts.join("; "));
    }
    let before = before();
    if before == 0 {
        return None;
    }
    let k = (0..n)
        .filter(|&d| scopes.iter().all(|(l, _)| l.doc_membership(c, d).is_yes()))
        .count();
    let selected = format!("{before} {noun} the rest of this rule selects");
    let matched = if scopes.len() == 1 && scopes[0].1.sections {
        let total: usize = (0..n).map(|d| scopes[0].0.sections_in(c, d)).sum();
        format!(
            "the section scope selected {total} sections in {k} of {n} documents, and they hold none of the {selected}"
        )
    } else if scopes.len() == 1 {
        format!("the scope matched {k} of {n} documents, and they hold none of the {selected}")
    } else if k == 0 {
        format!(
            "no document matches every scope (each matches some of the corpus's {n}), so none of the {selected} is in scope"
        )
    } else {
        format!(
            "the scopes together matched {k} of {n} documents, and they hold none of the {selected}"
        )
    };
    Some(format!(
        "{matched} — {declare} if that is expected (the declaration lapses the first time this rule examines an element)"
    ))
}

/// What a builder hands the shared run.
pub struct Run<'a, E> {
    pub elements: Vec<E>,
    /// What a finding calls the elements, in the plural.
    pub noun: &'a str,
    /// `locate`: the document and line of an element.
    pub locate: &'a dyn Fn(&E) -> (usize, usize),
    /// The documents the section-name scan reads.
    pub visible: Option<Vec<usize>>,
    /// Section names the builder reads beyond its predicates and conditions.
    pub own_sections: Vec<SectionDecl>,
    pub miss_reason: &'a str,
    /// Findings the builder adds after the base's (`docs()`' agreements, `taskItems()`' unread
    /// boxes), with how many of them are undecided; the base's evidence stands.
    pub extra: Option<&'a Extra<'a>>,
}

/// Findings a builder adds after the base's, with how many of them are undecided.
pub type Extra<'a> = dyn Fn(&Ctx, &Receipt) -> (Vec<Found>, usize) + 'a;

/// Runs one condition over the selection.
pub type Evaluate<'a, C, E> = dyn Fn(&C, &[E], &Ctx) -> Vec<Found> + 'a;

/// `RuleBuilder.collectViolations()` with `CorpusRuleBuilder`'s: the selection, the conditions,
/// the undecided findings, then the section-name scan and the attribution. `evaluate` runs one
/// condition over the selection.
pub fn collect<E: Clone, L: Leaf<E>, C: Cond>(
    chain: &Chain<L, C>,
    c: &MdCorpus,
    run: &Run<E>,
    sentence: &str,
    evaluate: &Evaluate<'_, C, E>,
) -> Receipt {
    let preds: Vec<&Pred<L>> = chain.preds.iter().collect();
    let (filtered, undecided) = partition(c, &run.elements, &preds);
    let examined = filtered.len();
    // A selection that waits for a hand-written predicate's answers is not the one eess-md hands
    // on: this reading stops here, and the rule is read again once the host has answered (nothing
    // after the selection is asked of the host meanwhile).
    if crate::host::pending() {
        return Receipt {
            examined,
            ..Receipt::default()
        };
    }
    let ctx = chain.t.context(sentence);
    let unread = if undecided.is_empty() {
        Vec::new()
    } else {
        undecided_findings(&undecided, &ctx, &[])
    };
    let mut base = Receipt {
        examined,
        ..Receipt::default()
    };
    if filtered.is_empty() {
        if !unread.is_empty() {
            base.undecided = unread.len();
            base.found = unread;
        } else {
            base.source_empty = c.docs.is_empty();
            if !base.source_empty {
                base.dead_glob = chain.scope_diagnosis(c, &run.elements, run.noun);
            }
        }
    } else if !chain.t.asserts_something(chain.conds.len()) && chain.t.expect_empty.is_none() {
        base.undecided = unread.len();
        base.found
            .push(chain.t.assertion_less(sentence, chain.conds.len()));
        base.found.extend(unread);
    } else {
        for cond in &chain.conds {
            base.found.extend(evaluate(cond, &filtered, &ctx));
        }
        let fresh = undecided_findings(&undecided, &ctx, &base.found);
        base.undecided = fresh.len();
        base.found.extend(fresh);
    }

    // CorpusRuleBuilder.collectViolations: the declaration findings, and the attribution.
    let declarations = chain.declarations(run.own_sections.clone());
    let mut findings = Vec::new();
    if !declarations.is_empty() {
        let visible = run.visible.clone().unwrap_or_else(|| chain.admitted(c));
        let cited: HashSet<(String, usize)> = base
            .found
            .iter()
            .flat_map(|f| f.cites.iter().map(move |l| (f.v.file.clone(), *l)))
            .collect();
        findings = section_scan(c, &declarations, &visible, &ctx, run.miss_reason, cited);
    }
    if chain.holds_section_scope() && !base.found.is_empty() {
        let mut at: std::collections::HashMap<(String, usize), usize> =
            std::collections::HashMap::new();
        for e in &filtered {
            let (d, line) = (run.locate)(e);
            at.insert((c.file(d), line), d);
        }
        for f in &mut base.found {
            if f.v.bypass_filters {
                continue;
            }
            let Some(&d) = at.get(&(f.v.file.clone(), f.v.line as usize)) else {
                continue;
            };
            if let Some((name, line)) = chain.attributed(c, d, f.v.line as usize) {
                f.v.message = format!("{} (under \"{name}\", line {line})", f.v.message);
            }
        }
    }
    base.found.extend(findings);
    if let Some(extra) = run.extra {
        let (more, undecided) = extra(&ctx, &base);
        base.undecided += undecided;
        base.found.extend(more);
    }
    base
}

/// `.violations()`: the shared run, the terminal's evidence, and the filters.
pub fn violations<E: Clone, L: Leaf<E>, C: Cond>(
    chain: &Chain<L, C>,
    c: &MdCorpus,
    run: &Run<E>,
    evaluate: &Evaluate<'_, C, E>,
) -> Result<Receipt, RunError> {
    let sentence = chain.sentence();
    let collected = collect(chain, c, run, &sentence, evaluate);
    let sites = chain.selector_sites();
    let evidenced = builder::evidenced(
        &chain.t,
        &sentence,
        collected,
        chain.asserts_cardinality(),
        || selector_fault(&sites, c),
    );
    let text_of = |file: &str| c.text_of_file(file);
    Ok(builder::violations(
        &chain.t,
        &sentence,
        evidenced,
        &mut builder::CorpusWaivers { text_of: &text_of },
    )?)
}

// ---------------------------------------------------------------- the section-name scan

fn is_near_miss(found: &str, declared: &str) -> bool {
    found != declared && collapse(found).to_lowercase() == collapse(declared).to_lowercase()
}

/// `sectionDeclarationFindings`: once per heading, over the documents the rule can see.
pub fn section_scan(
    c: &MdCorpus,
    decls: &[SectionDecl],
    visible: &[usize],
    ctx: &Ctx,
    miss_reason: &str,
    cited: HashSet<(String, usize)>,
) -> Vec<Found> {
    let mut out = Vec::new();
    let mut reported = cited;
    let visible: HashSet<usize> = visible.iter().copied().collect();
    for d in 0..c.docs.len() {
        if !visible.contains(&d) {
            continue;
        }
        let rel = &c.docs[d].rel;
        let file = c.file(d);
        let text = &c.docs[d].text;
        let m = &c.models[d];
        let mut report = |line: u64,
                          element: String,
                          message: String,
                          suggestion: String,
                          out: &mut Vec<Found>| {
            if reported.insert((file.clone(), usize_of(line))) {
                out.push(md_violation(
                    &ctx.with_suggestion(Some(suggestion)),
                    &element,
                    &file,
                    usize_of(line),
                    &message,
                    Some(text),
                    None,
                ));
            }
        };
        for decl in decls {
            let NameOf::Exact(declared) = &decl.name else {
                continue;
            };
            for s in &m.sections {
                if !is_near_miss(&s.name, declared) {
                    continue;
                }
                report(
                    s.line,
                    format!("{rel} → section \"{}\" (near miss)", s.name),
                    format!(
                        "the heading \"{}\" is not the declared section \"{declared}\", so {miss_reason}",
                        s.name
                    ),
                    format!("write it \"{declared}\""),
                    &mut out,
                );
            }
        }
        for decl in decls {
            let name = decl.name.name();
            let at_depth = decl
                .depth
                .is_none_or(|k| m.sections_matching(&name, Some(k)).next().is_some());
            let notes = model::heading_notes(
                m,
                &NotesQuery {
                    name,
                    depth: if at_depth { None } else { decl.depth },
                    from: None,
                    to: None,
                },
            );
            for n in notes.as_array().into_iter().flatten() {
                let kind = n["kind"].as_str().unwrap_or("");
                if kind == "near miss" {
                    continue;
                }
                let heading = n["heading"].as_str().unwrap_or("");
                let note = n["note"].as_str().unwrap_or("");
                let line = n["line"].as_u64().unwrap_or(0);
                if kind == "depth" {
                    let declared = decl.depth.unwrap_or(0);
                    report(
                        line,
                        format!("{rel} → section \"{heading}\" (depth {})", n["depth"]),
                        format!("{note}, and this rule reads depth {declared}"),
                        format!(
                            "make it a depth-{declared} heading, or declare the depth this document uses"
                        ),
                        &mut out,
                    );
                } else {
                    report(
                        line,
                        format!("{rel} → section \"{heading}\" (in a {kind})"),
                        format!("{note}, so this rule does not read it"),
                        format!("move the heading out of the {kind}, or write it as text"),
                        &mut out,
                    );
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------- the selector fault

/// `repoRelativeTextProblem`: why a glob can never match a repository-relative path, from its text.
pub fn repo_relative_text_problem(glob: &str) -> Option<(String, String)> {
    let fault = glob_text_fault(glob, "file-path", TextBase::RepoRelative)?;
    let cause = match fault {
        GlobTextFault::Anchored => {
            "a leading `/` can never match a path relative to the corpus's `cwd`"
        }
        GlobTextFault::ParentSegment => {
            "a `../` segment can never match a path under the corpus's `cwd`"
        }
        GlobTextFault::DotSegment => "a `./` segment after the first can never match a path",
        GlobTextFault::Unanchored => return None,
    };
    let remedy = match repo_relative_correction(glob, fault) {
        Some(c) => format!("Write the glob as `{c}`."),
        None => "md globs are matched against paths under the corpus's `cwd`; name the folder relative to it, or change `cwd`.".to_string(),
    };
    Some((cause.to_string(), remedy))
}

const ESCAPED: &str = "[](){}!@+|\\ -^";

/// `asSeparators`
fn as_separators(glob: &str) -> Option<(String, bool)> {
    let chars: Vec<char> = glob.chars().collect();
    let mut replaced = String::new();
    let (mut any, mut before_wildcard) = (false, false);
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        match next {
            Some(n) if c == '\\' => {
                if ESCAPED.contains(n) {
                    replaced.push(c);
                    replaced.push(n);
                    i += 1;
                } else {
                    replaced.push('/');
                    any = true;
                    if n == '*' || n == '?' {
                        before_wildcard = true;
                    }
                }
            }
            _ => replaced.push(c),
        }
        i += 1;
    }
    any.then_some((replaced, before_wildcard))
}

/// `mdSelectorFault(globs, corpus)`: per positive selector site, the text fault, the unloaded
/// fault, the separator fault.
pub fn selector_fault(sites: &[(String, String)], c: &MdCorpus) -> Option<SelectorFault> {
    let loaded: Vec<&str> = c.docs.iter().map(|d| d.rel.as_str()).collect();
    selector_fault_over(sites, &loaded, &c.files, &|rel| c.is_ignored(rel))
}

/// `mdSelectorFault` over a corpus given by its parts: the loaded documents' paths, the file index
/// and the corpus's `ignore`. The gate (`rules.rs`) holds its corpus so.
pub fn selector_fault_over(
    sites: &[(String, String)],
    loaded: &[&str],
    files: &[String],
    is_ignored: &dyn Fn(&str) -> bool,
) -> Option<SelectorFault> {
    let on_disk: Vec<&str> = files
        .iter()
        .map(String::as_str)
        .filter(|p| p.ends_with(".md"))
        .collect();
    for (glob, origin) in sites {
        let fault = |cause: String, remedy: String| {
            Some(SelectorFault {
                origin: origin.clone(),
                cause,
                remedy,
            })
        };
        if let Some((cause, remedy)) = repo_relative_text_problem(glob) {
            return fault(cause, remedy);
        }
        let m = match picomatch(glob) {
            Ok(m) => m,
            Err(error) => {
                return fault(
                    error,
                    "Write the glob so this reader compiles it.".to_string(),
                );
            }
        };
        // The unloaded fault (bug 0355).
        if !loaded.iter().any(|p| m.is_match(p)) {
            let unloaded: Vec<&&str> = on_disk.iter().filter(|p| m.is_match(p)).collect();
            if let Some(first) = unloaded.first() {
                let n = unloaded.len();
                if is_ignored(first) {
                    return fault(
                        format!(
                            "{n} Markdown files it names are excluded by the corpus's `ignore` (first: `{first}`)"
                        ),
                        format!(
                            "{n} files this glob names are excluded by the corpus's `ignore`; remove that pattern, or narrow the glob."
                        ),
                    );
                }
                return fault(
                    format!(
                        "the repository holds {n} Markdown files under it that the corpus did not load (first: `{first}`)"
                    ),
                    format!(
                        "The corpus's `roots` do not include {n} Markdown files this glob names (first: `{first}`). Add the folder to `roots`, or narrow the glob to folders under them."
                    ),
                );
            }
        }
        // The separator fault.
        if let Some((replaced, before_wildcard)) = as_separators(glob) {
            let mut paths: Vec<&str> = Vec::new();
            for p in loaded.iter().chain(on_disk.iter()) {
                if !paths.contains(p) {
                    paths.push(p);
                }
            }
            if !paths.iter().any(|p| m.is_match(p)) {
                let selected = picomatch(&replaced).map_or(0, |slashes| {
                    paths.iter().filter(|p| slashes.is_match(p)).count()
                });
                if selected != 0 {
                    let literal = if before_wildcard {
                        " If you meant a literal `*` or `?`, write it as `[*]` or `[?]`."
                    } else {
                        ""
                    };
                    return fault(
                        format!(
                            "a `\\` is an escape in a glob, not a path separator, so it selects no file, while `{replaced}` selects {selected}"
                        ),
                        format!("Write the glob as `{replaced}`.{literal}"),
                    );
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// picomatch's answers for the shapes of `crates/eess-kernel-native/tests/picomatch_pool/`,
    /// with its default options (no dot files), as eess-md asks them: every one the same here.
    #[test]
    fn picomatch_answers_the_recorded_shapes_as_picomatch_does() {
        let doc: serde_json::Value = serde_json::from_str(include_str!(
            "../../eess-kernel-native/tests/picomatch_pool/shapes.json"
        ))
        .expect("the recorded answers");
        let paths: Vec<&str> = doc["paths"]
            .as_array()
            .expect("paths")
            .iter()
            .map(|p| p.as_str().expect("a path"))
            .collect();
        let mut asked = 0;
        let mut wrong = Vec::new();
        for case in doc["cases"].as_array().expect("cases") {
            if case["dot"] != false {
                continue;
            }
            let glob = case["glob"].as_str().expect("glob");
            let m = picomatch(glob).expect("every glob of these cases compiles");
            for (path, answer) in paths
                .iter()
                .zip(case["answers"].as_str().expect("answers").chars())
            {
                asked += 1;
                if m.is_match(path) != (answer == '1') {
                    wrong.push(format!("{glob} on {path}: picomatch {}", answer == '1'));
                }
            }
        }
        assert!(asked > 1000, "{asked} answers asked");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// A text spelled as its glob with a leading `./` is matched by picomatch's `input === glob`,
    /// which reads the glob as written, `./` and all (finding 3801).
    #[test]
    fn a_dot_slash_glob_matches_a_text_equal_to_it_as_written() {
        let m = picomatch("./guides/**").expect("compiles");
        assert!(m.is_match("./guides/**"));
        assert!(m.is_match("guides/a.md"));
        let m = picomatch("./a.ts").expect("compiles");
        assert!(m.is_match("./a.ts"));
        assert!(m.is_match("a.ts"));
        // `./a.ts` with its `./` dropped once is not the glob as written.
        let m = picomatch("././a.ts").expect("compiles");
        assert!(!m.is_match("./a.ts"));
        assert!(m.is_match("././a.ts"));
    }
}

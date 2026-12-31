//! eess-md's `terms()`, `fields()` and `vocabulary()` (`builders/vocabulary.ts`): the rule builder
//! over the values a label pattern or a field reads, its predicates (`resideInFile`, the lifts),
//! conditions `resolveAgainst` (a pattern or a vocabulary) and `notExist`, and for `fields()` the
//! labels it did not read (`builders/field-findings.ts`).
use std::collections::HashSet;
use std::rc::Rc;

use eess_kernel::glob::Glob;

use crate::builder::{Ctx, Found, Receipt, RunError, md_violation};
use crate::corpus_rule::{
    self, Chain, Cond, GlobTree, Leaf, M, Pat, Pred, Run, SectionDecl, fold, picomatch,
    undecided_findings,
};
use crate::docs::unread_field_message;
use crate::fields::Form;
use crate::lift::Lift;
use crate::link_rule::MdCorpus;
use crate::re::{Re, string, units};

/// `MdTerm`: `form` is `None` for a term a label pattern read (`'pattern'`).
#[derive(Clone, Debug)]
pub struct Term {
    pub d: usize,
    pub value: Rc<str>,
    pub raw: Rc<str>,
    pub line: usize,
    pub label: Rc<str>,
    pub form: Option<Form>,
}

#[derive(Clone)]
pub enum TermLeaf {
    InFile {
        glob: String,
        m: Rc<Glob>,
    },
    Lift(Rc<Lift>),
    /// A hand-written predicate, evaluated by the host (`host.rs`) on the term's view.
    Host(Rc<crate::host::HostTest<String>>),
}

impl std::fmt::Debug for TermLeaf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", Leaf::<Term>::description(self))
    }
}

impl TermLeaf {
    /// A glob this reader cannot compile is an error naming it.
    pub fn in_file(glob: &str) -> Result<TermLeaf, String> {
        Ok(TermLeaf::InFile {
            glob: glob.to_string(),
            m: Rc::new(picomatch(glob)?),
        })
    }
}

impl Leaf<Term> for TermLeaf {
    fn description(&self) -> String {
        match self {
            TermLeaf::InFile { glob, .. } => format!("reside in file '{glob}'"),
            TermLeaf::Lift(l) => l.description(),
            TermLeaf::Host(h) => h.description.clone(),
        }
    }
    fn judge(&self, c: &MdCorpus, t: &Term) -> M {
        match self {
            TermLeaf::InFile { m, .. } => M::of(m.is_match(&c.docs[t.d].rel)),
            TermLeaf::Lift(l) => l.judge(c, t.d, t.line),
            TermLeaf::Host(h) => h.judge(&view(c, t).to_string()),
        }
    }
    fn globs(&self) -> Option<GlobTree> {
        if let Self::Host(h) = self {
            return h.globs.clone();
        }
        match self {
            TermLeaf::InFile { glob, .. } => Some(GlobTree::site(glob)),
            TermLeaf::Lift(l) => l.globs(),
            TermLeaf::Host(_) => None,
        }
    }
    fn origin_label(&self) -> Option<String> {
        if let Self::Host(h) = self {
            return h.origin.clone();
        }
        match self {
            TermLeaf::InFile { glob, .. } => Some(format!("resideInFile(\"{glob}\")")),
            TermLeaf::Lift(l) => l.origin_label(),
            TermLeaf::Host(_) => None,
        }
    }
    fn sections(&self) -> Option<Vec<SectionDecl>> {
        match self {
            TermLeaf::Lift(l) => l.sections(),
            _ => None,
        }
    }
    fn lift(&self) -> Option<&Lift> {
        match self {
            TermLeaf::Lift(l) => Some(l),
            _ => None,
        }
    }
    /// Whether the host says it has `undecided` (finding 5665).
    fn host_undecided(&self) -> bool {
        matches!(self, TermLeaf::Host(h) if h.undecided)
    }
}

/// `Vocabulary`: its terms, each as `normalize` made it (`trim()` without one).
#[derive(Clone, Debug)]
pub struct Vocabulary {
    /// The terms `normalize` made text, numbers, `true`/`false`, `null` or `undefined` of, each as
    /// its [`member_key`].
    pub terms: HashSet<String>,
    /// The terms `normalize` made an object of: each is a term of its own, which no value equals
    /// (`Set.has` compares an object by identity).
    pub objects: usize,
    /// The caller's `normalize`, called back on each term and on each value judged (`host.rs`).
    pub normalize: Option<Rc<crate::host::HostCall>>,
}

impl Vocabulary {
    /// A `Vocabulary` the caller made itself (`{ terms: new Set([…]), normalize }`, written as
    /// data): its terms as the set holds them, `normalize` called back on each value judged only.
    pub fn of_set(
        members: &[serde_json::Value],
        normalize: Option<Rc<crate::host::HostCall>>,
    ) -> Vocabulary {
        let mut v = Vocabulary {
            terms: HashSet::new(),
            objects: 0,
            normalize,
        };
        for m in members {
            match member_key(m.clone()) {
                Some(k) => {
                    v.terms.insert(k);
                }
                None => v.objects += 1,
            }
        }
        v
    }

    /// `terms.size`
    pub fn size(&self) -> usize {
        self.terms.len() + self.objects
    }

    /// `terms.has(normalize(v))`. While this reading of the value waits for another answer (a
    /// field's own `value`, or the terms' own `normalize`), a value is not handed to `normalize`: it
    /// may not be the value eess-md hands it (finding 4696); the rule is read again once the host
    /// answered. Each value is read apart from the others (`host::Apart`), so a round asks for all
    /// it needs (finding 4991).
    pub fn has(&self, v: &str) -> bool {
        match &self.normalize {
            None => self.terms.contains(&js_trim(v)),
            Some(_) if crate::host::pending() => true,
            Some(n) => match n.want_as_written(&serde_json::Value::String(v.to_string())) {
                Some(made) => member_key(made).is_some_and(|k| self.terms.contains(&k)),
                None => true,
            },
        }
    }
}

/// What the caller's `normalize` returned, as the host wrote it (`HostCall::want_as_written`), as
/// a member of a JavaScript `Set` or a key of a `Map` compares it (SameValueZero): a primitive as a
/// key no value of another kind shares (`'1'` and `1` are two members, `null` and `undefined` two,
/// `NaN` one, `0` and `-0` one); `None` for an object, a function or a symbol, which equals nothing
/// made by another call (finding 4992). A `null` the host did not tag may have been `NaN`, an
/// infinity, a function or a symbol (`host::UNTAGGED`): it is read as `null`.
pub fn member_key(v: serde_json::Value) -> Option<String> {
    use serde_json::Value;
    match v {
        Value::String(s) => Some(s),
        Value::Null => Some("\u{0}null".into()),
        Value::Bool(b) => Some(format!("\u{0}{b}")),
        Value::Number(n) => Some(format!(
            "\u{0}{}",
            n.as_f64()
                .map_or_else(|| n.to_string(), eess_kernel::js::number)
        )),
        Value::Object(o) => {
            if o.contains_key("$undefined") {
                Some("\u{0}undefined".into())
            } else if o.contains_key(crate::host::UNTAGGED) {
                Some("\u{0}null".into())
            } else if let Some(Value::String(n)) = o.get("$number") {
                Some(format!("\u{0}{n}"))
            } else if let Some(Value::String(d)) = o.get("$bigint") {
                Some(format!("\u{0}{d}n"))
            } else {
                None
            }
        }
        Value::Array(_) => None,
    }
}

/// Whether a value is allowed (`judge(allowed).ok`).
type ValueTest = dyn Fn(&str) -> bool;

/// `VocabularyOptions`, its `normalize` the caller's own function, called back (`host.rs`).
#[derive(Clone, Debug, Default)]
pub struct VocabularyOptions {
    /// The id of the corpus the vocabulary is read from, when it is not the rule's own.
    pub other: Option<String>,
    pub from_folders: Option<String>,
    pub from_headings: Option<(String, HeadingDepth)>,
    pub terms: Vec<String>,
    pub normalize: Option<Rc<crate::host::HostCall>>,
}

/// `fromHeadings.depth`: every heading when it is not given, else the headings of that depth. A
/// depth that is not a whole number (`2.5`, `-1`, `"2"`) is still a filter, one no heading's depth
/// equals (`section.depth !== depth`), not the absence of one (finding 4984).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadingDepth {
    Any,
    Exactly(u64),
    NoHeading,
}

impl HeadingDepth {
    /// The recorded option: absent or `null` (how an `undefined` is recorded) is every heading.
    pub fn of(value: Option<&serde_json::Value>) -> HeadingDepth {
        match value {
            None | Some(serde_json::Value::Null) => HeadingDepth::Any,
            Some(v) => v
                .as_u64()
                .map_or(HeadingDepth::NoHeading, HeadingDepth::Exactly),
        }
    }
    fn admits(self, depth: u64) -> bool {
        match self {
            HeadingDepth::Any => true,
            HeadingDepth::Exactly(k) => depth == k,
            HeadingDepth::NoHeading => false,
        }
    }
}

fn js_trim(s: &str) -> String {
    crate::re::trim_str(s).to_string()
}

/// `vocabulary(corpus, options)`: each term as `normalize` makes it. The caller's function is asked
/// about every term, in one call ([`crate::host::HostCall::want`]); until it has answered, the
/// vocabulary holds the terms it knows and the reading is pending (read again).
pub fn vocabulary(c: &MdCorpus, o: &VocabularyOptions) -> Result<Vocabulary, String> {
    let mut v = Vocabulary {
        terms: HashSet::new(),
        objects: 0,
        normalize: o.normalize.clone(),
    };
    let mut add = |term: &str| match &o.normalize {
        None => {
            v.terms.insert(js_trim(term));
        }
        Some(n) => {
            if let Some(made) = n.want_as_written(&serde_json::Value::String(term.to_string())) {
                match member_key(made) {
                    Some(k) => {
                        v.terms.insert(k);
                    }
                    None => v.objects += 1,
                }
            }
        }
    };
    if let Some(g) = &o.from_folders {
        let m = picomatch(g)?;
        let mut dirs: HashSet<String> = HashSet::new();
        for rel in c.files.iter() {
            let parts: Vec<&str> = rel.split('/').collect();
            for i in 1..parts.len() {
                dirs.insert(parts[..i].join("/"));
            }
        }
        for dir in dirs {
            if m.is_match(&dir) {
                let base = dir.rsplit('/').next().unwrap_or("");
                if !base.is_empty() {
                    add(base);
                }
            }
        }
    }
    if let Some((files, depth)) = &o.from_headings {
        let m = picomatch(files)?;
        for (d, doc) in c.docs.iter().enumerate() {
            if !m.is_match(&doc.rel) {
                continue;
            }
            for s in &c.models[d].sections {
                if !depth.admits(s.depth) {
                    continue;
                }
                add(&s.name);
            }
        }
    }
    for t in &o.terms {
        add(t);
    }
    Ok(v)
}

#[derive(Clone, Debug)]
pub enum Allowed {
    Pattern(Pat),
    Vocabulary(VocabularyOptions),
    /// A vocabulary over another corpus, read before the run (`judge.rs`).
    Read(Rc<Vocabulary>),
}

/// A key of `beUniqueBy`: a property read stood in for by its text, or the caller's own function,
/// called back on each term's view.
#[derive(Clone, Debug)]
pub enum Key {
    Property(String),
    Host(Rc<crate::host::HostCall>),
}

/// A term as eess-md's `terms()`/`fields()` hand it to a rule (`MdTerm`), as data, its document named.
pub fn view(c: &MdCorpus, t: &Term) -> serde_json::Value {
    serde_json::json!({
        "value": &*t.value, "raw": &*t.raw, "line": t.line, "label": &*t.label,
        "form": t.form.map_or("pattern", |f| f.name()), "doc": crate::queries::doc_json(c, t.d),
    })
}

#[derive(Clone, Debug)]
pub enum TermCond {
    /// A hand-written condition whose `evaluate` is `() => []`, stood in for by its text.
    Empty(String),
    /// `beUniqueBy(key, what)` with a key that reads `value`, `raw` or `label` (`stand_in.rs`).
    UniqueBy {
        key: Key,
        what: String,
    },
    ResolveAgainst(Allowed),
    NotExist,
}

impl Cond for TermCond {
    fn description(&self) -> String {
        match self {
            TermCond::Empty(d) => d.clone(),
            TermCond::UniqueBy { what, .. } => format!("be unique by {what}"),
            TermCond::ResolveAgainst(Allowed::Pattern(p)) => format!("match {}", p.written()),
            TermCond::ResolveAgainst(Allowed::Vocabulary(_) | Allowed::Read(_)) => {
                "resolve against the vocabulary".into()
            }
            TermCond::NotExist => "not exist".into(),
        }
    }
    fn not_exist(&self) -> bool {
        matches!(self, TermCond::NotExist)
    }
}

/// Where the terms come from.
pub enum Source {
    /// `terms(corpus, { label })`
    Pattern(Pat),
    /// `fields(corpus, options)`
    Fields(Box<crate::agree_rule::Field>),
}

pub struct TermRule {
    pub chain: Chain<TermLeaf, TermCond>,
    pub source: Source,
}

/// `valueMessage(t, says)`
fn value_message(t: &Term, says: &str) -> String {
    if t.form.is_none() {
        return format!("'{}' {says}", t.value);
    }
    let at = format!("({}, line {})", t.label, t.line);
    if t.value.is_empty() {
        let read = js_trim(&collapse(&t.raw));
        return format!(
            "{at} has no value this rule can read{}",
            if read.is_empty() {
                String::new()
            } else {
                format!(" in '{read}'")
            }
        );
    }
    format!("'{}' {at} {says}", t.value)
}

fn collapse(s: &str) -> String {
    let mut out = String::new();
    let mut space = false;
    for ch in s.chars() {
        if u16::try_from(u32::from(ch)).is_ok_and(crate::re::js_space) {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(ch);
            space = false;
        }
    }
    out
}

/// `defaultValue(rest)`
fn default_value(rest: &str) -> String {
    let stripped: String = rest
        .chars()
        .filter(|c| !matches!(c, '*' | '_' | '`'))
        .collect();
    let trimmed = js_trim(&stripped);
    let tail = Re::fixed(r"\s+[·—–|].*$", "");
    js_trim(&string(&tail.remove_first(&units(&trimmed))))
}

/// `collectTerms(corpus, options)`
pub(crate) fn collect_terms(c: &MdCorpus, label: &Pat) -> Vec<Term> {
    let re = label.recompiled(&label.source, &label.flags.replace('g', ""));
    let mut out = Vec::new();
    for d in 0..c.docs.len() {
        let doc = c.d(d);
        for (i, line) in doc.prose.lines(&doc.text, false).enumerate() {
            let Some(m) = re.exec(&line, 0) else { continue };
            let raw = string(&line[m.end..]);
            let value = default_value(&raw);
            let matched: String = string(&line[m.start..m.end])
                .chars()
                .filter(|c| !matches!(c, '*' | '_' | ':'))
                .collect();
            let written = js_trim(&collapse(&matched));
            if !value.is_empty() {
                out.push(Term {
                    d,
                    value: value.into(),
                    raw: raw.into(),
                    line: i + 1,
                    label: written.into(),
                    form: None,
                });
            }
        }
    }
    out
}

/// `fieldTerms(corpus, options)`
pub(crate) fn field_terms(c: &MdCorpus, f: &crate::agree_rule::Field) -> Vec<Term> {
    let mut out = Vec::new();
    for d in 0..c.docs.len() {
        for o in f.spec.read(c.grammar(), c.d(d), false) {
            // `fieldTerms`: one term per value `split` made.
            for value in &o.values {
                out.push(Term {
                    d,
                    value: value.as_str().into(),
                    raw: o.raw.as_str().into(),
                    line: o.line,
                    label: o.label.as_str().into(),
                    form: Some(o.form),
                });
            }
        }
    }
    out
}

pub fn violations(rule: &TermRule, c: &MdCorpus) -> Result<Receipt, RunError> {
    violations_with(rule, c, None)
}

/// A label of field `f` in document `d` in a form the rule does not read, as a term
/// (`unnamedFormFindings` hands those to the predicates too).
fn unread_term(
    c: &MdCorpus,
    f: &crate::agree_rule::Field,
    d: usize,
    u: &crate::docs::UnreadField,
) -> Term {
    let form = u
        .form
        .or_else(|| f.spec.forms.first().copied())
        .unwrap_or(Form::Bold);
    Term {
        d,
        value: f.spec.cut(c.grammar(), &u.raw).into(),
        raw: u.raw.as_str().into(),
        line: u.line,
        label: u.label.as_str().into(),
        form: Some(form),
    }
}

/// `{rel}:{line}`: a term's element.
fn element_of(c: &MdCorpus, t: &Term) -> String {
    format!("{}:{}", c.docs[t.d].rel, t.line)
}

/// `beUniqueBy(key, what)`: a term with no value is its own finding; the rest are grouped by the
/// key (the caller's, called back once per term: what it returned is the group).
fn unique_by(
    c: &MdCorpus,
    els: &[Term],
    ctx: &Ctx,
    (key, what): (&Key, &str),
    host: Option<&crate::host::Host>,
    refused: &std::cell::RefCell<Option<RunError>>,
) -> Vec<Found> {
    let at = |t: &Term| element_of(c, t);
    let mut out: Vec<Found> = els
        .iter()
        .filter(|t| t.value.is_empty())
        .map(|t| {
            md_violation(
                ctx,
                &at(t),
                &c.file(t.d),
                t.line,
                &value_message(t, ""),
                None,
                None,
            )
        })
        .collect();
    let rest: Vec<&Term> = els.iter().filter(|t| !t.value.is_empty()).collect();
    if let Key::Host(h) = key {
        let views: Vec<serde_json::Value> = rest.iter().map(|t| view(c, t)).collect();
        if let Err(e) = h.prefetch(host, &views) {
            refused.borrow_mut().get_or_insert(e);
            return Vec::new();
        }
    }
    let key = |t: &&Term| match key {
        Key::Property(p) => match p.as_str() {
            "value" => t.value.to_string(),
            "raw" => t.raw.to_string(),
            _ => t.label.to_string(),
        },
        Key::Host(h) => h.known(&view(c, t)).unwrap_or_default().to_string(),
    };
    for (i, message) in
        eess_kernel::unique_by::unique_by(&rest, key, |t| at(t), |t| at(t), what, None)
    {
        out.push(md_violation(
            ctx,
            &at(rest[i]),
            &c.file(rest[i].d),
            rest[i].line,
            &message,
            None,
            None,
        ));
    }
    out
}

/// `resolveAgainst(allowed)`: each term whose value the pattern or vocabulary does not allow. A
/// vocabulary whose glob this reader cannot compile is a decline, kept in `refused`.
fn resolve_against(
    c: &MdCorpus,
    els: &[Term],
    ctx: &Ctx,
    allowed: &Allowed,
    refused: &std::cell::RefCell<Option<RunError>>,
) -> Vec<Found> {
    let (ok, says): (Box<ValueTest>, String) = match allowed {
        Allowed::Pattern(p) => {
            let whole = p.recompiled(
                &format!("^(?:{})$", p.source),
                &p.flags.replace(['g', 'y', 'm'], ""),
            );
            (
                Box::new(move |v: &str| whole.test_str(v)),
                format!("does not match {}", p.written()),
            )
        }
        Allowed::Read(v) => {
            let v = Rc::clone(v);
            let n = v.size();
            (
                Box::new(move |x: &str| v.has(x)),
                format!("does not resolve against the vocabulary ({n} terms)"),
            )
        }
        Allowed::Vocabulary(o) => {
            let v = match vocabulary(c, o) {
                Ok(v) => v,
                Err(error) => {
                    refused
                        .borrow_mut()
                        .get_or_insert(RunError::Unsupported(error));
                    return Vec::new();
                }
            };
            let n = v.size();
            (
                Box::new(move |x: &str| v.has(x)),
                format!("does not resolve against the vocabulary ({n} terms)"),
            )
        }
    };
    // Each term judged apart: a caller's `normalize` is asked about every value in one round.
    let mut apart = crate::host::Apart::begin();
    els.iter()
        .filter(|t| {
            apart.next();
            !ok(&t.value)
        })
        .map(|t| {
            md_violation(
                ctx,
                &element_of(c, t),
                &c.file(t.d),
                t.line,
                &value_message(t, &says),
                None,
                None,
            )
        })
        .collect()
}

/// `unnamedFormFindings`: each label in the selection the rule did not read, after the findings
/// on what the predicates could not decide about them; with how many bypass the filters.
fn unnamed_findings(
    rule: &TermRule,
    c: &MdCorpus,
    ctx: &Ctx,
    base: &Receipt,
) -> (Vec<Found>, usize) {
    let Source::Fields(f) = &rule.source else {
        return (Vec::new(), 0);
    };
    let preds: Vec<&Pred<TermLeaf>> = rule.chain.preds.iter().collect();
    // `unnamedFormFindings`' `membership(predicates, 'all', term)` (finding 5665).
    let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
    let mut found = Vec::new();
    let mut causes = Vec::new();
    for d in 0..c.docs.len() {
        for u in f.spec.unread(c.grammar(), c.d(d), false) {
            let t = unread_term(c, f, d, &u);
            match fold(preds.iter().map(|p| p.judge(c, &t)), true) {
                M::No | M::Throws | M::Pending => continue,
                M::Yes => {}
                M::Unknown(x) => causes.extend(x),
            }
            found.push(md_violation(
                ctx,
                &format!("{}:{}", c.docs[d].rel, u.line),
                &c.file(d),
                u.line,
                &unread_field_message(&u),
                None,
                None,
            ));
        }
    }
    let reported = undecided_findings(&causes, ctx, &base.found);
    let key = |f: &Found| format!("{}\u{0}{}\u{0}{}", f.v.file, f.v.line, f.v.message);
    // `said`: each reported finding's `${v.file}\0${String(v.line)}\0${v.message}`, a member the
    // host holds written there again (finding 5850); what writing one throws ends the rule there.
    let mut said: HashSet<String> = HashSet::new();
    for f in &reported {
        match f.written.as_deref() {
            None => {
                said.insert(key(f));
            }
            Some(w) => match crate::corpus_rule::written_key(w) {
                Some(k) => {
                    said.insert(k);
                }
                None => return (Vec::new(), 0),
            },
        }
    }
    let mut out = reported;
    out.extend(found.into_iter().filter(|f| !said.contains(&key(f))));
    let n = out.iter().filter(|f| f.v.bypass_filters).count();
    (out, n)
}

/// [`violations`], with the host that evaluates the rule's hand-written functions.
pub fn violations_with(
    rule: &TermRule,
    c: &MdCorpus,
    host: Option<&crate::host::Host>,
) -> Result<Receipt, RunError> {
    let elements = match &rule.source {
        Source::Pattern(p) => collect_terms(c, p),
        Source::Fields(f) => field_terms(c, f),
    };
    // A hand-written predicate is asked about the terms as the selection asks it; a label in a form
    // the rule does not read only when `unnamedFormFindings` hands it over, after the selection's
    // causes are keyed (finding 5850).
    crate::host::bind_views(
        c,
        &rule.chain.preds,
        &elements,
        host,
        |l| match l {
            TermLeaf::Host(h) => Some(&**h),
            _ => None,
        },
        |t| view(c, t),
    )?;
    let locate = |t: &Term| (t.d, t.line);
    // What stops the judgement: a decline (`Unsupported`: no host, a host that failed, a glob this
    // reader cannot compile) stays a decline; only what eess itself throws is a refusal. The
    // evaluator's signature has no room for an error, so it is kept here and returned after.
    let refused: std::cell::RefCell<Option<RunError>> = std::cell::RefCell::new(None);
    let evaluate = |cond: &TermCond, els: &[Term], ctx: &Ctx| -> Vec<Found> {
        match cond {
            TermCond::Empty(_) => Vec::new(),
            TermCond::UniqueBy { key, what } => {
                unique_by(c, els, ctx, (key, what.as_str()), host, &refused)
            }
            TermCond::NotExist => els
                .iter()
                .map(|t| {
                    let at = element_of(c, t);
                    md_violation(
                        ctx,
                        &at,
                        &c.file(t.d),
                        t.line,
                        &format!("{at} should not exist"),
                        None,
                        None,
                    )
                })
                .collect(),
            TermCond::ResolveAgainst(allowed) => resolve_against(c, els, ctx, allowed, &refused),
        }
    };
    // `unnamedFormFindings`: a label in the selection the rule did not read.
    let unnamed = |ctx: &Ctx, base: &Receipt| unnamed_findings(rule, c, ctx, base);
    let own = match &rule.source {
        Source::Fields(f) => f.region.clone().into_iter().collect(),
        Source::Pattern(_) => Vec::new(),
    };
    let run = Run {
        elements,
        noun: "terms",
        unit: matches!(rule.source, Source::Fields(_)).then_some("fields"),
        of: None,
        locate: &locate,
        visible: None,
        own_sections: own,
        miss_reason: "this rule does not read it",
        extra: Some(&unnamed),
    };
    let receipt = corpus_rule::violations(&rule.chain, c, &run, &evaluate);
    match refused.into_inner() {
        Some(error) => Err(error),
        None => receipt,
    }
}

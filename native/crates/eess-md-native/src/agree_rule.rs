//! `docs()`' field conditions: `haveField` in both positions (`builders/have-field.ts`, plan 0469),
//! `agreeWithFolder` (`conditions/agree-with-folder.ts`, plan 0495) and `agreeWithPath`
//! (`conditions/agree-with-path.ts`, plan 0556), over the field readers in `docs.rs`.
use crate::num::usize_of;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use eess_kernel::glob::Glob;
use eess_kernel::words::{Language, Words};

use crate::builder::{Ctx, Found, RunError, md_violation};
use crate::corpus_rule::{self, M, Pat, SectionDecl, Undecided, picomatch};
use crate::docs::{Allowed, CauseKind, FieldSpec, RegionOf, Verdict};
use crate::link_rule::MdCorpus;
use crate::terms_rule::Vocabulary;

/// The last reading kept: three counts and the values read.
type LastRead = (usize, usize, usize, Vec<String>);

/// `FieldOptions` with what a rule says about them, compiled once.
pub struct Field {
    pub label: String,
    pub spec: FieldSpec,
    /// A section region's name and depth, for the section-name scan.
    pub region: Option<SectionDecl>,
}

impl Field {
    pub fn verdict(&self, c: &MdCorpus, d: usize, allowed: Option<&Allowed>) -> Verdict {
        self.spec.verdict(c.grammar(), c.d(d), allowed)
    }
}

/// `haveField(spec)`: the field, and `oneOf` as a pattern or a vocabulary.
pub struct HaveField {
    pub field: Field,
    pub one_of: Option<Pat>,
    whole: Option<Pat>,
    /// `oneOf` as a vocabulary (`judge(allowed)`'s other half): `terms.has(normalize(value))`.
    vocabulary: Option<Rc<Vocabulary>>,
}

impl HaveField {
    pub fn new(field: Field, one_of: Option<Pat>) -> HaveField {
        // `judge(allowed)`: anchored, without `g`, `y` and `m`.
        let whole = one_of.as_ref().map(|p| {
            p.derived(
                &format!("^(?:{})$", p.source),
                &p.flags.replace(['g', 'y', 'm'], ""),
            )
        });
        HaveField {
            field,
            one_of,
            whole,
            vocabulary: None,
        }
    }
    /// `haveField({ ...spec, oneOf: vocabulary })`
    pub fn in_vocabulary(field: Field, vocabulary: Rc<Vocabulary>) -> HaveField {
        HaveField {
            vocabulary: Some(vocabulary),
            ..HaveField::new(field, None)
        }
    }
    pub fn description(&self) -> String {
        let allowed = match (&self.one_of, &self.vocabulary) {
            (Some(p), _) => format!(" matching {}", p.written()),
            (None, Some(_)) => " in the vocabulary".to_string(),
            (None, None) => String::new(),
        };
        format!("have a {} field{allowed}", self.field.label)
    }
    fn verdict(&self, c: &MdCorpus, d: usize) -> Verdict {
        if let Some(v) = &self.vocabulary {
            let ok = |x: &str| v.has(x);
            let says = format!(
                "does not resolve against the vocabulary ({} terms)",
                v.size()
            );
            return self.field.verdict(c, d, Some(&Allowed { ok: &ok, says }));
        }
        let ok = |v: &str| self.whole.as_ref().is_none_or(|w| w.test(v));
        let says = self
            .one_of
            .as_ref()
            .map_or(String::new(), |p| format!("does not match {}", p.written()));
        let allowed = Allowed { ok: &ok, says };
        self.field
            .verdict(c, d, self.one_of.as_ref().map(|_| &allowed))
    }
    /// `predicateHaveField`: undecided only when the value itself cannot be read.
    pub fn membership(&self, c: &MdCorpus, d: usize) -> M {
        let v = self.verdict(c, d);
        if v.resolved && v.occ.is_some() {
            return M::of(v.has);
        }
        let unreadable: Vec<Undecided> = v
            .causes
            .iter()
            .filter(|x| x.kind == CauseKind::Unreadable)
            .map(|x| Undecided {
                file: c.file(d),
                line: x.line,
                element: x.element.clone(),
                message: x.message.clone(),
                written: None,
            })
            .collect();
        if unreadable.is_empty() {
            M::of(v.has)
        } else {
            M::Unknown(unreadable)
        }
    }
    /// `haveFieldCondition.evaluate`: every cause a finding.
    pub fn evaluate(&self, c: &MdCorpus, docs: &[usize], ctx: &Ctx) -> Vec<Found> {
        let mut out = Vec::new();
        let mut apart = crate::host::Apart::begin();
        for &d in docs {
            apart.next();
            for cause in self.verdict(c, d).causes {
                let mut f = md_violation(
                    ctx,
                    &cause.element,
                    &c.file(d),
                    cause.line,
                    &cause.message,
                    None,
                    None,
                );
                f.cites = cause.cites.clone();
                out.push(f);
            }
        }
        out
    }
}

/// `declarationViolation`: about the rule, unsuppressable.
fn declaration(ctx: &Ctx, element: &str, message: &str, file: &str, line: usize) -> Found {
    let mut f = md_violation(ctx, element, file, line, message, None, None);
    f.v.bypass_filters = true;
    f
}

// ---------------------------------------------------------------- agreeWithFolder

#[derive(Clone, Copy, PartialEq)]
pub enum Direction {
    LeftToRight,
    RightToLeft,
    Both,
}

pub struct FolderGroup {
    pub values: Vec<String>,
    /// `None` is `'rest'`.
    pub folders: Option<Vec<String>>,
}

/// One `agreeWithFolder(options)`, with what its last run saw.
pub struct FolderAgreement {
    pub field: Field,
    pub groups: Vec<FolderGroup>,
    /// `None` is a direction eess-md refuses; the text as written.
    pub direction: Result<Direction, String>,
    /// `normalize`: the caller's own function, called back on every declared value and on each
    /// value read (`host.rs`); identity without it.
    pub normalize: Option<std::rc::Rc<crate::host::HostCall>>,
    prepared: RefCell<Option<Prepared>>,
    last: RefCell<Option<LastRead>>,
    /// How many objects `normalize` made so far: each is a `Map` key of its own.
    objects: std::cell::Cell<usize>,
}

/// How a value is asked of the caller's `normalize` while its answer is not known.
#[derive(Clone, Copy)]
enum Asking {
    /// With every other value the reading reads apart from it, in one round (finding 4991).
    Apart,
    /// One per reading, in declaration order, as eess-md's `refuse` hands them (finding 5460).
    InOrder,
}

/// What `evaluate` reads every document against: the prepared groups, the directions, the
/// `'rest'` group, each declared value (as `normalize` makes it) with its group, and the declared
/// values as written.
struct Judging<'p> {
    p: &'p Prepared,
    value_to_folder: bool,
    folder_to_value: bool,
    rest: Option<usize>,
    by_value: HashMap<String, usize>,
    declared: String,
}

/// What one document gave: its findings (line, element, message), whether it was judged, and its
/// value when no group binds its folder or names it.
struct FolderJudged {
    findings: Vec<(usize, String, String)>,
    judged: bool,
    unplaced: Option<String>,
}

struct Prepared {
    dead: HashSet<usize>,
    reports: Vec<(String, String)>,
    matchers: Vec<Option<Vec<Glob>>>,
}

impl FolderAgreement {
    pub fn new(
        field: Field,
        groups: Vec<FolderGroup>,
        direction: Result<Direction, String>,
    ) -> FolderAgreement {
        FolderAgreement {
            field,
            groups,
            direction,
            normalize: None,
            prepared: RefCell::new(None),
            last: RefCell::new(None),
            objects: std::cell::Cell::new(0),
        }
    }

    /// `norm(v)`: what `normalize` makes of `v` (`v` itself while the caller's function has not
    /// answered: the rule is read again once it has, `HostCall::want`). While this reading of the
    /// value waits for another answer (a field's own `value` not given yet, so `v` may not be the
    /// value eess-md reads), `normalize` is not wanted: it is handed only values eess-md hands it
    /// (finding 4696). A document's value is read apart from the others (`host::Apart`), so a
    /// round asks for all it needs (finding 4991); a declared value is asked in order, one per
    /// reading (`Asking::InOrder`, finding 5460).
    fn norm(&self, v: &str, asking: Asking) -> String {
        match &self.normalize {
            None => v.to_string(),
            Some(_) if crate::host::pending() => v.to_string(),
            // A `Map` key: what `normalize` returned as `Map` compares it, an object a key of
            // its own that no other value shares (finding 4992).
            Some(n) => match match asking {
                Asking::Apart => n.want_as_written(&serde_json::Value::String(v.to_string())),
                Asking::InOrder => n.want_in_order(&serde_json::Value::String(v.to_string())),
            } {
                Some(made) => crate::terms_rule::member_key(made).unwrap_or_else(|| {
                    let made = self.objects.get() + 1;
                    self.objects.set(made);
                    format!("\u{0}object {made}")
                }),
                None => v.to_string(),
            },
        }
    }
    fn direction(&self) -> Direction {
        self.direction.clone().unwrap_or(Direction::Both)
    }
    pub fn description(&self) -> String {
        let arrow = match self.direction() {
            Direction::LeftToRight => "value → folder",
            Direction::RightToLeft => "folder → value",
            Direction::Both => "value → folder and folder → value",
        };
        format!("agree with their folder ({}, {arrow})", self.field.label)
    }

    /// `refuse(options)`
    fn refuse(&self) -> Result<(), RunError> {
        let step = self.field.spec.words().step("agreeWithFolder");
        let fail =
            |option: &str, why: String| Err(RunError::Config(format!("{step}: {option} {why}")));
        if self.direction.is_err() {
            return fail(
                "direction",
                "must be one of left-to-right, right-to-left, both; it has no default".into(),
            );
        }
        if self.groups.is_empty() {
            return fail(
                "groups",
                "is empty; declare each group of values and the folders they belong in".into(),
            );
        }
        let mut value_owner: HashMap<String, usize> = HashMap::new();
        let mut glob_owner: HashMap<&str, usize> = HashMap::new();
        let mut rest: Option<usize> = None;
        for (i, g) in self.groups.iter().enumerate() {
            let at = format!("groups[{i}]");
            if g.values.is_empty() {
                return fail(
                    &format!("{at}.values"),
                    "is empty; a group names the values it holds".into(),
                );
            }
            match &g.folders {
                None => {
                    if let Some(r) = rest {
                        return fail(
                            &format!("{at}.folders"),
                            format!(
                                "is 'rest', and so is groups[{r}]: at most one group binds the rest"
                            ),
                        );
                    }
                    rest = Some(i);
                }
                Some(folders) => {
                    if folders.is_empty() {
                        return fail(
                            &format!("{at}.folders"),
                            "is empty; name the group's folder globs, or 'rest'".into(),
                        );
                    }
                    for glob in folders {
                        if let Some(&other) = glob_owner.get(glob.as_str())
                            && other != i
                        {
                            return fail(
                                &format!("{at}.folders:"),
                                format!(
                                    "'{glob}' is also groups[{other}]'s; a folder binds one group"
                                ),
                            );
                        }
                        glob_owner.insert(glob, i);
                    }
                }
            }
            for v in &g.values {
                if crate::re::trim_str(v).is_empty() {
                    return fail(&format!("{at}.values"), "holds an empty value".into());
                }
                let key = self.norm(v, Asking::InOrder);
                // eess-md hands `normalize` each declared value in order and stops at the first
                // two that collide: one is asked per reading, and while it is not answered the
                // rule reads nothing more (the reading is read again once the host answered), so
                // the caller's function is handed no value after a collision (finding 5460).
                if self.normalize.is_some() && crate::host::pending() {
                    return Err(RunError::Unsupported(
                        "agreeWithFolder: a declared value waits for normalize's answer".into(),
                    ));
                }
                if let Some(&other) = value_owner.get(&key)
                    && other != i
                {
                    let after = if self.normalize.is_some() {
                        " after normalize"
                    } else {
                        ""
                    };
                    return fail(
                        &format!("{at}.values:"),
                        format!(
                            "'{v}' is also in groups[{other}]{after}; a value belongs to one group"
                        ),
                    );
                }
                value_owner.insert(key, i);
            }
        }
        Ok(())
    }

    /// `start()`: `prepare(corpus, options)`, refusals first.
    pub fn start(&self, c: &MdCorpus) -> Result<(), RunError> {
        self.refuse()?;
        let mut dead = HashSet::new();
        let mut reports = Vec::new();
        let matchers: Vec<Option<Vec<Glob>>> = self
            .groups
            .iter()
            .map(|g| {
                g.folders
                    .as_ref()
                    .map(|f| f.iter().map(|x| picomatch(x)).collect::<Result<_, _>>())
                    .transpose()
            })
            .collect::<Result<_, _>>()?;
        for (at, g) in self.groups.iter().enumerate() {
            let Some(folders) = &g.folders else { continue };
            let name = &g.values[0];
            for glob in folders {
                // `deadGlob`
                let site = [(glob.clone(), format!("{name}'s folder {glob}"))];
                let why = match corpus_rule::selector_fault(&site, c) {
                    Some(f) => Some(format!("{}. {}", f.cause, f.remedy)),
                    None => {
                        #[expect(
                            clippy::expect_used,
                            reason = "every group's folder globs compiled above (`matchers`)"
                        )]
                        let m = picomatch(glob).expect("compiled above");
                        if c.files.iter().any(|p| m.is_match(p)) {
                            None
                        } else {
                            Some(String::new())
                        }
                    }
                };
                let Some(cause) = why else { continue };
                dead.insert(at);
                reports.push((
                    format!("{name}'s folder {glob}"),
                    if cause.is_empty() {
                        format!("{name}'s folder {glob} matches no path in the corpus; if it is a typo, correct it; if the folder has no record yet, file the first one there, or leave the group out")
                    } else {
                        format!("{name}'s folder {glob}: {cause}")
                    },
                ));
            }
        }
        if self.direction() != Direction::LeftToRight {
            for (at, g) in self.groups.iter().enumerate() {
                let Some(m) = &matchers[at] else { continue };
                if dead.contains(&at) || c.docs.iter().any(|d| m.iter().any(|x| x.is_match(&d.rel)))
                {
                    continue;
                }
                reports.push((
                    format!("{}'s folders", g.values[0]),
                    format!(
                        "{}'s folders hold no document in the corpus; the group judges nothing",
                        g.values[0]
                    ),
                ));
            }
        }
        *self.prepared.borrow_mut() = Some(Prepared {
            dead,
            reports,
            matchers,
        });
        *self.last.borrow_mut() = None;
        Ok(())
    }

    /// `findings(context)`: the declaration findings, and the agreement that judged none.
    pub fn findings(&self, ctx: &Ctx) -> Vec<Found> {
        let step = ctx.words.step("agreeWithFolder");
        let mut out: Vec<Found> = self.prepared.borrow().as_ref().map_or(Vec::new(), |p| {
            p.reports
                .iter()
                .map(|(e, m)| declaration(ctx, &format!("{step} → {e}"), m, "", 0))
                .collect()
        });
        if let Some((selected, judged, count, values)) = self.last.borrow().as_ref()
            && *selected != 0
            && *judged == 0
        {
            let message = if *count > 0 {
                format!(
                    "{count} selected documents carry values no group names ({}) and sit in no group's folders: declare them in a 'rest' group, or select a folder a group binds",
                    values.join(", ")
                )
            } else {
                format!(
                    "selected {selected} documents, judged none: the field read no value (check its label, forms or region)"
                )
            };
            out.push(declaration(
                ctx,
                &format!("{step} → {}", self.field.label),
                &message,
                "",
                0,
            ));
        }
        out
    }

    fn belongs(&self, g: usize) -> String {
        match &self.groups[g].folders {
            None => format!(
                "belongs outside {}",
                self.groups
                    .iter()
                    .filter_map(|g| g.folders.clone())
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Some(f) => format!("belongs in {}", f.join(", ")),
        }
    }
    fn folders_of(&self, g: usize) -> String {
        let name = &self.groups[g].values[0];
        if self.groups[g].folders.is_none() {
            format!("{name}'s folders ('rest')")
        } else {
            format!("{name}'s folders")
        }
    }
    fn globs_of(&self, g: usize) -> String {
        self.groups[g]
            .folders
            .as_ref()
            .map_or("'rest'".to_string(), |f| f.join(", "))
    }

    /// `evaluate(elements, context)`
    pub fn evaluate(&self, c: &MdCorpus, docs: &[usize], ctx: &Ctx) -> Vec<Found> {
        let prepared = self.prepared.borrow();
        let Some(p) = prepared.as_ref() else {
            return Vec::new();
        };
        let direction = self.direction();
        let mut by_value: HashMap<String, usize> = HashMap::new();
        let mut apart = crate::host::Apart::begin();
        for (at, g) in self.groups.iter().enumerate() {
            for v in &g.values {
                apart.next();
                by_value.insert(self.norm(v, Asking::Apart), at);
            }
        }
        drop(apart);
        let judging = Judging {
            p,
            value_to_folder: direction != Direction::RightToLeft,
            folder_to_value: direction != Direction::LeftToRight,
            rest: self.groups.iter().position(|g| g.folders.is_none()),
            by_value,
            declared: self
                .groups
                .iter()
                .flat_map(|g| g.values.iter().cloned())
                .collect::<Vec<_>>()
                .join(", "),
        };
        let mut out = Vec::new();
        let mut judged = 0;
        let mut overlaps: Vec<((usize, usize), Vec<usize>)> = Vec::new();
        let (mut unplaced_count, mut unplaced_values) = (0usize, Vec::<String>::new());
        let mut apart = crate::host::Apart::begin();
        for &d in docs {
            apart.next();
            let hits = self.hits(&judging, c, d);
            if hits.len() > 1 {
                for (i, &a) in hits.iter().enumerate() {
                    for &b in &hits[i + 1..] {
                        match overlaps.iter_mut().find(|o| o.0 == (a, b)) {
                            Some(o) => o.1.push(d),
                            None => overlaps.push(((a, b), vec![d])),
                        }
                    }
                }
                continue;
            }
            let bound = hits.first().copied().or(judging.rest);
            let one = self.judge_document(&judging, c, d, bound);
            judged += usize::from(one.judged);
            if let Some(raw) = one.unplaced {
                unplaced_count += 1;
                if !unplaced_values.contains(&raw) {
                    unplaced_values.push(raw);
                }
            }
            for (line, element, message) in one.findings {
                out.push(md_violation(
                    ctx,
                    &element,
                    &c.file(d),
                    line,
                    &message,
                    None,
                    None,
                ));
            }
        }
        for ((a, b), ds) in &overlaps {
            out.push(self.overlap_finding(c, ctx, (*a, *b), ds));
        }
        *self.last.borrow_mut() = Some((docs.len(), judged, unplaced_count, unplaced_values));
        out
    }

    /// The groups whose folders hold document `d`.
    fn hits(&self, judging: &Judging, c: &MdCorpus, d: usize) -> Vec<usize> {
        let rel = &c.docs[d].rel;
        (0..self.groups.len())
            .filter(|&g| {
                judging.p.matchers[g]
                    .as_ref()
                    .is_some_and(|m| m.iter().any(|x| x.is_match(rel)))
            })
            .collect()
    }

    /// One document bound to group `bound` (or to none): its value against its folder, in the
    /// rule's directions.
    fn judge_document(
        &self,
        judging: &Judging,
        c: &MdCorpus,
        d: usize,
        bound: Option<usize>,
    ) -> FolderJudged {
        let rel = &c.docs[d].rel;
        let v = self.field.verdict(c, d, None);
        let causes: Vec<(usize, String, String)> = v
            .causes
            .iter()
            .map(|x| (x.line, x.element.clone(), x.message.clone()))
            .collect();
        let mut out = FolderJudged {
            findings: Vec::new(),
            judged: false,
            unplaced: None,
        };
        if let (true, Some(occ)) = (v.resolved, &v.occ) {
            let raw = occ.value_at();
            let owner = judging
                .by_value
                .get(&self.norm(&raw, Asking::Apart))
                .copied();
            match self.placed(judging, rel, (bound, owner), occ) {
                Some(placed) => {
                    out.judged = true;
                    out.findings.extend(placed);
                    out.findings.extend(causes);
                }
                None => {
                    if bound.is_none() && owner.is_none() {
                        out.unplaced = Some(raw);
                    }
                }
            }
        } else if v.causes.iter().any(|x| x.kind == CauseKind::Unreadable) {
            if bound.is_some() || judging.value_to_folder {
                out.findings.extend(causes);
            }
        } else if let (Some(b), true) = (bound, judging.folder_to_value) {
            out.judged = true;
            out.findings.extend(causes.into_iter().map(|(l, e, m)| {
                (
                    l,
                    e,
                    format!("{rel} is in {} and has {m}", self.folders_of(b)),
                )
            }));
        }
        out
    }

    /// A value read: `None` where the rule does not judge it (no group binds the folder nor
    /// names the value, the direction is not this rule's, or the value's group is dead), else
    /// the finding when the value is not its folder's.
    fn placed(
        &self,
        judging: &Judging,
        rel: &str,
        (bound, owner): (Option<usize>, Option<usize>),
        occ: &crate::docs::Occ,
    ) -> Option<Vec<(usize, String, String)>> {
        let raw = occ.value_at();
        let at = (occ.line, format!("{rel}:{}", occ.line));
        let quoted = format!("`{raw}` ({}, line {})", occ.label, occ.line);
        match (bound, owner) {
            (None, None) => None,
            (None, Some(o)) => {
                if !judging.value_to_folder || judging.p.dead.contains(&o) {
                    None
                } else {
                    Some(vec![(
                        at.0,
                        at.1,
                        format!(
                            "{quoted} {}; {rel} is in none of its folders. Move it or change the value.",
                            self.belongs(o)
                        ),
                    )])
                }
            }
            (Some(_), None) => Some(vec![(
                at.0,
                at.1,
                format!(
                    "`{raw}` at line {} is none of the declared values ({}); fix the spelling, or add it to a group",
                    occ.line, judging.declared
                ),
            )]),
            (Some(b), Some(o)) if o == b => Some(Vec::new()),
            (Some(b), Some(o)) => {
                if judging.p.dead.contains(&o) {
                    None
                } else {
                    Some(vec![(
                        at.0,
                        at.1,
                        format!(
                            "wrong folder: {quoted} {}; {rel} is in {}. Move it or change the value.",
                            self.belongs(o),
                            self.folders_of(b)
                        ),
                    )])
                }
            }
        }
    }

    /// Two groups whose folders both bind documents (`ds`): a declaration finding.
    fn overlap_finding(
        &self,
        c: &MdCorpus,
        ctx: &Ctx,
        (a, b): (usize, usize),
        ds: &[usize],
    ) -> Found {
        let first: Vec<&str> = ds.iter().take(2).map(|&d| c.docs[d].rel.as_str()).collect();
        let (ga, gb) = (&self.groups[a], &self.groups[b]);
        declaration(
            ctx,
            &format!(
                "{} → {} and {}",
                ctx.words.step("agreeWithFolder"),
                ga.values[0],
                gb.values[0]
            ),
            &format!(
                "{} ({}) and {} ({}) both bind {} document(s), first {}; bind each folder to one group, or make one group 'rest'",
                self.globs_of(a),
                ga.values.join(", "),
                self.globs_of(b),
                gb.values.join(", "),
                ds.len(),
                first.join(", ")
            ),
            &c.file(ds[0]),
            1,
        )
    }
}

// ---------------------------------------------------------------- agreeWithPath

pub struct PathAgreement {
    pub path: Pat,
    pub title: Pat,
    /// `normalize`: the caller's own function, called back on each value read (`host.rs`).
    pub normalize: Option<std::rc::Rc<crate::host::HostCall>>,
    last: RefCell<Option<Last>>,
    /// The words of the rule that declares it.
    words: Words,
}

#[derive(Clone)]
struct Last {
    selected: usize,
    first: Option<usize>,
    path_read: usize,
    titled: usize,
    title_read: usize,
    judged: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Side {
    Path,
    Title,
    Both,
}

impl PathAgreement {
    /// The constructor's refusal: each pattern needs a named group `value`.
    pub fn new(path: Pat, title: Pat, words: &Words) -> Result<PathAgreement, RunError> {
        for (option, re) in [("path", &path), ("title", &title)] {
            if corpus_rule::named_group_indices(&re.source, "value").is_empty() {
                return Err(RunError::Config(format!(
                    "{}: {option} {} has no named group `value`; write the part to compare as (?<value>…)",
                    words.step("agreeWithPath"),
                    re.written()
                )));
            }
        }
        Ok(PathAgreement {
            path,
            title,
            normalize: None,
            last: RefCell::new(None),
            words: words.clone(),
        })
    }

    /// Calls the caller's `normalize` back once on every value the documents' paths and titles hold,
    /// before the run reads them.
    pub fn prefetch(
        &self,
        c: &MdCorpus,
        docs: &[usize],
        host: Option<&crate::host::Host>,
    ) -> Result<(), RunError> {
        let Some(normalize) = &self.normalize else {
            return Ok(());
        };
        let mut raws = Vec::new();
        for &d in docs {
            raws.extend(Self::read(&self.path, &c.docs[d].rel));
            if let Some(text) = c.models[d].title() {
                raws.extend(Self::read(&self.title, text));
            }
        }
        let args: Vec<serde_json::Value> =
            raws.into_iter().map(serde_json::Value::String).collect();
        normalize.prefetch(host, &args)?;
        // What this reader cannot compare or write as eess-md does is declined by its reason.
        for arg in &args {
            if let Some(answer) = normalize.known_as_written(arg)
                && Made::of(&answer).is_none()
            {
                return Err(RunError::Unsupported(format!(
                    "{}: normalize returned {}, which this reader cannot compare {} does",
                    self.words.step("agreeWithPath"),
                    match &answer {
                        serde_json::Value::Object(o) if o.contains_key(crate::host::UNTAGGED) =>
                            "null from a host that does not tell null from NaN, an infinity, a function or a symbol",
                        serde_json::Value::Object(o) if o.contains_key("$opaque") =>
                            "a function or a symbol",
                        _ => "an object",
                    },
                    match self.words.language() {
                        Language::TypeScript => {
                            "as `!==` does or write as a template literal"
                        }
                        Language::Python => "as `!=` does or write as an f-string",
                    }
                )));
            }
        }
        Ok(())
    }

    /// `readValue`: the value read and what `normalize` made of it; none where the value read is
    /// empty or `normalize` made the empty text of it (any other value, `undefined` too, is read).
    fn read_value(&self, re: &Pat, text: &str) -> Option<(String, Made)> {
        let raw = Self::read(re, text)?;
        let made = match &self.normalize {
            None => Made::text(raw.clone()),
            Some(n) => Made::of(&n.known_as_written(&serde_json::Value::String(raw.clone()))?)?,
        };
        (!(made.is_text && made.text.is_empty())).then_some((raw, made))
    }
    pub fn description(&self) -> String {
        format!(
            "agree with their path ({} and the title's {})",
            self.path.written(),
            self.title.written()
        )
    }
    pub fn start(&self) {
        *self.last.borrow_mut() = None;
    }
    fn read(re: &Pat, text: &str) -> Option<String> {
        re.named(text, "value").filter(|v| !v.is_empty())
    }
    pub fn evaluate(&self, c: &MdCorpus, docs: &[usize], ctx: &Ctx) -> Vec<Found> {
        let mut findings: Vec<(usize, usize, String, Side)> = Vec::new();
        let mut last = Last {
            selected: docs.len(),
            first: docs.first().copied(),
            path_read: 0,
            titled: 0,
            title_read: 0,
            judged: 0,
        };
        for &d in docs {
            let rel = &c.docs[d].rel;
            let heading = c.models[d].sections.first().map_or(1, |s| usize_of(s.line));
            let from_path = self.read_value(&self.path, rel);
            if from_path.is_none() {
                findings.push((d, 1, format!("{rel} holds no value the path pattern reads ({}): name the file as the pattern expects, or widen the pattern", self.path.written()), Side::Path));
            } else {
                last.path_read += 1;
            }
            let Some(text) = c.models[d].title() else {
                findings.push((
                    d,
                    heading,
                    crate::docs_rule::title_fault(c, d, None).unwrap_or_else(|| "no title".into()),
                    Side::Both,
                ));
                continue;
            };
            last.titled += 1;
            let from_title = self.read_value(&self.title, text);
            match &from_title {
                None => findings.push((
                    d,
                    heading,
                    format!(
                        "its title \"{text}\" holds no value the title pattern reads ({})",
                        self.title.written()
                    ),
                    Side::Title,
                )),
                Some(_) => last.title_read += 1,
            }
            let (Some(p), Some(t)) = (from_path, from_title) else {
                continue;
            };
            last.judged += 1;
            if !p.1.same(&t.1) {
                let compared = if self.normalize.is_some() {
                    format!(
                        " (compared as {} and {} after normalize)",
                        p.1.text, t.1.text
                    )
                } else {
                    String::new()
                };
                findings.push((d, heading, format!("the path says {} and the title says {}{compared}: correct the one that is wrong, by renaming the file or editing the title", p.0, t.0), Side::Both));
            }
        }
        let mut dead = Vec::new();
        if last.judged == 0 && last.selected > 0 {
            if last.path_read == 0 {
                dead.push(Side::Path);
            }
            if last.titled > 0 && last.title_read == 0 {
                dead.push(Side::Title);
            }
        }
        *self.last.borrow_mut() = Some(last);
        findings
            .into_iter()
            .filter(|f| !dead.contains(&f.3))
            .map(|(d, line, message, _)| {
                md_violation(
                    ctx,
                    &format!("{}:{line}", c.docs[d].rel),
                    &c.file(d),
                    line,
                    &message,
                    Some(&c.docs[d].text),
                    None,
                )
            })
            .collect()
    }
    pub fn findings(&self, c: &MdCorpus, ctx: &Ctx) -> Vec<Found> {
        let Some(last) = self.last.borrow().clone() else {
            return Vec::new();
        };
        if last.selected == 0 || last.judged > 0 {
            return Vec::new();
        }
        let mut causes = Vec::new();
        if last.path_read == 0 {
            causes.push(format!(
                "the path pattern {} read none of {} paths",
                self.path.written(),
                last.selected
            ));
        }
        if last.titled == 0 {
            causes.push(format!(
                "none of the {} documents has a title",
                last.selected
            ));
        } else if last.title_read == 0 {
            causes.push(format!(
                "the title pattern {} read none of {} titles",
                self.title.written(),
                last.titled
            ));
        }
        if causes.is_empty() {
            causes.push(format!(
                "the path pattern read {} and the title pattern {}, but none on the same document",
                last.path_read, last.title_read
            ));
        }
        let (file, line) = last.first.map_or((String::new(), 0), |d| (c.file(d), 1));
        vec![declaration(
            ctx,
            &format!(
                "{} → {}",
                ctx.words.step("agreeWithPath"),
                self.path.written()
            ),
            &format!(
                "selected {} documents, judged none: {}",
                last.selected,
                causes.join("; ")
            ),
            &file,
            line,
        )]
    }
}

/// What `normalize` made of a value read (`readValue`'s `value`, finding 4992): what `!==` compares
/// it by (`None` for `NaN`, which equals nothing) and what a template literal writes of it.
struct Made {
    same: Option<String>,
    text: String,
    /// It is text: the empty text is no value.
    is_text: bool,
}

impl Made {
    fn text(s: String) -> Made {
        Made {
            same: Some(format!("s{s}")),
            text: s,
            is_text: true,
        }
    }

    /// What the host wrote: text, a number, `true`/`false`, `null`, `undefined`, a number JSON
    /// cannot hold, a bigint; `None` for what this reader cannot compare or write as eess-md does
    /// (an object compares by identity, a function or a symbol, a `null` the host did not tag).
    fn of(v: &serde_json::Value) -> Option<Made> {
        use serde_json::Value;
        let other = |same: Option<String>, text: String| {
            Some(Made {
                same,
                text,
                is_text: false,
            })
        };
        match v {
            Value::String(s) => Some(Made::text(s.clone())),
            Value::Number(n) => {
                let text = eess_kernel::js::number(n.as_f64()?);
                other(Some(format!("n{text}")), text)
            }
            Value::Bool(b) => other(Some(format!("b{b}")), b.to_string()),
            Value::Null => other(Some("null".into()), "null".into()),
            Value::Object(o) if o.contains_key("$undefined") => {
                other(Some("undefined".into()), "undefined".into())
            }
            Value::Object(o) => match (o.get("$number"), o.get("$bigint")) {
                (Some(Value::String(n)), _) if n == "NaN" => other(None, n.clone()),
                (Some(Value::String(n)), _) if n == "Infinity" || n == "-Infinity" => {
                    other(Some(format!("n{n}")), n.clone())
                }
                (_, Some(Value::String(d))) => other(Some(format!("i{d}")), d.clone()),
                _ => None,
            },
            Value::Array(_) => None,
        }
    }

    /// `a === b`.
    fn same(&self, other: &Made) -> bool {
        self.same.is_some() && self.same == other.same
    }
}

/// `RegionOf` from a section declaration.
pub fn region_of(decl: Option<&SectionDecl>, header: bool) -> RegionOf {
    match decl {
        Some(d) => RegionOf::Section(d.name.clone(), d.depth),
        None if header => RegionOf::Header,
        None => RegionOf::Whole,
    }
}

//! eess-md's `mentions()` (`builders/mentions.ts`): the rule builder over the matches of a pattern
//! in a corpus's running text (`findMentions`, `handoff/mentions.rs`), its predicates
//! (`resideInFile`/`resideInFolder` lifted to the document, `areLinked`, the lifts) and conditions
//! `beLinked` without a fix (`conditions/be-linked.ts`), `appearInTheCitedFile`
//! (`conditions/appear-in-the-cited-file.ts`, `code-reference.ts`) and `notExist`, and the text it
//! cannot read wherever its predicates reach it (`builders/unread.ts`).
use crate::num::usize_of;
use eess_kernel::words::Language;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::builder::{Ctx, Found, Receipt, RunError, md_violation, unread_finding};
use crate::corpus_rule::{self, Chain, Cond, Leaf, M, Run, fold, undecided_findings};
use crate::handoff::mentions::{Mention, Pattern, UnreadMention};
use crate::lift::Lift;
use crate::link_rule::MdCorpus;
use crate::mention_fix::{MentionFix, Repair};
use crate::pointers::{Cited, PathIndex};

const UNREAD_MENTION: &str = "md/unread-mention";

/// A mention, or an unread one as a predicate sees it (`asSeen`: no link, code or span to read).
#[derive(Clone, Debug)]
pub struct Mn {
    pub d: usize,
    pub line: usize,
    pub text: Rc<str>,
    pub groups: Rc<Map<String, Value>>,
    pub in_code: bool,
    pub linked: bool,
    pub span: Option<(usize, usize)>,
    pub code_groups: Option<Rc<Vec<String>>>,
    /// An unread mention: its cause.
    pub unread: Option<&'static str>,
    /// What `findMentions` found (a read mention), from which its view is made.
    pub found: Option<Arc<Mention>>,
    /// The mention as a host's function reads it (`queries::mention_json`, or an unread mention as
    /// seen), made only for a rule that calls a host's function on mentions.
    pub view: Option<Rc<Value>>,
    /// The view's JSON text: what the host is sent, and the key its answers are kept by.
    pub view_text: Option<Rc<str>>,
}

impl Mn {
    /// The key a host's answers for this mention are kept by: its view's text.
    fn host_key(&self) -> String {
        self.view_text.as_deref().unwrap_or_default().to_string()
    }

    /// The view's text, as the host's functions are asked about it (`null` where it has none).
    pub fn view_text(&self) -> &str {
        self.view_text.as_deref().unwrap_or("null")
    }
}

#[derive(Clone, Debug)]
pub enum MentionLeaf {
    Linked,
    Lift(Rc<Lift>),
    /// A hand-written predicate, evaluated by the host (`host.rs`) on the mention's view.
    Host(Rc<crate::host::HostTest<String>>),
    /// `areSelfMentions(keys)`: the caller's two keys, called back on each mention's view and on
    /// each document.
    SelfMention(Rc<SelfKeys>),
    /// `areInTitleLinks(options)`: read from the mention's view (its link's text, offset and
    /// target, as the rule's `resolve` options resolve it).
    InTitleLinks(Rc<TitleLinks>),
}

thread_local! {
    /// `saysMore`'s `/[\p{L}\p{N}]/u`.
    static LETTER_OR_DIGIT: crate::re::Re = crate::re::Re::fixed(r"[\p{L}\p{N}]", "u");
}

/// `TitleLinkOptions`: what `areInTitleLinks` strips before it compares, each a private copy of the
/// caller's pattern without `g` and `y` (`copyOf`).
#[derive(Debug, Default)]
pub struct TitleLinks {
    pub link_prefix: Option<corpus_rule::Pat>,
    pub title_prefix: Option<corpus_rule::Pat>,
}

impl TitleLinks {
    /// `copyOf(re)`: the caller's pattern with its `g` and `y` dropped.
    pub fn copy_of(p: &corpus_rule::Pat) -> corpus_rule::Pat {
        p.derived(&p.source, &p.flags.replace(['g', 'y'], ""))
    }

    /// `prefixLength(text, prefix)`: the length of the prefix's match at the start of `text`, in
    /// UTF-16 units, or 0 when it matches elsewhere or not at all.
    fn prefix_length(text: &[u16], prefix: Option<&corpus_rule::Pat>) -> usize {
        match prefix.and_then(|p| p.re.exec(text, 0)) {
            Some(m) if m.start == 0 => m.end,
            _ => 0,
        }
    }

    /// `saysMore(mention, text)`: a letter or a digit in the link's text outside the mention
    /// (backticks dropped, whitespace collapsed, the mention's first occurrence taken out).
    fn says_more(mention: &str, text: &str) -> bool {
        let rest = crate::re::collapse(&text.replace('`', ""));
        let rest = rest.replacen(&crate::re::collapse(mention), "", 1);
        LETTER_OR_DIGIT.with(|re| re.test_str(&rest))
    }

    /// The predicate's `test`, over the mention's text and view.
    fn test(&self, c: &MdCorpus, mention: &str, view: &Value) -> bool {
        let Some(link) = view.get("link").filter(|l| l.is_object()) else {
            return false;
        };
        let target = &link["target"];
        if target["kind"] != "document" {
            return false;
        }
        let text = link["text"].as_str().unwrap_or("");
        if !Self::says_more(mention, text) {
            return false;
        }
        let title = target["path"]
            .as_str()
            .and_then(|path| c.docs.iter().position(|x| x.rel == path))
            .and_then(|d| c.models[d].title());
        let (Some(offset), Some(title)) = (link["offset"].as_u64(), title) else {
            return false;
        };
        let text = crate::re::units(text);
        let cut = Self::prefix_length(&text, self.link_prefix.as_ref());
        if usize_of(offset) < cut {
            return false;
        }
        let title = crate::re::units(title);
        let from = Self::prefix_length(&title, self.title_prefix.as_ref());
        let compared = crate::re::collapse(&crate::re::string(&text[cut..]));
        let titled = crate::re::collapse(&crate::re::string(&title[from..]));
        // `lowerAscii`: only `A` to `Z` are folded.
        compared.eq_ignore_ascii_case(&titled)
    }
}

/// `SelfMentionKeys`: `mention` and `document`, the caller's own functions, each one object for
/// the whole judgement (`HostCall::registered`), so what the host answered in one reading of the
/// rule is known in the next (finding 5992: every mention's key was asked again in each reading).
#[derive(Debug)]
pub struct SelfKeys {
    pub mention: Rc<crate::host::HostCall>,
    pub document: Rc<crate::host::HostCall>,
}

/// What a key function returned, as a key: text, or none (`undefined`); `Err` where it read what
/// an unread mention cannot say.
fn key_of(v: Option<Value>) -> Result<Option<String>, ()> {
    match v {
        Some(Value::String(s)) => Ok(Some(s)),
        Some(Value::Object(o)) if o.contains_key("$unknown") => Err(()),
        Some(Value::Null) | None => Ok(None),
        Some(other) => Ok(Some(other.to_string())),
    }
}

impl Leaf<Mn> for MentionLeaf {
    fn description(&self) -> String {
        match self {
            MentionLeaf::Linked => "are in a link".into(),
            MentionLeaf::Lift(l) => l.description(),
            MentionLeaf::Host(h) => h.description.clone(),
            MentionLeaf::SelfMention(_) => "are mentions of their own document".into(),
            MentionLeaf::InTitleLinks(_) => {
                "are in links whose text is their target's title".into()
            }
        }
    }
    fn judge(&self, c: &MdCorpus, e: &Mn) -> M {
        match self {
            MentionLeaf::Linked if e.unread.is_some() => M::Throws,
            MentionLeaf::Linked => M::of(e.linked),
            MentionLeaf::Lift(l) => l.judge(c, e.d, e.line),
            MentionLeaf::Host(h) => h.judge(&e.host_key()),
            MentionLeaf::SelfMention(k) => {
                let Ok(named) = key_of(k.mention.known_text(e.view_text())) else {
                    return M::Throws;
                };
                let doc = serde_json::json!({ "$document": c.docs[e.d].rel });
                let Ok(own) = key_of(k.document.known(&doc)) else {
                    return M::Throws;
                };
                M::of(named.is_some() && named == own)
            }
            // An unread mention's `link` is unknown: reading it throws (`asSeen`).
            MentionLeaf::InTitleLinks(_) if e.unread.is_some() => M::Throws,
            MentionLeaf::InTitleLinks(t) => M::of(
                e.view
                    .as_deref()
                    .is_some_and(|view| t.test(c, &e.text, view)),
            ),
        }
    }
    fn globs(&self) -> Option<corpus_rule::GlobTree> {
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
    fn sections(&self) -> Option<Vec<corpus_rule::SectionDecl>> {
        match self {
            Self::Lift(l) => l.sections(),
            _ => None,
        }
    }
    fn lift(&self) -> Option<&Lift> {
        match self {
            Self::Lift(l) => Some(l),
            _ => None,
        }
    }
    /// Whether the host says it has `undecided` (finding 5665).
    fn host_undecided(&self) -> bool {
        matches!(self, MentionLeaf::Host(h) if h.undecided)
    }
}

#[derive(Clone, Debug)]
pub enum MentionCond {
    /// A hand-written condition whose `evaluate` is `() => []`, stood in for by its text.
    Empty(String),
    /// A hand-written condition, evaluated by the host (`host.rs`) on the selected mentions' views.
    Host {
        id: u64,
        description: String,
    },
    /// `beLinked()`, or `beLinked({ fix })` with the fix's foreign pattern checked.
    BeLinked(Option<Rc<(MentionFix, crate::corpus_rule::Pat)>>),
    AppearInTheCitedFile,
    NotExist,
}

impl Cond for MentionCond {
    fn description(&self) -> String {
        match self {
            MentionCond::Empty(d) => d.clone(),
            MentionCond::Host { description, .. } => description.clone(),
            MentionCond::BeLinked(_) => "be linked".into(),
            MentionCond::AppearInTheCitedFile => "name code that appears in the cited file".into(),
            MentionCond::NotExist => "not exist".into(),
        }
    }
    fn not_exist(&self) -> bool {
        matches!(self, MentionCond::NotExist)
    }
}

/// `mentions(corpus, { pattern, keepBackticks })` and its chain.
#[derive(Clone, Default)]
pub struct MentionRule {
    pub chain: Chain<MentionLeaf, MentionCond>,
    pub source: String,
    pub flags: String,
    pub keep: bool,
    /// `resolve`: how a mention's link target is resolved (its view's `link.target`).
    pub resolve: Value,
}

impl MentionRule {
    pub fn pattern_written(&self) -> String {
        format!("/{}/{}", self.source, self.flags)
    }
    /// `refuseCodeReferenceReading('appearInTheCitedFile', …, ['name', 'path'])`
    pub fn refuse_code_reference(&self) -> Result<(), RunError> {
        let words = &self.chain.t.words;
        let owner = words.step("appearInTheCitedFile");
        if !self.keep {
            let keep = words.option("keepBackticks", words.yes());
            let call = match words.language() {
                Language::TypeScript => format!("mentions(corpus, {{ pattern, {keep} }})"),
                Language::Python => format!("mentions(corpus, pattern=…, {keep})"),
            };
            return Err(RunError::Config(format!(
                "{owner}() needs the mentions read with inline code's backticks kept: write {call}. Without it a pattern written with backticks matches nothing, and nothing says which part of a match is code."
            )));
        }
        let required = ["name", "path"];
        let missing: Vec<&str> = required
            .iter()
            .copied()
            .filter(|g| corpus_rule::named_group_indices(&self.source, g).is_empty())
            .collect();
        if !missing.is_empty() {
            return Err(RunError::Config(format!(
                "{owner}() reads the pattern's named groups {}; {} has no {}. Name them with (?<name>…), for example.",
                required
                    .iter()
                    .map(|g| format!("\"{g}\""))
                    .collect::<Vec<_>>()
                    .join(", "),
                self.pattern_written(),
                missing
                    .iter()
                    .map(|g| format!("\"{g}\""))
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
        Ok(())
    }
}

pub(crate) fn where_of(cause: &str) -> &'static str {
    match cause {
        "html-block" => "a raw HTML block",
        "html-link" => "an HTML `<a>` its paragraph never closes, or one another link opens inside",
        "reference-link" => "a reference-style link's text",
        "definition-title" => "a link definition's title",
        "image-alt" => "an image's alt text",
        _ => "an image's title",
    }
}

fn remedy_of(cause: &str) -> &'static str {
    match cause {
        "html-block" => {
            "Move the text out of the HTML block into Markdown, or put the HTML in a fenced code block if it is an example."
        }
        "html-link" => {
            "Close the `<a>` in the same paragraph and take any other link out of it, or write the link in Markdown, `[text](url)`."
        }
        "reference-link" => {
            "Write the link inline, `[text](url)`: a reference-style link's target is a definition elsewhere, which this rule does not read."
        }
        "definition-title" => "Take the text out of the definition's title.",
        "image-alt" => {
            "Take the text out of the alt text; if it names something, name it beside the image."
        }
        _ => {
            "Take the text out of the image's title; if it names something, name it beside the image."
        }
    }
}

pub(crate) fn collapse_ws(s: &str) -> String {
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

const LINK_IT: &str = "Link it to what it names. If it quotes an example rather than naming something, move the example into a fenced code block, which is not read.";
const LINK_CODE: &str = "Put a link around it, or, if it quotes an example rather than naming something, move the example into a fenced code block, which is not read.";

fn is_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let rest: Vec<char> = chars.collect();
    (first.is_ascii_alphabetic() || first == '_' || first == '$')
        && !rest.is_empty()
        && rest
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '$')
}

pub fn violations(rule: &MentionRule, c: &MdCorpus) -> Result<Receipt, RunError> {
    violations_with(rule, c, None)
}

/// Whether the rule reads mentions' views: a host's function on mentions (a predicate, a condition,
/// or a fix's `key.mention`), or `areInTitleLinks` (a link's target).
pub(crate) fn reads_views(rule: &MentionRule) -> bool {
    rule.chain.preds.iter().any(|p| {
        p.leaves().iter().any(|l| {
            matches!(
                l,
                MentionLeaf::Host(_) | MentionLeaf::SelfMention(_) | MentionLeaf::InTitleLinks(_)
            )
        })
    }) || rule.chain.conds.iter().any(|x| match x {
        MentionCond::BeLinked(Some(f)) => f.0.reads_mentions(),
        MentionCond::Host { .. } => true,
        _ => false,
    })
}

/// A mention's view and its JSON text.
type Viewed = (Rc<Value>, Rc<str>);

/// Mention `m`'s view (`mention_json`'s, or an unread mention as seen) and its text. An unread
/// mention of a reading that keeps backticks says so (`keepBackticks`), so the host makes its
/// `codeGroups` unknown, as its `inCode` is: a predicate that reads it cannot judge it (eess bug
/// 0679, finding 6118; stock 8595143 reads `undefined` there, and the rule passes over it).
fn viewed(
    c: &MdCorpus,
    m: &Mn,
    keep: bool,
    mention_json: &dyn Fn(usize, &Mention) -> Value,
) -> Viewed {
    let view = match &m.found {
        Some(found) => mention_json(m.d, found),
        None => {
            let mut view = serde_json::json!({
                "$unread": true, "doc": crate::queries::doc_json(c, m.d), "line": m.line,
                "text": &*m.text, "groups": &*m.groups,
            });
            if keep && let Some(o) = view.as_object_mut() {
                o.insert("keepBackticks".into(), Value::Bool(true));
            }
            view
        }
    };
    let text: Rc<str> = view.to_string().into();
    (Rc::new(view), text)
}

/// Each mention's view, as a host's function reads it, and its text: made once per judgement
/// (`host::kept`), as the mentions of a corpus and a pattern are the same in every reading of the
/// rule, and their targets are once the caller's anchor rule has answered. `what` names which of
/// the rule's mentions these are (read or unread).
pub fn add_views(
    rule: &MentionRule,
    c: &MdCorpus,
    mentions: &mut [Mn],
    what: &str,
) -> Result<(), RunError> {
    let key = format!(
        "mention views {what} {:p} /{}/{} {} {} {}",
        c,
        rule.source,
        rule.flags,
        rule.keep,
        rule.resolve,
        mentions.len()
    );
    let views = crate::host::kept(key, || -> Result<Vec<Viewed>, RunError> {
        let options =
            crate::judge::resolve_options(std::slice::from_ref(&rule.resolve), &rule.chain.t.words)
                .map_err(RunError::Unsupported)?;
        Ok(crate::queries::with_mention_views(
            c,
            &options,
            |mention_json| {
                mentions
                    .iter()
                    .map(|m| viewed(c, m, rule.keep, mention_json))
                    .collect()
            },
        ))
    })?;
    for (m, (view, text)) in mentions.iter_mut().zip(views.iter()) {
        m.view = Some(Rc::clone(view));
        m.view_text = Some(Rc::clone(text));
    }
    Ok(())
}

/// [`violations`], with the host that evaluates the rule's hand-written functions.
/// The mentions of the rule's pattern, read and unread, in corpus order; `findMentions` throws at
/// the first empty match (`matches()`, `model/mentions.ts`).
fn collect_mentions(
    rule: &MentionRule,
    c: &MdCorpus,
    pattern: &Pattern,
) -> Result<(Vec<Mn>, Vec<Mn>), RunError> {
    let mut elements: Vec<Mn> = Vec::new();
    let mut unread: Vec<Mn> = Vec::new();
    let scan = crate::link_rule::Scan {
        source: rule.source.clone(),
        flags: rule.flags.clone(),
        keep: rule.keep,
    };
    let keep = rule.keep;
    let scanned = c.scanned(&scan, |d, phrasing| {
        crate::handoff::mentions::scan_phrasing(phrasing, &c.docs[d].text, pattern, keep)
    });
    for (d, scanned) in scanned.iter().enumerate() {
        if let Some((at, run)) = &scanned.first_empty {
            return Err(RunError::Config(format!(
                "mentions: the pattern {} matched an empty string at offset {at} of \"{run}\", so it cannot say where a mention is. Write a pattern that needs at least one character.",
                rule.pattern_written(),
            )));
        }
        let found = &scanned.found;
        for m in &found.mentions {
            elements.push(mention_of(d, m));
        }
        for u in &found.unread {
            unread.push(unread_of(d, u));
        }
    }
    Ok((elements, unread))
}

/// A rule that calls a host's function on mentions: each mention's view, the keys the rule binds
/// itself, and the view texts its hand-written predicates are asked about.
///
/// `false`: a caller's anchor rule has not answered yet, or its answer ends the rule, so the
/// targets are made of GitHub's stand-in ids. None is handed to a function of the author's, whose
/// rule made no such target, and the reading stops here, as a selection that waits does (bug 1136).
pub(crate) fn bind_views(
    rule: &MentionRule,
    c: &MdCorpus,
    elements: &mut [Mn],
    unread: &mut [Mn],
    host: Option<&crate::host::Host>,
) -> Result<bool, RunError> {
    add_views(rule, c, elements, "read")?;
    add_views(rule, c, unread, "unread")?;
    if crate::host::pending() || crate::host::ends() || crate::resolve::rules_refused() {
        return Ok(false);
    }
    let both: Vec<Mn> = elements.iter().chain(unread.iter()).cloned().collect();
    bind_self_keys(rule, c, &both, host)?;
    crate::host::bind_view_texts(
        c,
        &rule.chain.preds,
        &both,
        host,
        |l| match l {
            MentionLeaf::Host(h) => Some(&**h),
            _ => None,
        },
        |m| m.view_text().to_string(),
    )?;
    Ok(true)
}

/// `{rel}:{line}`: a mention's element.
fn element_of(c: &MdCorpus, m: &Mn) -> String {
    format!("{}:{}", c.docs[m.d].rel, m.line)
}

/// A hand-written condition, evaluated by the host on the selected mentions' views.
fn evaluate_host(
    host: Option<&crate::host::Host>,
    id: u64,
    els: &[Mn],
    ctx: &Ctx,
    failed: &std::cell::RefCell<Option<RunError>>,
) -> Vec<Found> {
    let views: Vec<Value> = els
        .iter()
        .filter_map(|m| m.view.as_deref().cloned())
        .collect();
    match host.map(|h| h.evaluate(id, &views, ctx)) {
        Some(Ok(found)) => found,
        Some(Err(e)) => {
            failed.borrow_mut().get_or_insert(RunError::Unsupported(e));
            Vec::new()
        }
        None => {
            failed.borrow_mut().get_or_insert(RunError::Unsupported(
                "a hand-written condition, and no host to evaluate it".into(),
            ));
            Vec::new()
        }
    }
}

/// `beLinked()`: each mention that is not a link; with `{ fix }`, the caller's functions called
/// back once per record and once per mention, its configuration findings first, and the repair
/// of each mention when the configuration holds.
fn be_linked(
    c: &MdCorpus,
    els: &[Mn],
    ctx: &Ctx,
    fix: Option<&(MentionFix, crate::corpus_rule::Pat)>,
    host: Option<&crate::host::Host>,
    failed: &std::cell::RefCell<Option<RunError>>,
) -> Vec<Found> {
    let plain: Vec<&Mn> = els.iter().filter(|m| !m.linked).collect();
    if let Some(f) = fix {
        let bound = f.0.bind(host).and_then(|()| {
            let views: Vec<Value> = els
                .iter()
                .filter_map(|m| m.view.as_deref().cloned())
                .collect();
            f.0.prefetch_mention_keys(host, &views)
        });
        if let Err(e) = bound {
            failed.borrow_mut().get_or_insert(e);
            return Vec::new();
        }
    }
    let key = |m: &Mn| match fix {
        Some(f) => match f.0.mention_key(host, &m.groups, || {
            m.view.as_deref().cloned().unwrap_or(Value::Null)
        }) {
            Ok(k) => k,
            Err(e) => {
                failed.borrow_mut().get_or_insert(e);
                None
            }
        },
        None => crate::mention_fix::bug_key(&m.groups),
    };
    let config = match fix {
        Some(f) => {
            crate::mention_fix::config_findings(&f.0, &els.iter().map(key).collect::<Vec<_>>(), ctx)
        }
        None => Vec::new(),
    };
    let repairs = match fix {
        Some(f) if config.is_empty() => {
            let ms: Vec<crate::mention_fix::M> = plain
                .iter()
                .map(|m| crate::mention_fix::M {
                    d: m.d,
                    line: m.line,
                    text: &m.text,
                    in_code: m.in_code,
                    span: m.span,
                    key: key(m),
                })
                .collect();
            Some(crate::mention_fix::repairs(c, &f.0, &f.1.re, &ms))
        }
        _ => None,
    };
    let mut out = config;
    for (i, m) in plain.iter().enumerate() {
        let text = collapse_ws(&m.text);
        let repair = repairs.as_ref().map(|r| &r[i]);
        let why = match repair {
            Some(Repair::Refused(r)) => format!(" — not fixed: {r}"),
            _ => String::new(),
        };
        let message = format!(
            "{}{why}",
            if m.in_code {
                format!("\"{text}\" is in inline code, not a link")
            } else {
                format!("\"{text}\" is not a link")
            }
        );
        let ctx =
            ctx.with_suggestion(Some(ctx.suggestion.clone().unwrap_or_else(|| {
                (if m.in_code { LINK_CODE } else { LINK_IT }).to_string()
            })));
        let fix = match repair {
            Some(Repair::Fix { fix, .. }) => Some(fix.clone()),
            _ => None,
        };
        out.push(md_violation(
            &ctx,
            &element_of(c, m),
            &c.file(m.d),
            m.line,
            &message,
            Some(&c.docs[m.d].text),
            fix,
        ));
    }
    out
}

/// One mention `appearInTheCitedFile` judges, and how its findings are made.
struct Cite<'a> {
    c: &'a MdCorpus,
    m: &'a Mn,
    ctx: &'a Ctx,
    /// `rel → `name` `path``
    element: String,
}

impl Cite<'_> {
    fn group(&self, k: &str) -> Option<String> {
        self.m
            .groups
            .get(k)
            .and_then(Value::as_str)
            .map(str::to_string)
    }
    /// A finding on this mention; `cannot`: the rule cannot judge it (`bypassFilters`).
    fn finding(&self, message: &str, suggestion: &str, cannot: bool) -> Found {
        let mut f = md_violation(
            self.ctx,
            &self.element,
            &self.c.file(self.m.d),
            self.m.line,
            message,
            Some(&self.c.docs[self.m.d].text),
            None,
        );
        f.v.suggestion = Some(suggestion.to_string());
        f.v.bypass_filters = cannot;
        f
    }
    /// `readReference`: the name (and the last segment of it judged) and the path, each captured
    /// and each in a code span of its own, the name one this rule can look for; else the finding
    /// that says why the rule cannot judge it.
    fn read_reference(&self) -> Result<(String, String, String), Box<Found>> {
        let quoted = format!("\"{}\"", collapse_ws(&self.m.text));
        for group in ["name", "path"] {
            if self.group(group).is_none() {
                return Err(Box::new(self.finding(
                    &format!("{quoted}: the pattern's \"{group}\" group did not capture here, so this rule cannot judge it"),
                    &format!("Make the \"{group}\" group required in the pattern, so every match captures it."),
                    true,
                )));
            }
        }
        for group in ["name", "path"] {
            if !self
                .m
                .code_groups
                .as_ref()
                .is_some_and(|cg| cg.iter().any(|x| x == group))
            {
                return Err(Box::new(self.finding(
                    &format!("{quoted}: the {group} is not inside one code span, so this rule cannot judge it as code"),
                    "Write the name and the path each in its own code span, as `name` (`path`).",
                    true,
                )));
            }
        }
        let name = self.group("name").unwrap_or_default();
        let path = self.group("path").unwrap_or_default();
        let judged = name.rsplit('.').next().unwrap_or("").to_string();
        if !is_identifier(&judged) && !mutant!(NameRuleRemoved) {
            return Err(Box::new(self.finding(
                &format!(
                    "`{name}` is not a name this rule can look for{}",
                    if judged == name {
                        String::new()
                    } else {
                        format!(" (it judges the last segment, \"{judged}\")")
                    }
                ),
                "Write the identifier itself: two or more letters, digits, `_` or `$`, not starting with a digit.",
                true,
            )));
        }
        Ok((name, judged, path))
    }
}

/// `appearInTheCitedFile` on one mention (`readReference`, then the cited file): a finding, or
/// none when the name is in the file.
fn cited_finding(
    c: &MdCorpus,
    m: &Mn,
    ctx: &Ctx,
    index: &PathIndex,
    has_token: &dyn Fn(&str, &str) -> bool,
) -> Option<Found> {
    let g = |k: &str| m.groups.get(k).and_then(Value::as_str).map(str::to_string);
    let cite = Cite {
        c,
        m,
        ctx,
        element: format!(
            "{} → `{}` `{}`",
            c.docs[m.d].rel,
            g("name").unwrap_or_default(),
            g("path").unwrap_or_default()
        ),
    };
    let (name, judged, path) = match cite.read_reference() {
        Ok(read) => read,
        Err(finding) => return Some(*finding),
    };
    match index.classify(&path) {
        Cited::Ambiguous(candidates) => Some(cite.finding(
            &format!("`{name}`: \"{path}\" matches {} files ({}), so this rule cannot judge which file is cited", candidates.len(), candidates.join(", ")),
            "Write enough of the path to name one file.",
            true,
        )),
        Cited::Broken => Some(cite.finding(
            &format!("`{name}`: \"{path}\" does not exist in this corpus, so `{judged}` cannot appear in it"),
            "Cite the file's path as it is in the corpus. A pointers().resolve() rule over the same corpus, if you run one, reports this pointer too, under its own id; its waivers do not cover this rule.",
            false,
        )),
        Cited::Resolved(rel) if rel == c.docs[m.d].rel => Some(cite.finding(
            &format!("`{name}`: \"{path}\" is the document this reference sits in, whose own text holds the name, so this rule cannot judge it"),
            "Cite the code the sentence means, not the document itself.",
            true,
        )),
        Cited::Resolved(rel) => {
            if has_token(&rel, &judged) || mutant!(CitedTokenAlways) {
                return None;
            }
            let id = ctx.rule_id.clone().unwrap_or_else(|| "<rule id>".into());
            Some(cite.finding(
                &format!(
                    "`{judged}` is not in {rel}, as code or as text{}",
                    if judged == name {
                        String::new()
                    } else {
                        format!(" (judged as the last segment of `{name}`)")
                    }
                ),
                &format!("If it was renamed, write its new name. If it moved, cite the file it moved to. If this name belongs to another pointer in the sentence, reword so each name sits beside its own. If the sentence cites old code on purpose, waive it here with <!-- eess-exclude {id}: <reason> -->."),
                false,
            ))
        }
    }
}

/// `collectViolations`: the unread mentions the predicates reach (`reachedUnread`, `withUnread`),
/// after the findings on what the predicates could not decide; with how many there are.
fn reached_unread(
    rule: &MentionRule,
    c: &MdCorpus,
    unread: &[Mn],
    ctx: &Ctx,
    base: &Receipt,
) -> (Vec<Found>, usize) {
    let mut reached: Vec<&Mn> = Vec::new();
    let mut undecided = Vec::new();
    // `reachedUnread`'s `membership([p], 'all', seen)` (finding 5665).
    let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
    for u in unread {
        let mut left = false;
        let mut causes = Vec::new();
        for p in &rule.chain.preds {
            match fold([p.judge(c, u)], true) {
                M::Throws | M::Yes => {}
                M::No | M::Pending => {
                    left = true;
                    break;
                }
                M::Unknown(x) => causes.extend(x),
            }
        }
        if left {
            continue;
        }
        reached.push(u);
        undecided.extend(causes);
    }
    let why = if base.examined == 0 {
        " It is why this rule examined nothing."
    } else {
        ""
    };
    let findings: Vec<Found> = reached
        .iter()
        .map(|u| {
            let cause = u.unread.unwrap_or("");
            unread_finding(
                UNREAD_MENTION,
                &element_of(c, u),
                &c.file(u.d),
                u.line,
                &format!("\"{}\" sits in {}, which this rule does not read, so this rule cannot judge it.{why}", collapse_ws(&u.text), where_of(cause)),
                remedy_of(cause),
            )
        })
        .collect();
    if findings.is_empty() && undecided.is_empty() {
        return (Vec::new(), 0);
    }
    let mut out = undecided_findings(&undecided, ctx, &base.found);
    let n = out.len() + findings.len();
    out.extend(findings);
    (out, n)
}

pub fn violations_with(
    rule: &MentionRule,
    c: &MdCorpus,
    host: Option<&crate::host::Host>,
) -> Result<Receipt, RunError> {
    if rule
        .chain
        .conds
        .iter()
        .any(|x| matches!(x, MentionCond::AppearInTheCitedFile))
    {
        rule.refuse_code_reference()?;
    }
    let pattern = Pattern::new(&rule.source, &rule.flags).map_err(RunError::Config)?;
    let (mut elements, mut unread) = collect_mentions(rule, c, &pattern)?;
    if reads_views(rule) && !bind_views(rule, c, &mut elements, &mut unread, host)? {
        return Ok(Receipt::default());
    }
    let failed: std::cell::RefCell<Option<RunError>> = std::cell::RefCell::new(None);
    let locate = |e: &Mn| (e.d, e.line);
    let index = PathIndex::new(&c.files);
    let tokens: std::cell::RefCell<HashMap<String, HashSet<String>>> =
        std::cell::RefCell::new(HashMap::new());
    let has_token = |rel: &str, name: &str| -> bool {
        let mut t = tokens.borrow_mut();
        let set = t.entry(rel.to_string()).or_insert_with(|| {
            let text = c.read_file(rel).unwrap_or_default();
            text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'))
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        });
        set.contains(name)
    };
    let evaluate = |cond: &MentionCond, els: &[Mn], ctx: &Ctx| -> Vec<Found> {
        match cond {
            MentionCond::Empty(_) => Vec::new(),
            MentionCond::Host { id, .. } => evaluate_host(host, *id, els, ctx, &failed),
            MentionCond::NotExist => els
                .iter()
                .map(|m| {
                    let at = element_of(c, m);
                    md_violation(
                        ctx,
                        &at,
                        &c.file(m.d),
                        m.line,
                        &format!("{at} should not exist"),
                        None,
                        None,
                    )
                })
                .collect(),
            MentionCond::BeLinked(fix) => be_linked(c, els, ctx, fix.as_deref(), host, &failed),
            MentionCond::AppearInTheCitedFile => els
                .iter()
                .filter_map(|m| cited_finding(c, m, ctx, &index, &has_token))
                .collect(),
        }
    };
    let reached = |ctx: &Ctx, base: &Receipt| reached_unread(rule, c, &unread, ctx, base);
    let run = Run {
        elements,
        noun: "mentions",
        unit: None,
        of: None,
        locate: &locate,
        visible: None,
        own_sections: Vec::new(),
        miss_reason: "this rule does not read it",
        extra: Some(&reached),
    };
    let receipt = corpus_rule::violations(&rule.chain, c, &run, &evaluate)?;
    match failed.into_inner() {
        Some(e) => Err(e),
        None => Ok(receipt),
    }
}

/// A mention `find_with` found in document `d`, as a predicate reads it.
pub fn mention_of(d: usize, m: &Arc<Mention>) -> Mn {
    Mn {
        d,
        line: usize_of(m.line),
        text: (*m.text).into(),
        groups: groups_of(&m.groups),
        in_code: m.in_code,
        linked: m.link.is_some(),
        span: m.span,
        code_groups: m
            .code_groups
            .as_ref()
            .map(|a| Rc::new(a.iter().map(ToString::to_string).collect())),
        unread: None,
        found: Some(Arc::clone(m)),
        view: None,
        view_text: None,
    }
}

/// A mention `find_with` could not read in document `d` (`asSeen`).
pub fn unread_of(d: usize, u: &UnreadMention) -> Mn {
    let cause = where_cause(u.cause);
    Mn {
        d,
        line: usize_of(u.line),
        text: (*u.text).into(),
        groups: groups_of(&u.groups),
        in_code: false,
        linked: false,
        span: None,
        code_groups: None,
        unread: Some(cause),
        found: None,
        view: None,
        view_text: None,
    }
}

fn groups_of(groups: &[(Arc<str>, Box<str>)]) -> Rc<Map<String, Value>> {
    Rc::new(crate::handoff::mentions::groups_json(groups))
}

fn where_cause(cause: &str) -> &'static str {
    match cause {
        "html-block" => "html-block",
        "html-link" => "html-link",
        "reference-link" => "reference-link",
        "definition-title" => "definition-title",
        "image-alt" => "image-alt",
        _ => "image-title",
    }
}

/// `validateMentionPattern`: a pattern that matches the empty string is refused.
pub fn validate_pattern(source: &str, flags: &str) -> Result<(), RunError> {
    let re = crate::re::Re::new(source, flags).map_err(RunError::Config)?;
    if re.test(&[]) {
        return Err(RunError::Config(format!(
            "mentions: the pattern /{source}/{flags} matches the empty string, so every position in every document would be a mention. Write a pattern that needs at least one character."
        )));
    }
    Ok(())
}

/// Each `areSelfMentions` predicate's keys, asked once of every mention's view and every document.
pub fn bind_self_keys(
    rule: &MentionRule,
    c: &MdCorpus,
    mentions: &[Mn],
    host: Option<&crate::host::Host>,
) -> Result<(), RunError> {
    for p in &rule.chain.preds {
        for leaf in p.leaves() {
            if let MentionLeaf::SelfMention(k) = leaf {
                let views: Vec<&str> = mentions
                    .iter()
                    .filter_map(|m| m.view_text.as_deref())
                    .collect();
                k.mention.prefetch_texts(host, &views)?;
                let docs: Vec<Value> = c
                    .docs
                    .iter()
                    .map(|d| serde_json::json!({ "$document": d.rel }))
                    .collect();
                k.document.prefetch(host, &docs)?;
            }
        }
    }
    Ok(())
}

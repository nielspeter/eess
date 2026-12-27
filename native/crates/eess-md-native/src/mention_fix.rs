//! `beLinked({ fix })` (`conditions/be-linked.ts`): the configuration findings, and each plain
//! mention's repair (a link to the one record its key names) or why it is not fixed, with the
//! checks a repair must pass (`model/mention-context.ts`, `model/destination.ts`) and
//! `fixesThatKeepTheDocument` (`model/fix-check.ts`). The fix's functions are the stand-ins of
//! `stand_in.rs`; its records are data.
use crate::num::{isize_of, usize_of};
use eess_kernel::words::Words;
use std::collections::HashSet;

use serde_json::{Value, json};

use crate::builder::{Ctx, Found, RunError, md_violation};
use crate::corpus_rule::Pat;
use crate::handoff::tree::{At, MdNode};
use crate::link_rule::MdCorpus;
use crate::parse::with_root;
use crate::re::{Re, Text, js_space, string, units};

pub const MENTION_FIX_CONFIG: &str = "md/mention-fix-config";

/// A function of a record: a property read stood in for by its text, or the caller's own, called
/// back (`host.rs`).
#[derive(Clone, Debug)]
pub enum RecordFn {
    Property(String),
    Host(std::rc::Rc<crate::host::HostCall>),
}

/// `key.mention`: the stand-in of eess-md's own tests (`bug_key`), or the caller's own, called back
/// on each mention's view.
#[derive(Clone, Debug)]
pub enum MentionKey {
    Bug,
    Host(std::rc::Rc<crate::host::HostCall>),
}

/// `MentionFix<R>`: its records (data, or the caller's own values by reference), keyed and
/// targeted by its functions.
#[derive(Clone, Debug)]
pub struct MentionFix {
    pub records: Vec<Value>,
    pub label: String,
    /// `key.record`
    pub record_key: RecordFn,
    /// `target`
    pub target: RecordFn,
    /// `key.mention`
    pub mention_key: MentionKey,
    pub foreign: Pat,
    /// Each record's key and target, read once before the run ([`MentionFix::bind`]).
    bound: std::cell::RefCell<Option<Bound>>,
}

/// Each record's key (none where `key.record` gave none) and target, by the record's index.
type Bound = (Vec<Option<String>>, Vec<String>);

/// A key or a target as eess-md reads what a function returned: a string, a number as JavaScript
/// writes it, `undefined` for none.
fn returned_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

impl MentionFix {
    pub fn new(
        records: Vec<Value>,
        label: String,
        record_key: RecordFn,
        target: RecordFn,
        mention_key: MentionKey,
        foreign: Pat,
    ) -> MentionFix {
        MentionFix {
            records,
            label,
            record_key,
            target,
            mention_key,
            foreign,
            bound: std::cell::RefCell::new(None),
        }
    }

    /// Reads every record's key and target, calling the caller's functions back once per record.
    pub fn bind(&self, host: Option<&crate::host::Host>) -> Result<(), RunError> {
        if self.bound.borrow().is_some() {
            return Ok(());
        }
        let read = |f: &RecordFn| -> Result<Vec<Option<String>>, RunError> {
            match f {
                RecordFn::Property(p) => Ok(self
                    .records
                    .iter()
                    .map(|r| r.get(p).and_then(returned_text))
                    .collect()),
                RecordFn::Host(h) => {
                    h.prefetch(host, &self.records)?;
                    Ok(self
                        .records
                        .iter()
                        .map(|r| h.known(r).as_ref().and_then(returned_text))
                        .collect())
                }
            }
        };
        let keys = read(&self.record_key)?;
        let targets = read(&self.target)?
            .into_iter()
            .map(Option::unwrap_or_default)
            .collect();
        self.bound.replace(Some((keys, targets)));
        Ok(())
    }

    /// The key `key.mention` gives a mention: `view` is the mention as the caller's function reads it.
    pub fn mention_key(
        &self,
        host: Option<&crate::host::Host>,
        groups: &serde_json::Map<String, Value>,
        view: impl FnOnce() -> Value,
    ) -> Result<Option<String>, RunError> {
        match &self.mention_key {
            MentionKey::Bug => Ok(bug_key(groups)),
            MentionKey::Host(h) => Ok(returned_text(&h.call(host, &view())?)),
        }
    }

    /// The mentions' keys asked of the caller's function in one call (nothing for the stand-in).
    pub fn prefetch_mention_keys(
        &self,
        host: Option<&crate::host::Host>,
        views: &[Value],
    ) -> Result<(), RunError> {
        match &self.mention_key {
            MentionKey::Bug => Ok(()),
            MentionKey::Host(h) => h.prefetch(host, views),
        }
    }

    /// Whether `key.mention` is the caller's own function (its mentions' views are needed).
    pub fn reads_mentions(&self) -> bool {
        matches!(self.mention_key, MentionKey::Host(_))
    }

    /// `checkedFix`: the foreign pattern, without `g` and `y`, that may not match the empty string.
    pub fn checked(&self, words: &Words) -> Result<Pat, RunError> {
        let copy = self.foreign.derived(
            &self.foreign.source,
            &self.foreign.flags.replace(['g', 'y'], ""),
        );
        if copy.re.test(&[]) {
            return Err(RunError::Config(format!(
                "{}: the fix's foreign {} matches the empty string, so it would refuse every fix. Write a pattern that needs at least one character.",
                words.step("beLinked"),
                self.foreign.written()
            )));
        }
        Ok(copy)
    }
    /// Record `i`'s key (bound by [`MentionFix::bind`]).
    fn key_of(&self, i: usize) -> Option<String> {
        self.bound
            .borrow()
            .as_ref()
            .and_then(|(k, _)| k.get(i).cloned().flatten())
    }
    /// Record `i`'s target (bound by [`MentionFix::bind`]).
    fn target_of(&self, i: usize) -> String {
        self.bound
            .borrow()
            .as_ref()
            .and_then(|(_, t)| t.get(i).cloned())
            .unwrap_or_default()
    }
}

/// What a fix needs of a mention.
pub struct M<'a> {
    pub d: usize,
    pub line: usize,
    pub text: &'a str,
    pub in_code: bool,
    pub span: Option<(usize, usize)>,
    /// `key.mention(m)`
    pub key: Option<String>,
}

pub enum Repair {
    Fix {
        fix: Value,
        url: String,
        start: usize,
        end: usize,
        replacement: String,
    },
    Refused(String),
}

fn collapse(s: &str) -> String {
    let mut out = Text::new();
    let mut space = false;
    for c in units(s) {
        if js_space(c) {
            if !space {
                out.push(0x20);
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    string(&out)
}

/// `configFindings`
pub fn config_findings(fix: &MentionFix, keys: &[Option<String>], ctx: &Ctx) -> Vec<Found> {
    let finding = |message: String, suggestion: &str| {
        let mut f = md_violation(
            &ctx.with_suggestion(Some(suggestion.to_string())),
            &format!(
                "{}: {} fix over {}",
                ctx.rule,
                ctx.words.step("beLinked"),
                fix.label
            ),
            "",
            0,
            &message,
            None,
            None,
        );
        f.v.rule_id = Some(MENTION_FIX_CONFIG.to_string());
        f.v.bypass_filters = true;
        f
    };
    if fix.records.is_empty() {
        return vec![finding(
            format!(
                "the fix's records, \"{}\", hold no record, so no mention can be fixed",
                fix.label
            ),
            "Pass the records your mentions name, from every source the corpus names.",
        )];
    }
    let mut record_keys: Vec<String> = Vec::new();
    for i in 0..fix.records.len() {
        let k = fix.key_of(i).unwrap_or_default();
        if !record_keys.contains(&k) {
            record_keys.push(k);
        }
    }
    if keys.iter().flatten().any(|k| record_keys.contains(k)) {
        return Vec::new();
    }
    let sample = keys
        .iter()
        .flatten()
        .next()
        .map_or("no key at all".to_string(), |k| format!("\"{k}\""));
    vec![finding(
        format!(
            "no mention's key meets a record's: the mentions give {sample}, the records \"{}\" give \"{}\"",
            fix.label,
            record_keys.first().cloned().unwrap_or_default()
        ),
        "Make key.mention and key.record produce the same key for a mention and the record it names.",
    )]
}

/// `isRepoPath`
fn is_repo_path(path: &str) -> bool {
    let normal = crate::resolve::posix_normalize(path);
    !path.starts_with('/') && normal != ".." && !normal.starts_with("../")
}

fn external(target: &str) -> bool {
    Re::fixed(r"^([a-z][a-z0-9+.-]*:|\/\/)", "i").test_str(target)
}

/// `writeDestination(target)`
fn write_destination(target: &str) -> Option<String> {
    if Re::fixed(r"&[#A-Za-z0-9]+;", "").test_str(target)
        || Re::fixed(r"[<>\\\n]", "").test_str(target)
    {
        return None;
    }
    Some(if Re::fixed(r"[\s()]", "").test_str(target) {
        format!("<{target}>")
    } else {
        target.to_string()
    })
}

/// `destinationOf(target, from)`
fn destination_of(target: &str, from: &str) -> Result<String, String> {
    let url = external(target);
    if Re::fixed(r"&[#A-Za-z0-9]+;", "").test_str(target) {
        return Err(format!(
            "its target \"{target}\" holds an entity, which a link destination would decode"
        ));
    }
    if Re::fixed(r"[<>\\\n]", "").test_str(target)
        || (!url && Re::fixed(r"[#?]", "").test_str(target))
    {
        return Err(format!(
            "its target \"{target}\" cannot be written as a link destination"
        ));
    }
    if !url && !is_repo_path(target) {
        return Err(format!(
            "its target \"{target}\" is not a path inside the repository"
        ));
    }
    let written = if url {
        target.to_string()
    } else {
        crate::resolve::relative_link_path(from, target)
    };
    write_destination(&written)
        .ok_or_else(|| format!("its target \"{target}\" cannot be written as a link destination"))
}

// ---------------------------------------------------------------- mentionContext

const JOINED_BY_LINE: [&str; 5] = ["list", "listItem", "table", "tableRow", "blockquote"];
const INLINE: [&str; 9] = [
    "text",
    "inlineCode",
    "emphasis",
    "strong",
    "link",
    "delete",
    "break",
    "image",
    "html",
];
const LEAF_BLOCKS: [&str; 5] = ["paragraph", "heading", "tableCell", "code", "definition"];

fn visible<N: MdNode>(node: &N) -> String {
    let kind = node.kind();
    if kind == "break" {
        return "\n".into();
    }
    if let Some(v) = node.value() {
        return v.to_string();
    }
    if !node.has_kids() {
        return String::new();
    }
    let sep = if JOINED_BY_LINE.contains(&kind) {
        "\n"
    } else {
        ""
    };
    node.kids()
        .iter()
        .map(visible)
        .collect::<Vec<_>>()
        .join(sep)
}

fn holds<N: MdNode>(node: &N, line: usize) -> bool {
    node.has_position() && {
        let start = usize_of(node.at(At::StartLine).unwrap_or(0));
        let end = usize_of(node.at(At::EndLine).unwrap_or(0));
        start <= line && line <= end
    }
}

/// `mentionContext(doc, line)`: the texts around a line, and whether it sits in a table.
fn mention_context(c: &MdCorpus, d: usize, line: usize) -> (Vec<String>, bool) {
    let (mut texts, in_table) = with_root!(&*c.tree(d), |root| context_in(root, line));
    texts.extend(
        c.models[d]
            .sections
            .iter()
            .filter(|s| usize_of(s.line) <= line && line <= usize_of(s.end_line))
            .map(|s| s.name.to_string()),
    );
    (texts, in_table)
}

/// [`mention_context`]'s texts from the tree.
fn context_in<N: MdNode>(root: &N, line: usize) -> (Vec<String>, bool) {
    let mut chain: Vec<&N> = Vec::new();
    let mut current: &N = root;
    while current.has_kids() {
        let Some(next) = current
            .kids()
            .iter()
            .find(|k| holds(*k, line) && !INLINE.contains(&k.kind()))
        else {
            break;
        };
        chain.push(next);
        current = next;
        if LEAF_BLOCKS.contains(&next.kind()) {
            break;
        }
    }
    let mut texts = Vec::new();
    let in_table = chain.iter().any(|n| n.kind() == "tableRow");
    let top = chain.first().copied();
    if let Some(top) = top.filter(|t| t.kind() == "blockquote") {
        texts.push(visible(top));
    } else {
        let innermost = chain.iter().rposition(|n| n.kind() == "listItem");
        for (i, n) in chain.iter().enumerate() {
            match n.kind() {
                "listItem" => {
                    if Some(i) == innermost {
                        texts.push(visible(*n));
                    } else {
                        texts.push(
                            n.kids()
                                .iter()
                                .filter(|k| k.kind() == "paragraph")
                                .map(visible)
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                    }
                }
                "tableRow" => {
                    texts.push(visible(*n));
                    if let Some(table) = i
                        .checked_sub(1)
                        .map(|j| chain[j])
                        .filter(|t| t.kind() == "table")
                        && let Some(header) = table.kids().first()
                        && !std::ptr::eq(header, *n)
                    {
                        texts.push(visible(header));
                    }
                }
                "paragraph" | "heading" if innermost.is_none() && !in_table => {
                    texts.push(visible(*n))
                }
                _ => {}
            }
        }
        if let Some(top) = top.filter(|t| matches!(t.kind(), "list" | "table")) {
            let siblings = root.kids();
            if let Some(at) = siblings.iter().position(|s| std::ptr::eq(s, top))
                && let Some(before) = at
                    .checked_sub(1)
                    .map(|j| &siblings[j])
                    .filter(|b| b.kind() == "paragraph")
            {
                texts.push(visible(before));
            }
        }
    }
    (texts, in_table)
}

// ---------------------------------------------------------------- fixesThatKeepTheDocument

const BLOCKS: [&str; 14] = [
    "paragraph",
    "heading",
    "list",
    "listItem",
    "table",
    "tableRow",
    "tableCell",
    "blockquote",
    "code",
    "html",
    "definition",
    "thematicBreak",
    "yaml",
    "footnoteDefinition",
];
const MARKS: [&str; 3] = ["emphasis", "strong", "delete"];

#[derive(PartialEq)]
struct Shape {
    blocks: Vec<String>,
    marks: Vec<String>,
    links: Vec<String>,
}

fn text_of<N: MdNode>(node: &N) -> String {
    if node.kind() == "inlineCode" {
        return format!("`{}`", node.value().unwrap_or(""));
    }
    if let Some(v) = node.value() {
        return v.to_string();
    }
    node.kids().iter().map(text_of).collect()
}

fn link_key(url: &str, text: &str) -> String {
    format!("{url}\u{0}{text}")
}

/// `shapeOf(root)`
fn shape_of<N: MdNode>(root: &N) -> Shape {
    struct W {
        blocks: Vec<String>,
        marks: Vec<String>,
        links: Vec<String>,
        text: String,
    }
    impl W {
        fn flush(&mut self) {
            if !self.text.is_empty() {
                self.blocks.push(format!("text:{}", self.text));
            }
            self.text.clear();
        }
        fn walk<N: MdNode>(&mut self, node: &N) {
            let kind = node.kind();
            let s = |field: Option<&str>| field.unwrap_or("").to_string();
            let block = BLOCKS.contains(&kind);
            if block {
                self.flush();
                let detail = match kind {
                    "definition" => format!(
                        "{}|{}|{}",
                        s(node.identifier()),
                        s(node.url()),
                        s(node.title())
                    ),
                    "heading" => node.depth().unwrap_or(0).to_string(),
                    "footnoteDefinition" => s(node.identifier()),
                    _ => String::new(),
                };
                self.blocks.push(format!("{kind}:{detail}"));
            }
            if MARKS.contains(&kind) {
                self.marks.push(kind.to_string());
            }
            if kind == "link" {
                self.links.push(link_key(&s(node.url()), &text_of(node)));
            }
            if kind == "linkReference" || kind == "imageReference" {
                self.marks.push(format!("{kind}:{}", s(node.identifier())));
            }
            if kind == "footnoteReference" {
                self.marks
                    .push(format!("footnote:{}", s(node.identifier())));
            }
            if kind == "image" {
                self.blocks
                    .push(format!("image:{}|{}", s(node.url()), s(node.alt())));
            }
            let value = node.value();
            if kind == "break" {
                self.text.push('\n');
            } else if kind == "inlineCode" {
                self.text.push_str(&format!("`{}`", value.unwrap_or("")));
            } else if let (Some(v), false) = (value, block) {
                self.text.push_str(v);
            } else if let (Some(v), true) = (value, block) {
                self.blocks.push(v.to_string());
            }
            for child in node.kids() {
                self.walk(child);
            }
            if block {
                self.flush();
                self.blocks.push(format!("/{kind}"));
            }
        }
    }
    let mut w = W {
        blocks: Vec::new(),
        marks: Vec::new(),
        links: Vec::new(),
        text: String::new(),
    };
    w.walk(root);
    w.flush();
    Shape {
        blocks: w.blocks,
        marks: w.marks,
        links: w.links,
    }
}

/// `shapeOf(parseMarkdown(text))`
fn shape_of_text(text: &[u16]) -> Shape {
    with_root!(&crate::cmd::corpus::tree_once(&string(text)), |root| {
        shape_of(root)
    })
}

/// `written(text, fixes)`: the fixes applied from the last.
fn written(text: &[u16], fixes: &[(usize, usize, &str)]) -> Text {
    let mut out = text.to_vec();
    let mut sorted: Vec<&(usize, usize, &str)> = fixes.iter().collect();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.0));
    for (start, end, replacement) in sorted {
        let mut next = out[..*start].to_vec();
        next.extend(units(replacement));
        next.extend_from_slice(&out[*end..]);
        out = next;
    }
    out
}

fn offset<N: MdNode>(node: &N, at: At) -> Option<usize> {
    node.at(at).map(usize_of)
}

fn index_of(text: &[u16], c: u16, from: usize) -> Option<usize> {
    text.get(from..)?
        .iter()
        .position(|x| *x == c)
        .map(|i| i + from)
}

/// `keepsShape(text, set, before)`
fn keeps_shape(text: &[u16], set: &[(usize, usize, &str, String)], before: &Shape) -> bool {
    let fixes: Vec<(usize, usize, &str)> = set.iter().map(|f| (f.0, f.1, f.2)).collect();
    let after = shape_of_text(&written(text, &fixes));
    let mut want: Vec<String> = before.links.clone();
    want.extend(set.iter().map(|f| f.3.clone()));
    want.sort();
    let mut got = after.links.clone();
    got.sort();
    after.blocks == before.blocks && after.marks == before.marks && got == want
}

/// `keepsAlone(root, text, f)`: the fix keeps the stretch of the document around it.
fn keeps_alone<N: MdNode>(root: &N, text: &[u16], f: &(usize, usize, &str, String)) -> bool {
    let kids = root.kids();
    let at = f.0;
    let Some(i) = kids.iter().position(|k| {
        offset(k, At::StartOffset).unwrap_or(0) <= at && at < offset(k, At::EndOffset).unwrap_or(0)
    }) else {
        return keeps_stretch(text, f, 0, text.len(), None);
    };
    let own = &kids[i];
    if own.kind() == "table" {
        let rows = own.kids();
        let row = rows.iter().find(|r| {
            offset(*r, At::StartOffset).unwrap_or(0) <= at
                && at < offset(*r, At::EndOffset).unwrap_or(0)
        });
        if let (Some(row), Some(head)) = (row, rows.first())
            && !std::ptr::eq(row, head)
        {
            let head_start = offset(head, At::StartOffset).unwrap_or(0);
            let delimiter = index_of(text, 0x0a, offset(head, At::EndOffset).unwrap_or(0));
            let after_delimiter = delimiter.and_then(|d| index_of(text, 0x0a, d + 1));
            let row_start = offset(row, At::StartOffset).unwrap_or(0);
            let row_end = offset(row, At::EndOffset).unwrap_or(text.len());
            if let (Some(_), Some(ad)) = (delimiter, after_delimiter)
                && ad < row_start
            {
                return keeps_stretch(
                    text,
                    f,
                    head_start,
                    row_end,
                    Some((head_start, ad + 1, row_start)),
                );
            }
        }
    }
    let start = if i == 0 {
        0
    } else {
        offset(&kids[i - 1], At::StartOffset).unwrap_or(0)
    };
    let end = if i == kids.len() - 1 {
        text.len()
    } else {
        offset(&kids[i + 1], At::EndOffset).unwrap_or(text.len())
    };
    keeps_stretch(text, f, start, end, None)
}

fn keeps_stretch(
    text: &[u16],
    f: &(usize, usize, &str, String),
    start: usize,
    end: usize,
    keep: Option<(usize, usize, usize)>,
) -> bool {
    if f.1 > end {
        return false;
    }
    let head: &[u16] = keep.map_or(&[], |k| &text[k.0..k.1]);
    let from = keep.map_or(start, |k| k.2);
    let lead: &[u16] = if keep.map_or(start, |k| k.0) > 0 {
        &[0x0a]
    } else {
        &[]
    };
    let mut local: Text = lead.to_vec();
    local.extend_from_slice(head);
    local.extend_from_slice(&text[from..end.min(text.len())]);
    let shift = isize_of(from) - isize_of(head.len()) - isize_of(lead.len());
    let moved = (
        usize_of(isize_of(f.0) - shift),
        usize_of(isize_of(f.1) - shift),
        f.2,
        f.3.clone(),
    );
    keeps_shape(&local, &[moved], &shape_of_text(&local))
}

/// `fixesThatKeepTheDocument(root, text, fixes)`: the indices of the fixes kept.
fn fixes_that_keep<N: MdNode>(
    root: &N,
    text: &[u16],
    fixes: &[(usize, usize, &str, String)],
) -> HashSet<usize> {
    let alone: Vec<usize> = (0..fixes.len())
        .filter(|&i| keeps_alone(root, text, &fixes[i]))
        .collect();
    if alone.is_empty() {
        return HashSet::new();
    }
    let before = shape_of(root);
    let set: Vec<(usize, usize, &str, String)> = alone.iter().map(|&i| fixes[i].clone()).collect();
    if keeps_shape(text, &set, &before) {
        return alone.into_iter().collect();
    }
    let mut kept: Vec<usize> = Vec::new();
    for &i in &alone {
        let mut trial: Vec<(usize, usize, &str, String)> =
            kept.iter().map(|&k| fixes[k].clone()).collect();
        trial.push(fixes[i].clone());
        if keeps_shape(text, &trial, &before) {
            kept.push(i);
        }
    }
    kept.into_iter().collect()
}

fn odd_backslashes_before(text: &[u16], at: usize) -> bool {
    let mut n = 0;
    while at > n && text[at - 1 - n] == u16::from(b'\\') {
        n += 1;
    }
    n % 2 == 1
}

/// `repairOf`
fn repair_of(c: &MdCorpus, fix: &MentionFix, foreign: &Re, m: &M, candidates: &[usize]) -> Repair {
    let refused = |s: &str| Repair::Refused(s.to_string());
    let Some(key) = &m.key else {
        return refused("its key names no record");
    };
    if m.in_code {
        return refused("it is in inline code");
    }
    // `candidates.length !== 1`; under its mutant, `candidates.length < 1` (`mutants.rs`).
    let refuses = if mutant!(MentionFixAtLeastOne) {
        candidates.is_empty()
    } else {
        candidates.len() != 1
    };
    if refuses {
        return Repair::Refused(if candidates.is_empty() {
            format!("no record holds {key}")
        } else {
            format!(
                "{} records hold {key}: {}",
                candidates.len(),
                candidates
                    .iter()
                    .map(|&r| fix.target_of(r))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        });
    }
    let record = candidates[0];
    let Some((start, end)) = m.span else {
        return refused(
            "its text in the source is not the mention as written (an entity, emphasis or line break in it, or an \"&\" before it that may be an entity)",
        );
    };
    if m.text.contains(['[', ']']) {
        return refused("a bracket in it would end the link text");
    }
    if Re::fixed(r"^[*_~]|[*_~\\]$", "").test_str(m.text) {
        return refused(
            "it starts or ends with a mark the link would change: \"*\", \"_\", \"~\" or \"\\\"",
        );
    }
    let text = units(&c.docs[m.d].text);
    let before = start.checked_sub(1).map(|i| text[i]);
    let mark = |u: Option<u16>| {
        u.is_some_and(|u| u == u16::from(b'*') || u == u16::from(b'_') || u == u16::from(b'~'))
    };
    if before == Some(u16::from(b'!')) {
        return refused("it follows \"!\", so a link would be an image");
    }
    if mark(before) || mark(text.get(end).copied()) {
        return refused(
            "it touches \"*\", \"_\" or \"~\", whose emphasis a link beside it would change",
        );
    }
    if odd_backslashes_before(&text, start) {
        return refused("it follows a backslash, which would escape the link");
    }
    if before == Some(u16::from(b']')) {
        return refused("it follows \"]\", so a link would join the brackets before it");
    }
    let (texts, in_table) = mention_context(c, m.d, m.line);
    if let Some(named) = texts.iter().find(|t| foreign.test_str(t)) {
        let shown: Vec<u16> = units(&collapse(named)).into_iter().take(60).collect();
        return Repair::Refused(format!(
            "another project is named around it: \"{}\"",
            string(&shown)
        ));
    }
    let target = fix.target_of(record);
    if in_table && target.contains('|') {
        return refused("its target holds \"|\", which would end its table cell");
    }
    let dest = match destination_of(&target, &c.docs[m.d].rel) {
        Ok(d) => d,
        Err(why) => return Repair::Refused(why),
    };
    let url = if dest.starts_with('<') {
        dest[1..dest.len() - 1].to_string()
    } else {
        dest.clone()
    };
    let replacement = format!("[{}]({dest})", m.text);
    Repair::Fix {
        fix: json!({ "file": c.file(m.d), "start": start, "end": end, "replacement": replacement, "describe": format!("{}:{} link \"{}\" → {dest}", c.docs[m.d].rel, m.line, m.text) }),
        url,
        start,
        end,
        replacement,
    }
}

/// `repairsFor` with `keptByTheDocument`: each plain mention's repair, in order.
pub fn repairs(c: &MdCorpus, fix: &MentionFix, foreign: &Re, plain: &[M]) -> Vec<Repair> {
    let mut holders: Vec<Vec<usize>> = Vec::new();
    for m in plain {
        let mut by_target: Vec<(String, usize)> = Vec::new();
        if let Some(k) = &m.key {
            for r in 0..fix.records.len() {
                if fix.key_of(r).as_ref() == Some(k) {
                    let t = fix.target_of(r);
                    match by_target.iter_mut().find(|(x, _)| *x == t) {
                        Some(slot) => slot.1 = r,
                        None => by_target.push((t, r)),
                    }
                }
            }
        }
        holders.push(by_target.into_iter().map(|(_, r)| r).collect());
    }
    let mut out: Vec<Repair> = plain
        .iter()
        .zip(&holders)
        .map(|(m, h)| repair_of(c, fix, foreign, m, h))
        .collect();
    // `keptByTheDocument`: per document, the fixes that keep it.
    let mut by_doc: Vec<(usize, Vec<usize>)> = Vec::new();
    for (i, r) in out.iter().enumerate() {
        if let Repair::Fix { .. } = r {
            match by_doc.iter_mut().find(|(d, _)| *d == plain[i].d) {
                Some(slot) => slot.1.push(i),
                None => by_doc.push((plain[i].d, vec![i])),
            }
        }
    }
    let mut refuse: Vec<usize> = Vec::new();
    for (d, list) in &by_doc {
        let fixes: Vec<(usize, usize, &str, String)> = list
            .iter()
            .filter_map(|&i| match &out[i] {
                Repair::Fix {
                    start,
                    end,
                    replacement,
                    url,
                    ..
                } => Some((
                    *start,
                    *end,
                    replacement.as_str(),
                    link_key(url, plain[i].text),
                )),
                Repair::Refused(_) => None,
            })
            .collect();
        let kept = with_root!(&*c.tree(*d), |root| {
            fixes_that_keep(root, &units(&c.docs[*d].text), &fixes)
        });
        for (k, &i) in list.iter().enumerate() {
            if !kept.contains(&k) {
                refuse.push(i);
            }
        }
    }
    for i in refuse {
        out[i] = Repair::Refused("a link here would change the document around it".into());
    }
    out
}

/// The mention key of the stand-in `(m) => m.groups["n"] === undefined ? undefined : `bug:${…}``.
pub fn bug_key(groups: &serde_json::Map<String, Value>) -> Option<String> {
    groups
        .get("n")
        .and_then(Value::as_str)
        .map(|n| format!("bug:{n}"))
}

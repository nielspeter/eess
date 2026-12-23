//! The record-mention rule, copied from proto/md-mention-rule/src/main.rs (proven there); its
//! `main` is the function `rule` here, which also hands back the linked mentions the target join reads.
use crate::num::{u32_of, usize_of};
use std::collections::{HashMap, HashSet};
use std::path::Path;

use eess_kernel::fail::{Context, Fail};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use eess_kernel::exclusion_comments::{
    ExclusionComment, WarningKind, comment_covers, parse_exclusion_comments,
};

use crate::handoff::mentions::Pattern;
use crate::html::{collapse_ws, js_ws};
use crate::links::{self, Doc};
use crate::resolve::{self, Options, Rule, Target};

const BUILTIN_IGNORE: [&str; 7] = [
    "node_modules",
    ".git",
    "dist",
    "coverage",
    ".output",
    ".nuxt",
    ".vercel",
];

/// `walkFiles`: every file under `dir`, each directory sorted by name, symlinks left out.
pub fn walk(dir: &Path, rel: &str, acc: &mut Vec<String>) {
    let dir = dir.to_string_lossy();
    let ignored = |name: &str| BUILTIN_IGNORE.contains(&name);
    acc.extend(
        // `dir` is both where the walk starts and what its paths are relative to, so they do not
        // turn on a working directory: the walk reads `dir` as given.
        eess_kernel::file_walk::walk_files("", &dir, &dir, &ignored)
            .into_iter()
            .map(|path| {
                if rel.is_empty() {
                    path
                } else {
                    format!("{rel}/{path}")
                }
            }),
    );
}

pub fn in_roots(roots: &[String], rel: &str) -> bool {
    roots.iter().any(|glob| match glob.strip_suffix("/**") {
        Some(dir) => rel
            .strip_prefix(dir)
            .and_then(|r| r.strip_prefix('/'))
            .is_some_and(|rest| !rest.is_empty() && !rest.split('/').any(|s| s.starts_with('.'))),
        None => glob == rel,
    })
}

pub fn read_text(root: &Path, rel: &str) -> Option<String> {
    read_text_or_why(root, rel).ok()
}

/// [`read_text`], or why the file cannot be read: a gate that reads a file its walk found does
/// not judge it as empty when the read fails (eess's `readFileSync` throws; finding 4987).
pub fn read_text_or_why(root: &Path, rel: &str) -> Result<String, Fail> {
    let bytes = std::fs::read(root.join(rel)).context(rel)?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => String::from_utf8_lossy(e.as_bytes()).into_owned(),
    })
}

// ---------- scripts/lib/record-mention.mjs ----------

pub struct Kind {
    pub kind: &'static str,
    word: &'static str,
    plural: &'static str,
    sep: &'static str,
    digits: u8,
    pub last: u64,
    in_range: &'static str,
}

pub const KINDS: [Kind; 5] = [
    Kind {
        kind: "bug",
        word: "bug",
        plural: "s?",
        sep: r"\s+",
        digits: 4,
        last: 80,
        in_range: r"00(?:[0-7]\d|80)",
    },
    Kind {
        kind: "plan",
        word: "plan",
        plural: "s?",
        sep: r"\s+",
        digits: 4,
        last: 106,
        in_range: r"0(?:0\d\d|10[0-6])",
    },
    Kind {
        kind: "spike",
        word: "spike",
        plural: "s?",
        sep: r"\s+",
        digits: 4,
        last: 69,
        in_range: r"00[0-6]\d",
    },
    Kind {
        kind: "proposal",
        word: "proposal",
        plural: "s?",
        sep: r"\s+",
        digits: 3,
        last: 28,
        in_range: r"0(?:[01]\d|2[0-8])",
    },
    Kind {
        kind: "adr",
        word: "ADR",
        plural: "",
        sep: "-",
        digits: 3,
        last: 10,
        in_range: r"0(?:0\d|10)",
    },
];

const TS_ARCHUNIT_BEFORE: &str = r"ts-archunit(?:'s)?\s+";

fn alternative(k: &Kind, n: &str) -> String {
    format!(r"\b(?<kind>{}){}{}(?<n>{})\b", k.word, k.plural, k.sep, n)
}

pub fn record_mention_source() -> String {
    KINDS
        .iter()
        .map(|k| {
            format!(
                "(?:(?<!{TS_ARCHUNIT_BEFORE})|(?!{}{}{}{}\\b)){}",
                k.word,
                k.plural,
                k.sep,
                k.in_range,
                alternative(k, &format!(r"\d{{{}}}", k.digits))
            )
        })
        .collect::<Vec<_>>()
        .join("|")
}

pub fn skipped_source() -> String {
    KINDS
        .iter()
        .map(|k| format!("{TS_ARCHUNIT_BEFORE}{}", alternative(k, k.in_range)))
        .collect::<Vec<_>>()
        .join("|")
}

/// The module that holds the record-mention rule's left-out records and their pins.
pub const LEFT_OUT_MODULE: &str = "scripts/lib/record-mention.mjs";

/// `LEFT_OUT` and `LEFT_OUT_REASON` of the checked repository's own `scripts/lib/record-mention.mjs`,
/// read at run time as data, as the gate imports them: no compiled-in copy, so the pins cannot
/// drift from the gate's (finding 6123: the stripped tree re-pinned the fold audit, and a copy kept
/// stock's pin).
pub struct LeftOut {
    /// Each left-out file and its pin, `{ path, sha256 }`, in the module's order.
    pub entries: Vec<(String, String)>,
    pub reason: String,
}

impl LeftOut {
    /// The two exports of the repository at `root`, or why they cannot be read as data.
    pub fn read(root: &Path) -> Result<LeftOut, Fail> {
        let module = root.join(LEFT_OUT_MODULE);
        let cannot =
            |why: String| Fail::new(format!("cannot read {LEFT_OUT_MODULE} as data: {why}"));
        let list =
            crate::ledger_lanes::imported(&module, LEFT_OUT_MODULE, "LEFT_OUT").map_err(cannot)?;
        let reason = crate::ledger_lanes::imported(&module, LEFT_OUT_MODULE, "LEFT_OUT_REASON")
            .map_err(cannot)?;
        let Value::String(reason) = reason else {
            return Err(cannot("`LEFT_OUT_REASON` is not a string".into()));
        };
        let Value::Array(list) = list else {
            return Err(cannot("`LEFT_OUT` is not an array".into()));
        };
        let entries = list
            .iter()
            .enumerate()
            .map(|(k, e)| {
                match (
                    e.get("path").and_then(Value::as_str),
                    e.get("sha256").and_then(Value::as_str),
                ) {
                    (Some(path), Some(sha)) => Ok((path.to_string(), sha.to_string())),
                    _ => Err(cannot(format!(
                        "LEFT_OUT[{k}] needs a string `path` and a string `sha256`"
                    ))),
                }
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(LeftOut { entries, reason })
    }

    fn paths(&self) -> HashSet<&str> {
        self.entries.iter().map(|(p, _)| p.as_str()).collect()
    }
}

fn replace_all(
    re: &regress::Regex,
    text: &str,
    with: impl Fn(&regress::Match) -> String,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for m in re.find_iter(text) {
        out.push_str(&text[last..m.start()]);
        out.push_str(&with(&m));
        last = m.end();
    }
    out.push_str(&text[last..]);
    out
}

/// `textHash`: link destinations blanked, CRLF read as LF, SHA-256 in hex.
fn text_hash(text: &str) -> String {
    let lf = text.replace("\r\n", "\n");
    let inline = crate::fixed_regex(r"\]\([^)\n]*\)", "g");
    let definition = crate::fixed_regex(r"^( {0,3}\[[^\]\n]+\]:)[^\n]*$", "gm");
    let a = replace_all(&inline, &lf, |_| "]()".to_string());
    let b = replace_all(&definition, &a, |m| {
        #[expect(
            clippy::expect_used,
            reason = "group 1 of the definition pattern is not optional: every match has it"
        )]
        let group = m.group(1).expect("group");
        a[group].to_string()
    });
    let digest = Sha256::digest(b.as_bytes());
    digest.iter().map(|x| format!("{x:02x}")).collect()
}

// ---------- scripts/lib/record-key.mjs ----------

pub fn lane_kind(folder: &str) -> Option<&'static str> {
    Some(match folder {
        "bugs" => "bug",
        "plans" => "plan",
        "spikes" => "spike",
        "proposals" => "proposal",
        _ => return None,
    })
}

/// `String(Number(digits))` for a run of ASCII digits.
pub fn js_number(digits: &str) -> String {
    let trimmed = digits.trim_start_matches('0');
    if trimmed.is_empty() {
        return "0".into();
    }
    if trimmed.len() <= 15 {
        return trimmed.to_string();
    }
    // Past 2^53 a number is not written digit for digit: JavaScript writes the shortest form that
    // reads back as the same double, as Rust's `{}` does (`{:.0}` wrote its exact digits).
    let n: f64 = trimmed.parse().unwrap_or(0.0);
    if n.is_infinite() {
        "Infinity".into()
    } else if n < 1e21 {
        format!("{n}")
    } else {
        format!("{n:e}").replace('e', "e+")
    }
}

pub fn record_key(kind: &str, number: &str) -> String {
    format!("{}:{}", kind.to_lowercase(), js_number(number))
}

/// The digits of `^(\d+)-`, any count from `min` to `max`.
fn numbered(segment: &str, min: usize, max: usize) -> Option<&str> {
    let n = segment.bytes().take_while(u8::is_ascii_digit).count();
    (n >= min && n <= max && segment.as_bytes().get(n) == Some(&b'-')).then(|| &segment[..n])
}

/// The digits of `^(\d+)-[^/]*\.md$`.
fn numbered_file(segment: &str, min: usize, max: usize) -> Option<&str> {
    let digits = numbered(segment, min, max)?;
    let rest = &segment[digits.len() + 1..];
    (rest.ends_with(".md") && !rest.contains('/')).then_some(digits)
}

pub fn record_key_of_path(rel: &str) -> Option<String> {
    let segments: Vec<&str> = rel.split('/').collect();
    let (kind, rest): (&str, &[&str]) = if segments[0] == "adr" {
        ("adr", &segments[1..])
    } else if segments[0] == "work" {
        (
            lane_kind(segments.get(1).copied().unwrap_or(""))?,
            &segments[2.min(segments.len())..],
        )
    } else {
        return None;
    };
    let rest: &[&str] = if kind == "adr" && rest.len() != 1 {
        &[]
    } else {
        rest
    };
    for (i, segment) in rest.iter().enumerate() {
        let m = if i == rest.len() - 1 {
            numbered_file(segment, 1, usize::MAX)
        } else {
            numbered(segment, 1, usize::MAX)
        };
        if let Some(digits) = m {
            return Some(record_key(kind, digits));
        }
    }
    None
}

/// `recordsOf`: each record as (key, target).
pub fn records_of(paths: &[String]) -> Vec<(String, String)> {
    let mut records = Vec::new();
    for rel in paths {
        let s: Vec<&str> = rel.split('/').collect();
        let (kind, rest): (&str, &[&str]) = if s[0] == "adr" && s.len() == 2 {
            ("adr", &s[1..])
        } else if s[0] == "work" {
            match lane_kind(s.get(1).copied().unwrap_or("")) {
                Some(kind) => (kind, &s[2..]),
                None => continue,
            }
        } else {
            continue;
        };
        let last = rest.last().copied().unwrap_or("");
        let before = &rest[..rest.len().saturating_sub(1)];
        if let Some(digits) = numbered_file(last, 3, 4)
            && !before.iter().any(|x| numbered(x, 3, 4).is_some())
        {
            records.push((record_key(kind, digits), rel.clone()));
            continue;
        }
        if rest.len() >= 2
            && last == "README.md"
            && let Some(digits) = numbered(rest[rest.len() - 2], 3, 4)
            && !rest[..rest.len() - 2]
                .iter()
                .any(|x| numbered(x, 3, 4).is_some())
        {
            records.push((record_key(kind, digits), rel.clone()));
        }
    }
    records
}

// ---------- findings ----------

const RECORD_MENTION_RULE: &str = crate::rule_ids::corpus::RECORD_MENTION_IS_A_LINK;
const RECORD_TARGET_RULE: &str = crate::rule_ids::corpus::RECORD_MENTION_TARGET;
const BECAUSE: &str =
    "a record named by number is one click from what it names only when it is a link";
const QUOTED: &str = "A quoted example goes in a fenced code block, which is not read; a mention takes no waiver here.";
pub use eess_kernel::violation::UNSUPPRESSABLE;

fn where_of(cause: &str) -> &'static str {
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

/// `text.replace(/\s+/g, ' ')`, without the trim.
fn collapse(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_ws = false;
    for c in text.chars() {
        if js_ws(c) {
            if !in_ws {
                out.push(' ');
            }
            in_ws = true;
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out
}

/// `generateCodeFrame(text, line)`.
pub fn code_frame(text: &str, target: usize) -> String {
    eess_kernel::code_frame::generate_code_frame(text, u32_of(target), 3)
}

/// `posix.relative(posix.dirname(from), target)`, with `./` in front unless it starts with a dot.
pub fn href_to(from: &str, target: &str) -> String {
    resolve::relative_link_path(from, target)
}

pub struct Mention {
    line: usize,
    text: String,
    kind: Option<String>,
    n: Option<String>,
    in_code: bool,
    link: Option<(String, String)>,
    offset: Option<usize>,
}

pub struct UnreadMention {
    line: usize,
    text: String,
    kind: Option<String>,
    n: Option<String>,
    cause: String,
}

pub struct Found {
    mentions: Vec<Mention>,
    unread: Vec<UnreadMention>,
}

pub fn found_of(value: &Value) -> Found {
    let s = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_string);
    let n = |v: Option<&Value>| v.and_then(Value::as_u64).map(usize_of);
    let mentions = value["mentions"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|m| Mention {
                    line: n(m.get("line")).unwrap_or(0),
                    text: s(m.get("text")).unwrap_or_default(),
                    kind: s(m.pointer("/groups/kind")),
                    n: s(m.pointer("/groups/n")),
                    in_code: m["inCode"].as_bool().unwrap_or(false),
                    link: m.get("link").map(|l| {
                        (
                            s(l.get("url")).unwrap_or_default(),
                            s(l.get("text")).unwrap_or_default(),
                        )
                    }),
                    offset: n(m.get("offset")),
                })
                .collect()
        })
        .unwrap_or_default();
    let unread = value["unread"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|m| UnreadMention {
                    line: n(m.get("line")).unwrap_or(0),
                    text: s(m.get("text")).unwrap_or_default(),
                    kind: s(m.pointer("/groups/kind")),
                    n: s(m.pointer("/groups/n")),
                    cause: s(m.get("cause")).unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();
    Found { mentions, unread }
}

pub fn mention_key(kind: Option<&str>, n: Option<&str>) -> Option<String> {
    Some(record_key(kind?, n?))
}

pub const MENTION_OPTS: Options = Options {
    try_extensions: &[],
    try_index: None,
    root_dir: None,
    resolve_directories: false,
    rule: Rule::GitHub,
};

fn target_json(t: &Target) -> Value {
    match t {
        Target::External => json!({ "kind": "external" }),
        Target::This { .. } => json!({ "kind": "self" }),
        Target::Document { path, .. } => json!({ "kind": "document", "path": path }),
        Target::NotInCorpus { path, .. } => json!({ "kind": "not-in-corpus", "path": path }),
        Target::Directory { path, .. } => json!({ "kind": "directory", "path": path }),
        Target::Missing { tried } => json!({ "kind": "missing", "tried": tried }),
    }
}

/// `areInTitleLinks({ linkPrefix: /^\d{4} — /, titlePrefix: /^(Plan|Bug) \d{4}: / })`.
struct TitleLink {
    says_more: regex::Regex,
}

impl TitleLink {
    fn link_prefix(text: &str) -> usize {
        let b = text.as_bytes();
        let lead = " — ";
        if b.len() >= 4 && b[..4].iter().all(u8::is_ascii_digit) && text[4..].starts_with(lead) {
            4 + lead.len()
        } else {
            0
        }
    }
    fn title_prefix(title: &str) -> usize {
        for word in ["Plan ", "Bug "] {
            if let Some(rest) = title.strip_prefix(word) {
                let b = rest.as_bytes();
                if b.len() >= 6 && b[..4].iter().all(u8::is_ascii_digit) && &b[4..6] == b": " {
                    return word.len() + 6;
                }
            }
        }
        0
    }
    fn test(&self, m: &Mention, target: &Target, docs: &HashMap<&str, &Doc>) -> bool {
        let (Some((_, text)), Target::Document { path, .. }) = (&m.link, target) else {
            return false;
        };
        let rest = collapse_ws(&text.replace('`', "")).replacen(&collapse_ws(&m.text), "", 1);
        if !self.says_more.is_match(&rest) {
            return false;
        }
        let Some(doc) = docs.get(path.as_str()) else {
            return false;
        };
        let title = match doc.sections.first() {
            Some(first) if first.depth == 1 => &first.name,
            _ => return false,
        };
        let Some(offset) = m.offset else { return false };
        let cut = Self::link_prefix(text);
        // `offset` and `cut` are UTF-16 units in eess-md; the prefix is ASCII digits and " — ".
        let cut_units = text[..cut].encode_utf16().count();
        if offset < cut_units {
            return false;
        }
        let lower = |s: String| {
            s.chars()
                .map(|c| c.to_ascii_lowercase())
                .collect::<String>()
        };
        lower(collapse_ws(&text[cut..])) == lower(collapse_ws(&title[Self::title_prefix(title)..]))
    }
}

pub struct Judged {
    pub doc: usize,
    pub line: usize,
    pub text: String,
    pub kind: Option<String>,
    pub n: Option<String>,
    pub url: String,
    pub target: Target,
}

pub struct Out {
    pub items: Vec<Value>,
    pub findings: Vec<Value>,
    pub skipped_findings: Vec<Value>,
    pub summary: Value,
    pub not_ported: Vec<&'static str>,
    pub judged: Vec<Judged>,
    pub record_list: Vec<(String, String)>,
    pub examined: usize,
    pub unlinked: usize,
    pub skipped: usize,
    pub left_out_records: usize,
    /// `LEFT_OUT.length`: the documents the rule leaves out.
    pub left_out_documents: usize,
    pub faults: usize,
    pub join_ran: bool,
    pub linked: usize,
    pub title_links: usize,
    /// The message a mention selection refuses with, when it reaches an unread mention.
    pub refusal: Option<String>,
}

/// `{root}/{rel}`: the file a finding names.
fn file_of(root: &str, rel: &str) -> String {
    format!("{root}/{rel}")
}

/// The records a mention can name, by key: the keys in the order first met, and each key's records.
pub(crate) fn records_by_key(
    record_list: &[(String, String)],
) -> (Vec<&str>, HashMap<&str, Vec<&str>>) {
    let mut key_order: Vec<&str> = Vec::new();
    let mut records_by_key: HashMap<&str, Vec<&str>> = HashMap::new();
    for (key, target) in record_list {
        let entry = records_by_key.entry(key.as_str()).or_default();
        if entry.is_empty() {
            key_order.push(key.as_str());
        }
        entry.push(target.as_str());
    }
    (key_order, records_by_key)
}

/// What the rule's selection gives: the items (when wanted), `beLinked`'s findings in order (each
/// carrying the `_text`, `_inCode` and `_doc` its remedy reads), the unread mentions it reached,
/// the linked mentions the join judges, and its counts.
#[derive(Default)]
struct Selection<'a> {
    items: Vec<Value>,
    base: Vec<Value>,
    reached: Vec<(usize, &'a UnreadMention)>,
    judged: Vec<Judged>,
    examined: usize,
    linked: usize,
    title_links: usize,
}

/// What the selection reads besides the mentions: the corpus, and how a title link is told.
struct Reading<'a> {
    root: &'a str,
    corpus: &'a resolve::Corpus<'a>,
    by_path: HashMap<&'a str, &'a Doc>,
    title_link: TitleLink,
    want: bool,
    left_out: &'a LeftOut,
}

impl Reading<'_> {
    /// One mention of document `d` that does not name its own document: counted, judged when
    /// linked, a `beLinked` finding when not.
    fn select_mention<'m>(
        &self,
        sel: &mut Selection,
        targets: &mut HashMap<&'m str, Target>,
        (d, doc): (usize, &Doc),
        m: &'m Mention,
    ) {
        sel.examined += 1;
        let mut item = Map::new();
        if self.want {
            item.insert("file".into(), doc.rel.clone().into());
            item.insert("line".into(), m.line.into());
            item.insert("text".into(), m.text.clone().into());
            item.insert(
                "key".into(),
                mention_key(m.kind.as_deref(), m.n.as_deref()).into(),
            );
            item.insert("inCode".into(), m.in_code.into());
        }
        match &m.link {
            Some((url, _)) => {
                sel.linked += 1;
                let target = targets.entry(url.as_str()).or_insert_with(|| {
                    if links::is_external(url) {
                        Target::External
                    } else {
                        self.corpus.resolve(url, &doc.rel, &MENTION_OPTS)
                    }
                });
                let title = self.title_link.test(m, target, &self.by_path);
                if title {
                    sel.title_links += 1;
                } else {
                    sel.judged.push(Judged {
                        doc: d,
                        line: m.line,
                        text: m.text.clone(),
                        kind: m.kind.clone(),
                        n: m.n.clone(),
                        url: url.clone(),
                        target: target.clone(),
                    });
                }
                if self.want {
                    item.insert("verdict".into(), "linked".into());
                    item.insert("url".into(), url.clone().into());
                    item.insert("target".into(), target_json(target));
                    item.insert("titleLink".into(), title.into());
                }
            }
            None => {
                let message = unlinked_finding(self.root, (d, doc), m, &mut sel.base);
                if self.want {
                    item.insert("verdict".into(), message.into());
                }
            }
        }
        if self.want {
            sel.items.push(Value::Object(item));
        }
    }

    /// The selection: every mention of every document not left out, but its own document's.
    fn select<'a>(&self, docs: &[Doc], found: &'a [(Found, Found)]) -> Selection<'a> {
        let left_out = self.left_out.paths();
        let mut sel = Selection::default();
        for (d, doc) in docs.iter().enumerate() {
            let (record, _) = &found[d];
            if (record.mentions.is_empty() && record.unread.is_empty())
                || left_out.contains(doc.rel.as_str())
            {
                continue;
            }
            let own = record_key_of_path(&doc.rel);
            let is_self = |kind: Option<&str>, n: Option<&str>| {
                let named = mention_key(kind, n);
                named.is_some() && own.is_some() && named == own
            };
            let mut targets: HashMap<&str, Target> = HashMap::new();
            for m in &record.mentions {
                if !is_self(m.kind.as_deref(), m.n.as_deref()) {
                    self.select_mention(&mut sel, &mut targets, (d, doc), m);
                }
            }
            for u in &record.unread {
                if !is_self(u.kind.as_deref(), u.n.as_deref()) {
                    sel.reached.push((d, u));
                }
            }
        }
        sel
    }
}

/// `beLinked`'s finding on a mention that is not a link, pushed to `base`; its message.
fn unlinked_finding(
    root: &str,
    (d, doc): (usize, &Doc),
    m: &Mention,
    base: &mut Vec<Value>,
) -> String {
    let text = collapse(&m.text);
    let verdict = if m.in_code {
        "is in inline code, not a link"
    } else {
        "is not a link"
    };
    let message = format!("\"{text}\" {verdict}");
    base.push(json!({
        "rule": "that not (are mentions of their own document) and are in documents that not (reside in file work/plans/completed/0071-ts-archunit-parity.md or reside in file work/plans/completed/0088-fold-ts-archunit-into-eess.md or reside in file work/plans/completed/0147-copy-the-eess-ts-bound-delta-from-ts-archunit.md or reside in file work/plans/completed/0165-integrate-the-copied-ts-archunit-engine.md or reside in file work/fold-audit-2026-08-19.md or reside in file work/spikes/0001-eess-over-ts-archunit/README.md or reside in file work/spikes/0001-eess-over-ts-archunit/CONCLUSION.md or reside in file work/bugs/fixed/0198-no-migration-path-from-ts-archunit.md) should be linked",
        "ruleId": RECORD_MENTION_RULE,
        "element": format!("{}:{}", doc.rel, m.line),
        "file": file_of(root, &doc.rel),
        "line": m.line,
        "message": message,
        "because": BECAUSE,
        "suggestion": if m.in_code {
            "Put a link around it, or, if it quotes an example rather than naming something, move the example into a fenced code block, which is not read."
        } else {
            "Link it to what it names. If it quotes an example rather than naming something, move the example into a fenced code block, which is not read."
        },
        "codeFrame": code_frame(&doc.text, m.line),
        "_text": text, "_inCode": m.in_code, "_doc": d,
    }));
    message
}

/// The finding on an unread mention: what it sits in, which this rule does not read.
fn unread_finding(
    root: &str,
    docs: &[Doc],
    d: usize,
    u: &UnreadMention,
    examined_nothing: bool,
) -> Value {
    let rel = &docs[d].rel;
    json!({
        "rule": "md/unread-mention", "bypassFilters": true, "ruleId": "md/unread-mention",
        "element": format!("{rel}:{}", u.line), "file": file_of(root, rel), "line": u.line,
        "message": format!(
            "\"{}\" sits in {}, which this rule does not read, so this rule cannot judge it.{}",
            collapse(&u.text), where_of(&u.cause), if examined_nothing { " It is why this rule examined nothing." } else { "" }
        ),
        "suggestion": remedy_of(&u.cause),
    })
}

/// A finding's `_doc` (the index of its document), as `beLinked`'s findings carry it.
fn doc_of(v: &Value) -> usize {
    usize_of(v["_doc"].as_u64().unwrap_or(0))
}

/// `applyFilters` over `beLinked`'s findings: the exclusion comments of each file that holds a
/// finding (or reaches an unread mention) waive what they cover, each comment that waives
/// nothing is noted; then the unread findings, then a finding per undocumented comment.
fn apply_filters(
    root: &str,
    docs: &[Doc],
    base: Vec<Value>,
    reached: &[(usize, &UnreadMention)],
    unread_findings: Vec<Value>,
) -> Vec<Value> {
    let mut violating: Vec<usize> = Vec::new();
    let mut seen_docs: HashSet<usize> = HashSet::new();
    for d in base
        .iter()
        .map(doc_of)
        .chain(reached.iter().map(|(d, _)| *d))
    {
        if seen_docs.insert(d) {
            violating.push(d);
        }
    }
    let mut comments: HashMap<usize, Vec<ExclusionComment>> = HashMap::new();
    let mut undocumented: Vec<(usize, usize)> = Vec::new();
    let mut comment_order: Vec<usize> = Vec::new();
    for d in &violating {
        let parsed = parse_exclusion_comments(&docs[*d].text, &file_of(root, &docs[*d].rel), None);
        for w in &parsed.warnings {
            match w.kind {
                WarningKind::Undocumented => undocumented.push((*d, w.line as usize)),
                // No comment of a Markdown file is a lent one, so none is `Unread`.
                WarningKind::Malformed | WarningKind::Unread => {
                    crate::findings::note(format!("[eess] {}", w.message));
                }
            }
        }
        if !parsed.exclusions.is_empty() {
            comments.insert(*d, parsed.exclusions);
            comment_order.push(*d);
        }
    }
    let mut spent: HashSet<(usize, usize)> = HashSet::new();
    let mut filtered: Vec<Value> = base
        .into_iter()
        .filter(|v| {
            let d = doc_of(v);
            let line = usize_of(v["line"].as_u64().unwrap_or(0));
            let mut excluded = false;
            if let Some(cs) = comments.get(&d) {
                for (k, c) in cs.iter().enumerate() {
                    if c.rule_id == RECORD_MENTION_RULE && comment_covers(c, u32_of(line)) {
                        excluded = true;
                        spent.insert((d, k));
                    }
                }
            }
            if excluded {
                // `recordCommentSuppression`: what the machine-readable report lists as waived.
                crate::findings::record_suppression(
                    RECORD_MENTION_RULE,
                    &file_of(root, &docs[d].rel),
                );
            }
            !excluded
        })
        .collect();
    for d in &comment_order {
        for (k, c) in comments[d].iter().enumerate() {
            if c.rule_id == RECORD_MENTION_RULE && !spent.contains(&(*d, k)) {
                crate::findings::note(crate::findings::suppressed_nothing(
                    RECORD_MENTION_RULE,
                    &file_of(root, &docs[*d].rel),
                    c.line as usize,
                ));
            }
        }
    }
    filtered.extend(unread_findings);
    for (d, line) in &undocumented {
        let file = file_of(root, &docs[*d].rel);
        filtered.push(crate::findings::value_of(
            &eess_kernel::filters::undocumented_violation(
                RECORD_MENTION_RULE,
                &file,
                u32_of(*line),
                true,
            ),
        ));
    }
    filtered
}

/// The remedy the gate gives an unlinked mention `text` in document `from`, by its cause: a record
/// number two records share, none has, or one has.
fn remedy(
    text: &str,
    in_code: bool,
    from: &str,
    record_pattern: &Pattern,
    records_by_key: &HashMap<&str, Vec<&str>>,
) -> String {
    let last_of = |kind: &str| KINDS.iter().find(|k| k.kind == kind).map_or(0, |k| k.last);
    let units: Vec<u16> = text.encode_utf16().collect();
    let Some((_, groups)) = record_pattern.matches(&units).into_iter().next() else {
        return format!("Link it to the record it names. {QUOTED}");
    };
    let kind = groups
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_lowercase();
    let n = groups.get("n").and_then(Value::as_str).unwrap_or("");
    let in_range = n.parse::<u64>().unwrap_or(u64::MAX) <= last_of(&kind);
    let key = record_key(&kind, n);
    let holders = records_by_key.get(key.as_str());
    let ts_form = format!("ts-archunit {text}");
    match holders {
        Some(shared) if shared.len() > 1 => format!(
            "Two records share this number ({}): give each its own number, then link the one it names. {QUOTED}",
            shared.join(" and ")
        ),
        None | Some(_) if holders.is_none_or(std::vec::Vec::is_empty) => {
            if in_range {
                format!(
                    "No eess record has this number. If it is ts-archunit's record, write it as \"{ts_form}\" (or \"ts-archunit's {text}\", with a straight apostrophe), which is never linked; if not, correct the number. {QUOTED}"
                )
            } else {
                format!(
                    "No eess record has this number, and ts-archunit's numbering never reached it: correct the number. {QUOTED}"
                )
            }
        }
        Some(one) => {
            let link = format!("[{text}]({})", href_to(from, one[0]));
            let link_it = if in_code {
                format!("Take it out of the code span and link it: {link}.")
            } else {
                format!("Link it: {link}.")
            };
            if in_range {
                format!(
                    "{link_it} If it means ts-archunit's record of that number instead, write \"{ts_form}\", which takes the mention out of every check. {QUOTED}"
                )
            } else {
                format!(
                    "{link_it} ts-archunit's numbering never reached this number, so it is eess's record, and writing \"ts-archunit\" before it does not skip it. {QUOTED}"
                )
            }
        }
        None => unreachable!(),
    }
}

/// The gate's findings from what the filters left: each unlinked mention takes the remedy its
/// cause chooses (`bypassFilters`); the rest pass as they are. With the count of unlinked ones.
fn with_remedies(
    filtered: Vec<Value>,
    docs: &[Doc],
    record_pattern: &Pattern,
    records_by_key: &HashMap<&str, Vec<&str>>,
) -> (Vec<Value>, usize) {
    let mut unlinked = 0usize;
    let mut findings: Vec<Value> = Vec::new();
    for mut v in filtered {
        let Some(o) = v.as_object_mut() else { continue };
        let (Some(text), Some(in_code), Some(d)) = (
            o.remove("_text")
                .and_then(|t| t.as_str().map(str::to_string)),
            o.remove("_inCode").and_then(|t| t.as_bool()),
            o.remove("_doc").and_then(|t| t.as_u64()),
        ) else {
            findings.push(v);
            continue;
        };
        // `MENTION_TEXT`: `"([^"]+)"`, so a text holding a quote (none can) keeps beLinked's remedy.
        if text.is_empty() || text.contains('"') {
            findings.push(v);
            continue;
        }
        unlinked += 1;
        let from = &docs[usize_of(d)].rel;
        let remedy = remedy(&text, in_code, from, record_pattern, records_by_key);
        o.insert("suggestion".into(), remedy.into());
        o.insert("bypassFilters".into(), true.into());
        findings.push(v);
    }
    (findings, unlinked)
}

/// A configuration finding of the record-mention rule (`bypassFilters`).
fn config_finding(
    root: &str,
    rule_id: &str,
    rel: &str,
    line: usize,
    message: String,
    suggestion: &str,
) -> Value {
    json!({
        "rule": "record-mention", "ruleId": rule_id, "element": if rel.is_empty() { "." } else { rel },
        "file": file_of(root, rel), "line": line, "message": Value::String(message), "suggestion": suggestion, "bypassFilters": true,
    })
}

/// The configuration findings: a waiver of either rule (none takes one), a key two records share,
/// and each left-out record that is missing or changed since it was pinned; with the count of those.
fn config_findings(
    root: &str,
    docs: &[Doc],
    key_order: &[&str],
    records_by_key: &HashMap<&str, Vec<&str>>,
    left_out: &LeftOut,
    findings: &mut Vec<Value>,
) -> usize {
    let root_path = Path::new(root);
    for doc in docs {
        for x in parse_exclusion_comments(&doc.text, &file_of(root, &doc.rel), None).exclusions {
            if x.rule_id != RECORD_MENTION_RULE && x.rule_id != RECORD_TARGET_RULE {
                continue;
            }
            findings.push(config_finding(
                root,
                crate::rule_ids::corpus::RECORD_MENTION_WAIVER,
                &doc.rel,
                x.line as usize,
                format!("{}:{} waives {}, which takes no waiver here.", doc.rel, x.line, x.rule_id),
                "Remove the directive. Link the mention, or move a quoted example into a fenced code block.",
            ));
        }
    }
    for key in key_order {
        let targets = &records_by_key[key];
        if targets.len() > 1 {
            findings.push(config_finding(
                root,
                crate::rule_ids::corpus::RECORD_MENTION_KEY_SHARED,
                targets[0],
                1,
                format!("{} are both the record {key}, so a mention of it names neither, and the link a remedy would give is a guess.", targets.join(" and ")),
                "Give each record its own number; a number is compared as a number, so 338 and 0338 are one.",
            ));
        }
    }
    let mut faults = 0usize;
    let reason = &left_out.reason;
    for (path, sha) in &left_out.entries {
        let file = root_path.join(path);
        let missing = !file.exists();
        if !missing && read_text(root_path, path).is_some_and(|text| text_hash(&text) == *sha) {
            continue;
        }
        faults += 1;
        findings.push(config_finding(
            root,
            crate::rule_ids::corpus::RECORD_MENTION_LEFT_OUT,
            path,
            1,
            if missing {
                format!("the record-mention rule leaves out {path}, which names no file (left out as {reason}).")
            } else {
                format!("the record-mention rule leaves out {path}, whose text changed since it was pinned: it is left out as {reason}.")
            },
            if missing {
                "If the record moved, update its path in LEFT_OUT (scripts/lib/record-mention.mjs) and in its pinning test; if it was removed, remove the entry from both."
            } else {
                "Revert the edit (a link repaired after a move does not unpin the file: destinations are not hashed); or, if the record is to change, take it off LEFT_OUT and its pinning test, so its mentions are judged like any other. A deliberate edit that adds no record mention may instead update the hash, with a dated comment at the entry and, in the PR, the record-mention count before and after."
            },
        ));
    }
    faults
}

/// The receipt of what the lookbehind skips: how many mentions it skipped, and the unread ones.
fn skipped_receipt<'a>(
    docs: &[Doc],
    found: &'a [(Found, Found)],
    left_out: &LeftOut,
) -> (usize, Vec<(usize, &'a UnreadMention)>) {
    let left_out = left_out.paths();
    let mut skipped = 0usize;
    let mut skipped_unread: Vec<(usize, &UnreadMention)> = Vec::new();
    for (d, doc) in docs.iter().enumerate() {
        if left_out.contains(doc.rel.as_str()) {
            continue;
        }
        skipped += found[d].1.mentions.len();
        skipped_unread.extend(found[d].1.unread.iter().map(|u| (d, u)));
    }
    (skipped, skipped_unread)
}

/// What `select()` refuses with when the selection reached an unread mention.
fn select_refusal(docs: &[Doc], reached: &[(usize, &UnreadMention)]) -> Option<String> {
    reached.first().map(|(d, u)| {
        let more = if reached.len() == 1 { String::new() } else { format!(" (and {} more)", reached.len() - 1) };
        format!(
            "select() cannot answer: a predicate cannot judge a subject, and select() hands back no findings to report it. {}:{}: \"{}\" sits in {}, which this rule does not read{more}. Fix the cause, or use the rule's check(), warn() or violations(), which report it.",
            docs[*d].rel,
            u.line,
            collapse(&u.text),
            where_of(&u.cause)
        )
    })
}

pub fn rule(
    root: &str,
    files: &[String],
    docs: &[Doc],
    found: &[(Found, Found)],
    corpus: &resolve::Corpus,
    left_out: &LeftOut,
    want: bool,
) -> Out {
    let record_pattern = Pattern::built(&record_mention_source(), "gi");
    let reading = Reading {
        root,
        corpus,
        by_path: docs.iter().map(|d| (d.rel.as_str(), d)).collect(),
        title_link: TitleLink {
            says_more: {
                #[expect(clippy::expect_used, reason = "a constant pattern that compiles")]
                let re = regex::Regex::new(r"[\p{L}\p{N}]").expect("re");
                re
            },
        },
        want,
        left_out,
    };

    // The records a mention can name.
    let record_list = records_of(files);
    let (key_order, records_by_key) = records_by_key(&record_list);

    // The rule: selection, verdicts, findings.
    let Selection {
        items,
        base,
        reached,
        judged,
        examined,
        linked,
        title_links,
    } = reading.select(docs, found);
    let mut not_ported: Vec<&str> = Vec::new();
    if examined == 0 && reached.is_empty() {
        not_ported.push(
            "the mention rule examined nothing: the kernel's zero-examined finding is not ported",
        );
    }
    // `applyFilters` stamps the rule's `because` on every finding that has none.
    let unread_findings: Vec<Value> = reached
        .iter()
        .map(|(d, u)| {
            let mut v = unread_finding(root, docs, *d, u, examined == 0);
            v["because"] = BECAUSE.into();
            v
        })
        .collect();
    let filtered = apply_filters(root, docs, base, &reached, unread_findings);

    // The gate: each unlinked mention takes the remedy its cause chooses.
    let (mut findings, unlinked) = with_remedies(filtered, docs, &record_pattern, &records_by_key);
    // No waiver for either rule.
    let faults = config_findings(
        root,
        docs,
        &key_order,
        &records_by_key,
        left_out,
        &mut findings,
    );

    // The receipt of what the lookbehind skips.
    let (skipped, skipped_unread) = skipped_receipt(docs, found, left_out);
    if skipped == 0 && skipped_unread.is_empty() {
        not_ported.push("the skipped receipt examined nothing: the kernel's zero-examined finding is not ported");
    }
    let skipped_findings: Vec<Value> = skipped_unread
        .iter()
        .map(|(d, u)| unread_finding(root, docs, *d, u, skipped == 0))
        .collect();

    let left_out_documents = left_out.entries.len();
    let left_out_records: HashSet<String> = left_out
        .entries
        .iter()
        .map(|(p, _)| record_key_of_path(p).unwrap_or_else(|| p.clone()))
        .collect();
    let join_ran = reached.is_empty();
    let refusal = select_refusal(docs, &reached);
    let summary = json!({
        "examined": examined, "unlinked": unlinked, "skipped": skipped,
        "leftOutRecords": left_out_records.len(), "leftOutDocuments": left_out_documents, "asPinned": left_out_documents - faults,
        "joinRan": join_ran,
        "judged": if join_ran { Value::from(linked - title_links) } else { Value::Null },
        "titleLinks": if join_ran { Value::from(title_links) } else { Value::Null },
    });
    let left_out_records = left_out_records.len();
    drop(key_order);
    drop(records_by_key);
    Out {
        items,
        findings,
        skipped_findings,
        summary,
        not_ported,
        judged,
        record_list,
        examined,
        unlinked,
        skipped,
        left_out_records,
        left_out_documents,
        faults,
        join_ran,
        linked,
        title_links,
        refusal,
    }
}

/// The description of the gate's rule that counts what the lookbehind skips, which has no id.
pub fn skipped_rule_description(left_out: &LeftOut) -> String {
    format!(
        "that are in documents that not ({}) should be counted",
        left_out
            .entries
            .iter()
            .map(|(p, _)| format!("reside in file {p}"))
            .collect::<Vec<_>>()
            .join(" or ")
    )
}

#[cfg(test)]
mod js_number_tests {
    use super::js_number;

    /// `String(Number(digits))` as node writes it (measured: `node -e`), past 2^53 too (finding 4982).
    #[test]
    fn a_long_number_is_written_as_javascript_writes_it() {
        assert_eq!(js_number("0000123"), "123");
        assert_eq!(js_number("9007199254740993"), "9007199254740992");
        assert_eq!(js_number("12345678901234567890"), "12345678901234567000");
        assert_eq!(
            js_number("123456789012345678901234"),
            "1.2345678901234569e+23"
        );
        assert_eq!(js_number(&"1".repeat(400)), "Infinity");
    }
}

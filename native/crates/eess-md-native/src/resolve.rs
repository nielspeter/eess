//! Stage 2: port of `model/resolve-link.ts`, `model/anchors.ts` and `conditions/resolve.ts`, with
//! the two anchor rules the gate uses (eess-md's `githubAnchors`, and the repository's
//! `scripts/lib/vitepress-anchors.mjs`).
use eess_kernel::words::{TYPESCRIPT, Words};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use markdown::mdast::Node;
use serde_json::{Map, Value, json};
use unicode_normalization::UnicodeNormalization;

use crate::html::{self, js_ws};
use crate::links::{self, Doc, DocLinks, Link};
use crate::tables::SLUG_REMOVED;

// ---------- node:path (posix) ----------

/// `posix.normalize`
pub fn posix_normalize(path: &str) -> String {
    normalize(path)
}

fn normalize(path: &str) -> String {
    if path.is_empty() {
        return ".".into();
    }
    let absolute = path.starts_with('/');
    let trailing = path.ends_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|l| *l != "..") {
                    parts.pop();
                } else if !absolute {
                    parts.push("..");
                }
            }
            s => parts.push(s),
        }
    }
    let mut out = parts.join("/");
    if out.is_empty() {
        if absolute {
            return "/".into();
        }
        return if trailing { "./".into() } else { ".".into() };
    }
    if trailing {
        out.push('/');
    }
    if absolute { format!("/{out}") } else { out }
}

fn join(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, true) => ".".into(),
        (true, false) => normalize(b),
        (false, true) => normalize(a),
        (false, false) => normalize(&format!("{a}/{b}")),
    }
}

fn dirname(path: &str) -> &str {
    let b = path.as_bytes();
    if b.is_empty() {
        return ".";
    }
    let has_root = b[0] == b'/';
    let mut end = None;
    let mut matched_slash = true;
    for i in (1..b.len()).rev() {
        if b[i] == b'/' {
            if !matched_slash {
                end = Some(i);
                break;
            }
        } else {
            matched_slash = false;
        }
    }
    match end {
        None => {
            if has_root {
                "/"
            } else {
                "."
            }
        }
        Some(1) if has_root => "//",
        Some(e) => &path[..e],
    }
}

/// `posix.relative(posix.dirname(from), to)` for two repo-relative paths, then `./` in front.
pub fn relative_link_path(from: &str, to: &str) -> String {
    let dir = dirname(from);
    let a: Vec<&str> = if dir == "." {
        Vec::new()
    } else {
        dir.split('/').collect()
    };
    let b: Vec<&str> = to.split('/').collect();
    let common = a.iter().zip(b.iter()).take_while(|(x, y)| x == y).count();
    let mut parts: Vec<&str> = vec![".."; a.len() - common];
    parts.extend(&b[common..]);
    let rel = parts.join("/");
    if rel.starts_with('.') {
        rel
    } else {
        format!("./{rel}")
    }
}

/// `decodeURIComponent`: `None` where it throws `URIError`.
pub fn decode_uri_component(s: &str) -> Option<String> {
    if !s.contains('%') {
        return Some(s.to_string());
    }
    let b = s.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    let hex = |c: u8| (c as char).to_digit(16);
    while i < b.len() {
        if b[i] == b'%' {
            let h = hex(*b.get(i + 1)?)?;
            let l = hex(*b.get(i + 2)?)?;
            out.push(u8::try_from(h * 16 + l).ok()?);
            i += 3;
        } else {
            // A literal character between escapes ends any sequence the escapes began: a marker
            // that is never a continuation byte keeps an escaped lead byte from pairing with it.
            out.push(b[i]);
            i += 1;
        }
    }
    // An escaped byte sequence must be UTF-8 on its own: check each run of escapes apart.
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let mut run: Vec<u8> = Vec::new();
            while i < b.len() && b[i] == b'%' {
                run.push(u8::try_from(hex(b[i + 1])? * 16 + hex(b[i + 2])?).ok()?);
                i += 3;
            }
            std::str::from_utf8(&run).ok()?;
        } else {
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

// ---------- anchor rules ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rule {
    GitHub,
    VitePress,
    /// A caller's own `AnchorRule`, its functions called back (`host.rs`): by its index among the
    /// rules of this thread's judgement ([`host_rule`]).
    Host(usize),
}

/// A caller's `AnchorRule`: its name and pages as data, its functions the caller's own.
pub struct HostRule {
    pub name: &'static str,
    pub ids: std::rc::Rc<crate::host::HostCall>,
    pub aliases: Option<std::rc::Rc<crate::host::HostCall>>,
    pub keeps: std::rc::Rc<crate::host::HostCall>,
    pub pages: &'static [&'static str],
    /// The words of the rule that names it: a refusal of what its functions answered is said in them.
    pub words: eess_kernel::words::Words,
}

impl HostRule {
    /// What the caller's `aliases` answered for `id`: the other fragments it answers to. None where
    /// the rule has no `aliases`, where it answered `null` or nothing, as eess-md reads it (`?? []`),
    /// and while it has not answered yet (the rule is read again).
    fn aliases_of(&self, id: &str) -> Vec<String> {
        let asked = serde_json::Value::String(id.to_string());
        let answer = match self.aliases.as_ref().and_then(|a| a.want(&asked)) {
            None | Some(serde_json::Value::Null) => return Vec::new(),
            Some(answer) => answer,
        };
        // An answer of another kind is never a text its author did not write (bug 1137): `[1]`
        // written out made a link to `#1` resolve.
        crate::host::list_of_texts(&answer, self.words.language()).unwrap_or_else(|answered| {
            crate::host::decline(format!(
                "value-not-data: `aliases` of the {name} anchor rule (`{step}`) answered {answered} for the id {asked}. It answers a list of texts, the other fragments the id answers to, and an empty list for none. An answer of another kind is not read as no alias, nor a member of it as the text it is written out as, since the links would be judged by aliases their author did not write: correct the function.",
                name = self.name,
                step = self.words.step("anchorRule"),
            ));
            Vec::new()
        })
    }
}

/// One judgement's caller's anchor rules, and the configuration error one broke its contract with
/// (`anchors`' refusal), for the judgement to throw once the run is over.
#[derive(Default)]
struct RulesFrame {
    rules: Vec<std::rc::Rc<HostRule>>,
    refusal: Option<String>,
}

thread_local! {
    /// One frame per judgement on this thread (a caller's function may itself run a rule).
    static HOST_RULES: std::cell::RefCell<Vec<RulesFrame>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Starts a judgement's frame of anchor rules.
pub fn open_rules() {
    HOST_RULES.with(|r| r.borrow_mut().push(RulesFrame::default()));
}

/// Forgets the judgement's anchor rules read so far (the rule is read again), keeping a refusal.
pub fn reread_rules() {
    HOST_RULES.with(|r| {
        if let Some(f) = r.borrow_mut().last_mut() {
            f.rules.clear();
        }
    });
}

/// Ends the judgement's frame, handing back the refusal a caller's rule broke, if any.
pub fn close_rules() -> Option<String> {
    HOST_RULES.with(|r| r.borrow_mut().pop().and_then(|f| f.refusal))
}

/// Whether a caller's anchor rule broke its contract in this judgement, which then ends in that
/// refusal ([`close_rules`]).
pub(crate) fn rules_refused() -> bool {
    HOST_RULES.with(|r| r.borrow().last().is_some_and(|f| f.refusal.is_some()))
}

/// Registers a caller's anchor rule for this judgement; `None` outside a judgement, where no host
/// can answer it.
pub fn host_rule(rule: HostRule) -> Option<Rule> {
    HOST_RULES.with(|r| {
        let mut frames = r.borrow_mut();
        let f = frames.last_mut()?;
        f.rules.push(std::rc::Rc::new(rule));
        Some(Rule::Host(f.rules.len() - 1))
    })
}

fn host_rule_at(i: usize) -> Option<std::rc::Rc<HostRule>> {
    HOST_RULES.with(|r| r.borrow().last().and_then(|f| f.rules.get(i).cloned()))
}

fn refuse_with(message: String) {
    HOST_RULES.with(|r| {
        if let Some(f) = r.borrow_mut().last_mut() {
            f.refusal.get_or_insert(message);
        }
    });
}

thread_local! {
    static ATTRS_RE: regress::Regex = crate::fixed_regex(r"\s*\{([^{}]*)\}\s*$", "");
    static ATTRS_ID_RE: regress::Regex = crate::fixed_regex(r"(?:^|\s)#([^\s#.]+)", "");
    static LINE_RE: regress::Regex = crate::fixed_regex(r"^L(\d+)(?:C(\d+))?(?:-L(\d+)(?:C(\d+))?)?$", "");
    static ENTITY_RE: regress::Regex = crate::fixed_regex(r"&[#A-Za-z0-9]+;", "");
}

fn slug_removed(c: char) -> bool {
    let cp = c as u32;
    SLUG_REMOVED
        .binary_search_by(|&(a, b)| {
            if cp < a {
                std::cmp::Ordering::Greater
            } else if cp > b {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

fn github_ids(headings: &[String]) -> Vec<String> {
    let mut occurrences: HashMap<String, usize> = HashMap::new();
    headings
        .iter()
        .map(|h| {
            let original: String = h
                .to_lowercase()
                .chars()
                .filter(|c| !slug_removed(*c))
                .map(|c| if c == ' ' { '-' } else { c })
                .collect();
            let mut result = original.clone();
            while occurrences.contains_key(&result) {
                let n = occurrences.entry(original.clone()).or_insert(0);
                *n += 1;
                result = format!("{original}-{n}");
            }
            occurrences.insert(result.clone(), 0);
            result
        })
        .collect()
}

fn vitepress_slugify(s: &str) -> String {
    const SPECIAL: &str = "~`!@#$%^&*()-_+=[]{}|\\;:\"'“”‘’<>,.?/";
    let mut out = String::new();
    for c in s.nfkd() {
        if ('\u{300}'..='\u{36f}').contains(&c) || c <= '\u{1f}' && !js_ws(c) {
            continue;
        }
        // Control characters are removed before the special run is read, so a tab or a line
        // ending is gone too (they are U+0000 to U+001F).
        if c <= '\u{1f}' {
            continue;
        }
        if js_ws(c) || SPECIAL.contains(c) {
            if !out.ends_with('-') {
                out.push('-');
            }
        } else {
            out.push(c);
        }
    }
    let trimmed = out.trim_matches('-');
    let mut out = String::new();
    if trimmed.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        out.push('_');
    }
    out.push_str(trimmed);
    out.to_lowercase()
}

fn vitepress_ids(headings: &[String]) -> Vec<String> {
    let mut used: HashSet<String> = HashSet::new();
    headings
        .iter()
        .map(|heading| {
            let found = ATTRS_RE.with(|re| re.find(heading).map(|m| (m.range().start, m.group(1))));
            let (text, id) = match found {
                None => (heading.as_str(), None),
                Some((index, inner)) => {
                    let inner = inner.map_or("", |r| &heading[r]);
                    let id = ATTRS_ID_RE.with(|re| {
                        re.find(inner)
                            .and_then(|m| m.group(1))
                            .map(|r| inner[r].to_string())
                    });
                    (&heading[..index], id)
                }
            };
            if let Some(id) = id {
                used.insert(id.clone());
                return id;
            }
            let base = vitepress_slugify(text);
            let mut unique = base.clone();
            let mut i = 1;
            while used.contains(&unique) {
                unique = format!("{base}-{i}");
                i += 1;
            }
            used.insert(unique.clone());
            unique
        })
        .collect()
}

/// `githubAnchors`' answers, asked of it outside a rule (finding 5209): `ids(headings)`,
/// `aliases(id)`, `keepsHtmlAnchor(element, attribute)`.
pub fn github_answer(question: &str, args: &[Value]) -> Option<Value> {
    let text = |i: usize| args.get(i).and_then(Value::as_str);
    Some(match question {
        "ids" => {
            let headings: Option<Vec<String>> = args
                .first()?
                .as_array()?
                .iter()
                .map(|h| h.as_str().map(str::to_string))
                .collect();
            serde_json::json!(Rule::GitHub.ids(&headings?, ""))
        }
        "aliases" => serde_json::json!(Rule::GitHub.aliases(text(0)?)),
        "keepsHtmlAnchor" => Value::Bool(Rule::GitHub.keeps(text(0)?, text(1)?)),
        _ => return None,
    })
}

impl Rule {
    fn name(self) -> &'static str {
        match self {
            Rule::GitHub => "GitHub",
            Rule::VitePress => "VitePress",
            Rule::Host(i) => host_rule_at(i).map_or("", |r| r.name),
        }
    }
    /// Each heading's id, for the document `rel`. A caller's rule that has not answered yet gives
    /// GitHub's meanwhile (the rule is read again once it has); one that gives another number of
    /// ids than headings is refused, as eess-md's `anchors` throws.
    fn ids(self, headings: &[String], rel: &str) -> Vec<String> {
        match self {
            Rule::GitHub => github_ids(headings),
            Rule::VitePress => vitepress_ids(headings),
            Rule::Host(i) => {
                let Some(r) = host_rule_at(i) else {
                    return github_ids(headings);
                };
                let asked = serde_json::Value::Array(
                    headings
                        .iter()
                        .cloned()
                        .map(serde_json::Value::String)
                        .collect(),
                );
                // Not answered yet: GitHub's meanwhile, and the rule is read again.
                let Some(answer) = r.ids.want_as_written(&asked) else {
                    return github_ids(headings);
                };
                match crate::host::list_of_texts(&answer, r.words.language()) {
                    Ok(ids) if ids.len() == headings.len() => ids,
                    Ok(ids) => {
                        refuse_with(format!(
                            "anchors: the {} rule gave {} ids for the {} headings of {rel}; it must give one id per heading, in order.",
                            r.name,
                            ids.len(),
                            headings.len()
                        ));
                        github_ids(headings)
                    }
                    // An answer of another kind is never GitHub's ids for good (bug 1122): the
                    // reading ends declined. A reading that reads it again notes that again, as each
                    // makes the anchors anew: a mention's view, kept between them, is not kept where
                    // this was noted (`host::kept`, bug 1136).
                    Err(answered) => {
                        crate::host::decline(format!(
                            "value-not-data: `ids` of the {name} anchor rule (`{step}`) answered {answered} for the {n} headings of {rel}. It answers a list of texts, one id for each heading, in order. An answer of another kind is not read as GitHub's ids, since the links would be judged by a rule their author did not write: correct the function.",
                            name = r.name,
                            step = r.words.step("anchorRule"),
                            n = headings.len(),
                        ));
                        github_ids(headings)
                    }
                }
            }
        }
    }
    fn aliases(self, id: &str) -> Vec<String> {
        match self {
            Rule::GitHub => vec![format!("user-content-{id}")],
            Rule::VitePress => Vec::new(),
            Rule::Host(i) => host_rule_at(i).map_or_else(Vec::new, |r| r.aliases_of(id)),
        }
    }
    fn keeps(self, element: &str, attribute: &str) -> bool {
        match self {
            Rule::GitHub => element == "a" && (attribute == "id" || attribute == "name"),
            Rule::VitePress => attribute == "id",
            Rule::Host(i) => host_rule_at(i).is_some_and(|r| {
                r.keeps.want_args(&[
                    serde_json::Value::String(element.to_string()),
                    serde_json::Value::String(attribute.to_string()),
                ]) == Some(serde_json::Value::Bool(true))
            }),
        }
    }
    fn directory_pages(self) -> &'static [&'static str] {
        match self {
            Rule::GitHub => &["README.md"],
            Rule::VitePress => &[],
            Rule::Host(i) => host_rule_at(i).map_or(&[], |r| r.pages),
        }
    }
}

pub struct Options {
    pub try_extensions: &'static [&'static str],
    pub try_index: Option<&'static str>,
    pub root_dir: Option<&'static str>,
    pub resolve_directories: bool,
    pub rule: Rule,
}

pub const SITE_OPTS: Options = Options {
    try_extensions: &[".md"],
    try_index: Some("index.md"),
    root_dir: Some("docs"),
    resolve_directories: false,
    rule: Rule::VitePress,
};
pub const REPO_OPTS: Options = Options {
    try_extensions: &[".md"],
    try_index: Some("index.md"),
    root_dir: None,
    resolve_directories: true,
    rule: Rule::GitHub,
};

// ---------- fragments ----------

#[derive(Clone)]
pub enum Frag {
    Found,
    Absent {
        fragment: String,
        rule: &'static str,
        nearest: Vec<String>,
        case_only: Option<String>,
        uncounted: Option<(String, String)>,
    },
    Malformed {
        fragment: String,
    },
    OutOfRange {
        fragment: String,
        lines: usize,
        line: f64,
        column: Option<(f64, usize)>,
    },
    NotJudged {
        fragment: String,
        reason: &'static str,
        file: Option<String>,
        page: Option<String>,
    },
}

fn number(n: f64) -> Value {
    if n < 9e15 { json!(n as u64) } else { json!(n) }
}

/// `String(n)` for a non-negative number read from digits.
fn js_number(n: f64) -> String {
    if n < 9e15 {
        format!("{}", n as u64)
    } else if n < 1e21 {
        format!("{n}")
    } else {
        format!("{n:e}").replace('e', "e+")
    }
}

impl Frag {
    fn json(&self) -> Value {
        match self {
            Frag::Found => json!({ "kind": "found" }),
            Frag::Absent {
                fragment,
                rule,
                nearest,
                case_only,
                uncounted,
            } => {
                let mut o = Map::new();
                o.insert("kind".into(), "absent".into());
                o.insert("fragment".into(), fragment.clone().into());
                o.insert("rule".into(), (*rule).into());
                o.insert("nearest".into(), nearest.clone().into());
                if let Some(c) = case_only {
                    o.insert("caseOnly".into(), c.clone().into());
                }
                if let Some((element, attribute)) = uncounted {
                    o.insert(
                        "uncounted".into(),
                        json!({ "element": element, "attribute": attribute }),
                    );
                }
                Value::Object(o)
            }
            Frag::Malformed { fragment } => json!({ "kind": "malformed", "fragment": fragment }),
            Frag::OutOfRange {
                fragment,
                lines,
                line,
                column,
            } => {
                let mut o = Map::new();
                o.insert("kind".into(), "out-of-range".into());
                o.insert("fragment".into(), fragment.clone().into());
                o.insert("lines".into(), (*lines).into());
                o.insert("line".into(), number(*line));
                if let Some((column, length)) = column {
                    o.insert(
                        "column".into(),
                        json!({ "column": number(*column), "length": length }),
                    );
                }
                Value::Object(o)
            }
            Frag::NotJudged {
                fragment,
                reason,
                file,
                page,
            } => {
                let mut o = Map::new();
                o.insert("kind".into(), "not-judged".into());
                o.insert("fragment".into(), fragment.clone().into());
                o.insert("reason".into(), (*reason).into());
                if let Some(f) = file {
                    o.insert("file".into(), f.clone().into());
                }
                if let Some(p) = page {
                    o.insert("page".into(), p.clone().into());
                }
                Value::Object(o)
            }
        }
    }
}

struct AnchorSet {
    reachable: HashSet<String>,
    ids: Vec<String>,
    uncounted: HashMap<String, (String, String)>,
}

fn heading_text(node: &Node, out: &mut String) {
    match node {
        Node::Text(t) => out.push_str(&t.value),
        Node::InlineCode(t) => out.push_str(&t.value),
        Node::Html(_)
        | Node::Image(_)
        | Node::ImageReference(_)
        | Node::Break(_)
        | Node::FootnoteReference(_) => {}
        _ => {
            if let Some(children) = node.children() {
                for c in children {
                    heading_text(c, out);
                }
            }
        }
    }
}

/// What a document's anchors are made of under any rule, read once from its tree: each heading's
/// text, and each non-empty `id` or `name` attribute of its HTML (element, attribute, value), in
/// document order. A held corpus keeps it per document ([`Corpus::with_anchor_sources`]), so a
/// call that judges a fragment does not read the document's tree again (finding 5946).
pub struct AnchorSource {
    headings: Vec<String>,
    html: Vec<(String, &'static str, String)>,
}

impl AnchorSource {
    /// What it allocates as the system allocator sizes it ([`crate::weight::chunk`]), in its `Arc`
    /// as the parse that keeps it holds it (finding 4391).
    pub fn weight(&self) -> usize {
        use crate::weight::chunk;
        use std::mem::size_of;
        chunk(16 + size_of::<AnchorSource>())
            + chunk(self.headings.capacity() * size_of::<String>())
            + self
                .headings
                .iter()
                .map(|h| chunk(h.capacity()))
                .sum::<usize>()
            + chunk(self.html.capacity() * size_of::<(String, &str, String)>())
            + self
                .html
                .iter()
                .map(|(element, _, value)| chunk(element.capacity()) + chunk(value.capacity()))
                .sum::<usize>()
    }
}

/// [`AnchorSource`] of `doc`, read from its tree (parsed again where the document was lightened).
pub fn anchor_source(doc: &Doc) -> AnchorSource {
    anchor_source_of(&doc.root())
}

/// [`AnchorSource`] of a document's tree, its lists no longer than they hold.
pub fn anchor_source_of(root: &Node) -> AnchorSource {
    fn walk(node: &Node, source: &mut AnchorSource) {
        if let Node::Heading(h) = node {
            let mut text = String::new();
            for c in &h.children {
                heading_text(c, &mut text);
            }
            source.headings.push(text);
        }
        if let Node::Html(_) = node {
            for tag in links::read_html_node(node, None).starts {
                for attribute in ["id", "name"] {
                    let Some(value) = html::attribute_of(&tag, attribute).map(|a| a.value.clone())
                    else {
                        continue;
                    };
                    if value.is_empty() {
                        continue;
                    }
                    source.html.push((tag.name.clone(), attribute, value));
                }
            }
        }
        if let Some(children) = node.children() {
            for c in children {
                walk(c, source);
            }
        }
    }
    let mut source = AnchorSource {
        headings: Vec::new(),
        html: Vec::new(),
    };
    walk(root, &mut source);
    source.headings.shrink_to_fit();
    source.html.shrink_to_fit();
    source
}

/// The anchors of the document `rel` under `rule`, of what its tree holds: the rule is asked of
/// each HTML anchor in document order, then of the headings, as eess-md's `anchorsOf` asks.
fn anchors_of(source: &AnchorSource, rel: &str, rule: Rule) -> AnchorSet {
    let mut html_ids: Vec<String> = Vec::new();
    let mut uncounted: HashMap<String, (String, String)> = HashMap::new();
    for (element, attribute, value) in &source.html {
        if rule.keeps(element, attribute) {
            html_ids.push(value.clone());
        } else {
            uncounted
                .entry(value.clone())
                .or_insert_with(|| (element.clone(), (*attribute).to_string()));
        }
    }
    let mut ids = rule.ids(&source.headings, rel);
    ids.extend(html_ids);
    let mut reachable = HashSet::new();
    for id in &ids {
        reachable.insert(id.clone());
        for alias in rule.aliases(id) {
            reachable.insert(alias);
        }
    }
    AnchorSet {
        reachable,
        ids,
        uncounted,
    }
}

fn units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

/// Edit distance over UTF-16 units, as the JavaScript counts it.
fn distance(a: &[u16], b: &[u16]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut next = Vec::with_capacity(b.len() + 1);
        next.push(i);
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            next.push((row[j] + 1).min(next[j - 1] + 1).min(row[j - 1] + cost));
        }
        row = next;
    }
    row[b.len()]
}

/// `aliasBase`: the fragment without the prefix of the first of the aliases of `probe` (the
/// document's first id) whose prefix it opens with (every alias is tried, not only the first:
/// finding 4989).
fn alias_base<'a>(fragment: &'a str, probe: &str, aliases: &[String]) -> &'a str {
    for alias in aliases {
        if let Some(at) = alias.find(probe)
            && at > 0
            && fragment.starts_with(&alias[..at])
        {
            return &fragment[at..];
        }
    }
    fragment
}

fn nearest_to(fragment: &str, ids: &[String], rule: Rule) -> Vec<String> {
    let probe = ids.first().map_or("x", String::as_str);
    let bare = alias_base(fragment, probe, &rule.aliases(probe));
    let lower = bare.to_lowercase();
    let lower_units = units(&lower);
    let case_only: Vec<&String> = ids
        .iter()
        .filter(|id| id.as_str() != bare && id.to_lowercase() == lower)
        .collect();
    let length = bare.encode_utf16().count();
    let limit = if length < 4 { 1 } else { (length / 3).max(2) };
    let mut seen: HashSet<&str> = HashSet::new();
    let mut close: Vec<(usize, Vec<u16>, &String)> = ids
        .iter()
        .filter(|id| seen.insert(id.as_str()))
        .filter(|id| !case_only.contains(id))
        .map(|id| {
            (
                distance(&lower_units, &units(&id.to_lowercase())),
                units(id),
                id,
            )
        })
        .filter(|x| x.0 <= limit)
        .collect();
    close.sort_by(|x, y| x.0.cmp(&y.0).then_with(|| x.1.cmp(&y.1)));
    let mut out: Vec<String> = Vec::new();
    for id in case_only.into_iter().chain(close.into_iter().map(|x| x.2)) {
        if !out.contains(id) {
            out.push(id.clone());
        }
    }
    out.truncate(3);
    out
}

fn judge_fragment(fragment: &str, anchors: &AnchorSet, rule: Rule) -> Frag {
    let Some(decoded) = decode_uri_component(fragment) else {
        return Frag::Malformed {
            fragment: fragment.to_string(),
        };
    };
    let lower = decoded.to_lowercase();
    if decoded.is_empty() || lower == "top" {
        return Frag::Found;
    }
    if anchors.reachable.contains(&decoded) {
        return Frag::Found;
    }
    let nearest = nearest_to(&decoded, &anchors.ids, rule);
    let case_only = nearest
        .iter()
        .find(|id| id.to_lowercase() == lower)
        .cloned();
    Frag::Absent {
        fragment: fragment.to_string(),
        rule: rule.name(),
        nearest,
        case_only,
        uncounted: anchors.uncounted.get(&decoded).cloned(),
    }
}

fn line_fragment(fragment: &str) -> Option<[Option<f64>; 4]> {
    if !fragment.starts_with('L') {
        return None;
    }
    LINE_RE.with(|re| {
        re.find(fragment).map(|m| {
            let g = |k: usize| m.group(k).and_then(|r| fragment[r].parse::<f64>().ok());
            [g(1), g(2), g(3), g(4)]
        })
    })
}

/// What a line fragment (`#L5`, `#L5C3-L7`) is judged against: how many lines a text has
/// ([`links::line_count`]) and each one's length in UTF-16 code units, its `\r` aside.
trait Lines {
    fn count(&self) -> usize;
    fn length(&self, index: usize) -> usize;
}

/// One line of `text`'s split on `\n`, its `\r` aside, in UTF-16 code units.
fn utf16_line_length(line: &str) -> usize {
    line.strip_suffix('\r')
        .unwrap_or(line)
        .encode_utf16()
        .count()
}

impl Lines for str {
    fn count(&self) -> usize {
        links::line_count(self)
    }
    fn length(&self, index: usize) -> usize {
        utf16_line_length(self.split('\n').nth(index).unwrap_or(""))
    }
}

/// A text's [`Lines`], kept without the text (bug 0712): a Markdown file outside the corpus is kept
/// for its line fragments as one number a line.
pub struct LineLengths(Box<[usize]>);

impl LineLengths {
    fn of(text: &str) -> LineLengths {
        let count = links::line_count(text);
        LineLengths(
            text.split('\n')
                .take(count)
                .map(utf16_line_length)
                .collect(),
        )
    }
}

impl Lines for LineLengths {
    fn count(&self) -> usize {
        self.0.len()
    }
    fn length(&self, index: usize) -> usize {
        self.0.get(index).copied().unwrap_or(0)
    }
}

fn judge_line(fragment: &str, text: &(impl Lines + ?Sized)) -> Option<Frag> {
    let [l1, c1, l2, c2] = line_fragment(fragment)?;
    let lines = text.count();
    let mut points = vec![(l1.unwrap_or(0.0), c1)];
    if let Some(l2) = l2 {
        points.push((l2, c2));
    }
    for (line, column) in points {
        if line < 1.0 || line > lines as f64 {
            return Some(Frag::OutOfRange {
                fragment: fragment.to_string(),
                lines,
                line,
                column: None,
            });
        }
        let length = text.length(line as usize - 1);
        if let Some(column) = column
            && (column < 1.0 || column > length.max(1) as f64)
        {
            return Some(Frag::OutOfRange {
                fragment: fragment.to_string(),
                lines,
                line,
                column: Some((column, length)),
            });
        }
    }
    Some(Frag::Found)
}

// ---------- targets ----------

#[derive(Clone)]
pub enum Target {
    External,
    This {
        fragment: Option<Frag>,
    },
    Document {
        path: String,
        fragment: Option<Frag>,
    },
    NotInCorpus {
        path: String,
        reasons: Vec<&'static str>,
        fragment: Option<Frag>,
    },
    Directory {
        path: String,
        fragment: Option<Frag>,
    },
    Missing {
        tried: Vec<String>,
    },
}

impl Target {
    pub fn json(&self) -> Value {
        let mut o = Map::new();
        let frag = |o: &mut Map<String, Value>, f: &Option<Frag>| {
            if let Some(f) = f {
                o.insert("fragment".into(), f.json());
            }
        };
        match self {
            Target::External => {
                o.insert("kind".into(), "external".into());
            }
            Target::This { fragment } => {
                o.insert("kind".into(), "self".into());
                frag(&mut o, fragment);
            }
            Target::Document { path, fragment } => {
                o.insert("kind".into(), "document".into());
                o.insert("path".into(), path.clone().into());
                frag(&mut o, fragment);
            }
            Target::NotInCorpus {
                path,
                reasons,
                fragment,
            } => {
                o.insert("kind".into(), "not-in-corpus".into());
                o.insert("path".into(), path.clone().into());
                o.insert("reasons".into(), reasons.clone().into());
                frag(&mut o, fragment);
            }
            Target::Directory { path, fragment } => {
                o.insert("kind".into(), "directory".into());
                o.insert("path".into(), path.clone().into());
                frag(&mut o, fragment);
            }
            Target::Missing { tried } => {
                o.insert("kind".into(), "missing".into());
                o.insert("tried".into(), tried.clone().into());
            }
        }
        Value::Object(o)
    }
    fn path(&self) -> Option<&str> {
        match self {
            Target::Document { path, .. }
            | Target::NotInCorpus { path, .. }
            | Target::Directory { path, .. } => Some(path),
            _ => None,
        }
    }
    pub fn fragment(&self) -> Option<&Frag> {
        match self {
            Target::This { fragment }
            | Target::Document { fragment, .. }
            | Target::NotInCorpus { fragment, .. }
            | Target::Directory { fragment, .. } => fragment.as_ref(),
            _ => None,
        }
    }
}

pub struct Corpus<'a> {
    root: &'a Path,
    roots: &'a [String],
    files: &'a [String],
    /// The file index and its folders, as sets.
    sets: FileSets<'a>,
    documents: Documents<'a>,
    unloaded: RefCell<HashMap<String, Option<Rc<Doc>>>>,
    /// Whether a resolution reached a file outside the corpus's documents ([`Corpus::read_file`],
    /// [`Corpus::unloaded_document`]): its answer may change with the disk, so no one keeps it
    /// ([`Corpus::resolve_vouched`]).
    read_outside: std::cell::Cell<bool>,
    anchors: RefCell<HashMap<(Rule, String), Arc<AnchorSet>>>,
    /// The anchor sets the held corpus keeps of its loaded documents for every judgement of it.
    kept_sets: Option<&'a KeptAnchorSets>,
    /// How the held corpus stamps a file outside it, to keep its reading ([`KeptAnchorSets`]).
    stamps: Option<Box<Stamps<'a>>>,
    /// What eess-md's corpus internals hold (`corpus-internals.ts`): where a file's text is read
    /// (`readCorpusFile`: a text corpus's map, else the disk), and the corpus's `roots` and
    /// `ignore` matchers. Absent, the disk under `root` and the gate's root reader are used.
    internals: Option<Internals<'a>>,
    /// What a loaded document's anchors are made of, as its held corpus keeps it, by its path;
    /// absent (or `None` for a path), the document's tree is read for them.
    sources: Option<Box<AnchorSources<'a>>>,
}

/// The anchor sets a held corpus keeps of its loaded documents, by anchor rule and path, for every
/// judgement of it, as stock kept them (`anchors.ts`' cache by rule and document; bug 0700: building a
/// document's set again for every call that resolved a link into it cost up to 1.6 ms a call). Only
/// eess-md's own rules: [`Rule::Host`] names a caller's rule of one judgement.
///
/// It keeps too each Markdown file outside the corpus a resolution read, by its path and the
/// [`Stamp`] it had (bug 0712: read and parsed again for every call that resolved a link into it, up
/// to 5 ms a call), as stock kept it once per corpus (`unloadedDocument`); unlike stock, a file whose
/// stamp changed is read again, as 1.0 reads it (bug 0698's "follows the file"). Its anchor sets are
/// kept in its reading ([`Outside`]), so they go with it and are never paired with another.
#[derive(Default)]
pub struct KeptAnchorSets {
    sets: SetStore,
    outside: std::sync::Mutex<HashMap<String, KeptOutside>>,
}

/// A file outside the corpus as it was read: its stamp then, and its reading (`None`: unreadable).
type KeptOutside = (Stamp, Option<Arc<Outside>>);

/// Anchor sets kept for every judgement of a held corpus, by anchor rule and path, behind a lock (a
/// poisoned lock keeps nothing, and the set is built again).
#[derive(Default)]
struct SetStore(std::sync::Mutex<HashMap<(Rule, String), Arc<AnchorSet>>>);

impl SetStore {
    fn get(&self, key: &(Rule, String)) -> Option<Arc<AnchorSet>> {
        self.0.lock().ok()?.get(key).cloned()
    }

    fn keep(&self, key: (Rule, String), set: &Arc<AnchorSet>) {
        if let Ok(mut kept) = self.0.lock() {
            kept.insert(key, Arc::clone(set));
        }
    }
}

impl KeptAnchorSets {
    /// The file outside the corpus at `path` as it was read with `stamp`, or `read` of it now, kept
    /// in place of a reading with another stamp; `None` where it cannot be read.
    fn outside(
        &self,
        path: &str,
        stamp: Stamp,
        read: impl FnOnce() -> Option<Arc<Outside>>,
    ) -> Option<Arc<Outside>> {
        if let Ok(kept) = self.outside.lock()
            && let Some((was, reading)) = kept.get(path)
            && *was == stamp
        {
            return reading.clone();
        }
        let reading = read();
        if let Ok(mut kept) = self.outside.lock() {
            kept.insert(path.to_string(), (stamp, reading.clone()));
        }
        reading
    }
}

/// What a resolution reads of a Markdown file outside the corpus (bug 0712): its lines, for a line
/// fragment, what its anchors are made of, and the anchor sets built of it, which go with it.
pub struct Outside {
    lines: LineLengths,
    source: Arc<AnchorSource>,
    sets: SetStore,
}

impl Outside {
    fn of(doc: &Doc) -> Outside {
        Outside {
            lines: LineLengths::of(&doc.text),
            source: Arc::new(anchor_source(doc)),
            sets: SetStore::default(),
        }
    }
}

/// What a file outside the corpus was when it was read, as a held corpus keeps its reading (bug
/// 0712): a text corpus's file never changes; a file on disk is the same while its kernel stamp is
/// ([`eess_kernel::stamp::Stamp`]: its kind, length, both times, inode and device, as git's index
/// stamps a file; bug 0717 made it the family's one stamp).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stamp {
    Text,
    Disk(eess_kernel::stamp::Stamp),
}

impl Stamp {
    /// The stamp of the file at `path` on disk; `None`, so not kept, where it cannot be read or was
    /// modified or changed less than [`eess_kernel::stamp::RACY`] ago.
    pub fn of(path: &Path) -> Option<Stamp> {
        eess_kernel::stamp::Stamp::read(path)
            .filter(|stamp| stamp.settled(std::time::SystemTime::now()))
            .map(Stamp::Disk)
    }
}

/// How a held corpus stamps a file outside it ([`Stamp`]).
pub type Stamps<'a> = dyn Fn(&str) -> Option<Stamp> + 'a;

thread_local! {
    /// How many anchor sets this thread's resolvers built (bug 0700: stock built one per anchor
    /// rule and document, once).
    static ANCHOR_SETS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many anchor sets this thread's resolvers have built.
pub fn anchor_sets_built() -> usize {
    ANCHOR_SETS_BUILT.with(std::cell::Cell::get)
}

/// A held corpus's [`AnchorSource`] of a loaded document, by its path.
pub type AnchorSources<'a> = dyn Fn(&str) -> Option<std::sync::Arc<AnchorSource>> + 'a;

/// A corpus's file index and the folders of its files, as sets: made with the corpus, or kept by a
/// held corpus for every judgement of it, where a call that resolves one link would make them again
/// for each link (finding 5946).
enum FileSets<'a> {
    Made {
        file_index: HashSet<&'a str>,
        directories: HashSet<&'a str>,
    },
    Kept(&'a KeptFileSets),
}

impl<'a> FileSets<'a> {
    fn of(files: &'a [String]) -> FileSets<'a> {
        FileSets::Made {
            file_index: files.iter().map(String::as_str).collect(),
            directories: directories_of(files),
        }
    }
}

/// The folders of `files`' files, each folder above them too.
fn directories_of(files: &[String]) -> HashSet<&str> {
    let mut directories: HashSet<&str> = HashSet::new();
    for rel in files {
        let mut dir = dirname(rel);
        while dir != "." && dir != "/" && directories.insert(dir) {
            dir = dirname(dir);
        }
    }
    directories
}

/// [`FileSets`] a held corpus keeps of its file index.
pub struct KeptFileSets {
    file_index: HashSet<String>,
    directories: HashSet<String>,
}

impl KeptFileSets {
    pub fn of(files: &[String]) -> KeptFileSets {
        KeptFileSets {
            file_index: files.iter().cloned().collect(),
            directories: directories_of(files)
                .into_iter()
                .map(str::to_string)
                .collect(),
        }
    }
}

/// A corpus's documents by their path: made with the corpus, or the index a held corpus keeps of
/// them, borrowed for every judgement of it, where a call that resolves one link would make it again
/// for every document of the corpus (bug 0700: stock built it once per corpus, `indexesOf`). On a
/// path two documents share, the later one, as a map collected from them keeps.
enum Documents<'a> {
    Made(HashMap<&'a str, &'a Doc>),
    Kept {
        by_rel: &'a HashMap<String, usize>,
        docs: &'a [Doc],
    },
}

impl<'a> Documents<'a> {
    fn get(&self, path: &str) -> Option<&'a Doc> {
        match self {
            Documents::Made(made) => made.get(path).copied(),
            Documents::Kept { by_rel, docs } => by_rel.get(path).and_then(|&i| docs.get(i)),
        }
    }

    fn contains_key(&self, path: &str) -> bool {
        self.get(path).is_some()
    }
}

/// A corpus's own reader and matchers (`registerCorpusInternals`).
pub struct Internals<'a> {
    pub read: Box<crate::ReadFile<'a>>,
    pub in_roots: Box<dyn Fn(&str) -> bool + 'a>,
    pub ignored: Box<dyn Fn(&str) -> bool + 'a>,
}

fn split_path(url: &str) -> (&str, &str) {
    match url.find(['?', '#']) {
        None => (url, ""),
        Some(end) => (&url[..end], &url[end..]),
    }
}

fn fragment_of(url: &str) -> Option<&str> {
    let (_, rest) = split_path(url);
    rest.find('#').map(|h| &rest[h + 1..])
}

/// `/(?:^\?|&)plain=1(?:&|$)/` on the URL's query.
fn plain_source(url: &str) -> bool {
    let (_, rest) = split_path(url);
    let query = rest.find('#').map_or(rest, |h| &rest[..h]);
    let mut from = 0;
    while let Some(p) = query[from..].find("plain=1") {
        let at = from + p;
        let before =
            (at == 1 && query.starts_with('?')) || (at >= 1 && query.as_bytes()[at - 1] == b'&');
        let after = query.as_bytes().get(at + 7);
        if before && (after.is_none() || after == Some(&b'&')) {
            return true;
        }
        from = at + 1;
    }
    false
}

fn strip_slashes(s: &str) -> &str {
    s.trim_end_matches('/')
}

/// `linkTargets`: `None` where `decodeURIComponent` throws.
fn link_targets(url: &str, from: &str, options: &Options) -> Option<Vec<String>> {
    let (path, _) = split_path(url);
    if path.is_empty() {
        return Some(Vec::new());
    }
    let decoded = decode_uri_component(path)?;
    if decoded.starts_with('/') {
        let repo_rooted = normalize(decoded.trim_start_matches('/'));
        return Some(match options.root_dir {
            Some(root_dir) => {
                let in_site = normalize(&join(root_dir, &repo_rooted));
                vec![repo_rooted, in_site]
            }
            None => vec![repo_rooted],
        });
    }
    Some(vec![normalize(&join(dirname(from), &decoded))])
}

fn candidates(target: &str, options: &Options) -> Vec<String> {
    let mut out = vec![target.to_string()];
    let bare = strip_slashes(target);
    for ext in options.try_extensions {
        out.push(format!("{bare}{ext}"));
    }
    if let Some(index) = options.try_index {
        out.push(join(bare, index));
    }
    out
}

impl<'a> Corpus<'a> {
    pub fn new(
        root: &'a Path,
        roots: &'a [String],
        files: &'a [String],
        docs: &'a [Doc],
    ) -> Corpus<'a> {
        Corpus::with_sets(
            root,
            roots,
            files,
            FileSets::of(files),
            Documents::Made(docs.iter().map(|d| (d.rel.as_str(), d)).collect()),
        )
    }

    /// [`Corpus::new`], with the sets of its file index its holder keeps ([`KeptFileSets`]) and the
    /// index of its documents by path (`by_rel`, each an index into `docs`), so neither is made
    /// again for each link resolved (bug 0700).
    pub fn kept(
        root: &'a Path,
        roots: &'a [String],
        files: &'a [String],
        docs: &'a [Doc],
        kept: &'a KeptFileSets,
        by_rel: &'a HashMap<String, usize>,
    ) -> Corpus<'a> {
        Corpus::with_sets(
            root,
            roots,
            files,
            FileSets::Kept(kept),
            Documents::Kept { by_rel, docs },
        )
    }

    fn with_sets(
        root: &'a Path,
        roots: &'a [String],
        files: &'a [String],
        sets: FileSets<'a>,
        documents: Documents<'a>,
    ) -> Corpus<'a> {
        Corpus {
            root,
            roots,
            files,
            sets,
            documents,
            unloaded: RefCell::new(HashMap::new()),
            read_outside: std::cell::Cell::new(false),
            anchors: RefCell::new(HashMap::new()),
            kept_sets: None,
            stamps: None,
            internals: None,
            sources: None,
        }
    }

    /// The corpus with its loaded documents' anchor sources as its holder keeps them.
    pub fn with_anchor_sources(mut self, sources: Box<AnchorSources<'a>>) -> Corpus<'a> {
        self.sources = Some(sources);
        self
    }

    /// The corpus with the anchor sets its holder keeps ([`KeptAnchorSets`]).
    pub fn with_kept_anchor_sets(mut self, kept: &'a KeptAnchorSets) -> Corpus<'a> {
        self.kept_sets = Some(kept);
        self
    }

    /// The corpus with the stamps of the files outside it, by which its holder keeps their readings.
    pub fn with_stamps(mut self, stamps: Box<Stamps<'a>>) -> Corpus<'a> {
        self.stamps = Some(stamps);
        self
    }

    /// The corpus with its own reader and matchers, as a builder's corpus has them.
    pub fn with_internals(mut self, internals: Internals<'a>) -> Corpus<'a> {
        self.internals = Some(internals);
        self
    }

    /// Whether `path` is in the corpus's file index.
    fn in_file_index(&self, path: &str) -> bool {
        match &self.sets {
            FileSets::Made { file_index, .. } => file_index.contains(path),
            FileSets::Kept(kept) => kept.file_index.contains(path),
        }
    }

    /// Whether `path` is a folder of a file of the corpus's file index.
    fn is_directory(&self, path: &str) -> bool {
        match &self.sets {
            FileSets::Made { directories, .. } => directories.contains(path),
            FileSets::Kept(kept) => kept.directories.contains(path),
        }
    }

    /// `readCorpusFile`, `None` where it throws.
    fn read_file(&self, path: &str) -> Option<String> {
        self.read_outside.set(true);
        match &self.internals {
            Some(i) => (i.read)(path),
            None => crate::read_text(self.root, path),
        }
    }

    /// Whether `path` is one of the corpus's loaded documents.
    pub fn is_document(&self, path: &str) -> bool {
        self.documents.contains_key(path)
    }

    fn anchors(&self, doc: &Doc, rule: Rule) -> Arc<AnchorSet> {
        let loaded = self.is_document(&doc.rel);
        // A loaded document's set is the held corpus's to keep; a file read from disk and not kept
        // may change.
        let store = self.kept_sets.filter(|_| loaded).map(|kept| &kept.sets);
        self.anchor_set(&doc.rel, rule, store, || {
            self.sources
                .as_ref()
                .filter(|_| loaded)
                .and_then(|sources| sources(&doc.rel))
                .unwrap_or_else(|| Arc::new(anchor_source(doc)))
        })
    }

    /// The anchor set of the file at `rel` under `rule`, built of `source` once; `store`: where the
    /// held corpus keeps it for every judgement of it (its own, for a loaded document; a kept
    /// reading's, for a file outside the corpus).
    fn anchor_set(
        &self,
        rel: &str,
        rule: Rule,
        store: Option<&SetStore>,
        source: impl FnOnce() -> Arc<AnchorSource>,
    ) -> Arc<AnchorSet> {
        let key = (rule, rel.to_string());
        if let Some(known) = self.anchors.borrow().get(&key) {
            return known.clone();
        }
        // A set under a rule of eess-md's own is kept: the same for every judgement. A caller's rule
        // names a rule of this judgement only.
        let keep = store.filter(|_| !matches!(rule, Rule::Host(_)));
        if let Some(known) = keep.and_then(|kept| kept.get(&key)) {
            self.anchors.borrow_mut().insert(key, Arc::clone(&known));
            return known;
        }
        ANCHOR_SETS_BUILT.with(|n| n.set(n.get() + 1));
        let built = Arc::new(anchors_of(&source(), rel, rule));
        if let Some(kept) = keep {
            kept.keep(key.clone(), &built);
        }
        self.anchors.borrow_mut().insert(key, built.clone());
        built
    }

    fn verdict_on(&self, doc: Option<&Doc>, url: &str, options: &Options) -> Option<Frag> {
        let doc = doc?;
        self.verdict_in(&*doc.text, url, options, || self.anchors(doc, options.rule))
    }

    /// The fragment's verdict on a file of `lines` whose anchors are `anchors`.
    fn verdict_in(
        &self,
        lines: &(impl Lines + ?Sized),
        url: &str,
        options: &Options,
        anchors: impl FnOnce() -> Arc<AnchorSet>,
    ) -> Option<Frag> {
        let fragment = fragment_of(url)?;
        if plain_source(url)
            && let Some(line) = judge_line(fragment, lines)
        {
            return Some(line);
        }
        Some(judge_fragment(fragment, &anchors(), options.rule))
    }

    /// The reading of the Markdown file outside the corpus at `path` its holder keeps, read now
    /// where it keeps none of it as it is (bug 0712); `None` where the corpus keeps no such
    /// readings, or the file cannot be stamped. Its answer still reads outside the corpus.
    fn kept_outside(&self, path: &str) -> Option<Option<Arc<Outside>>> {
        let kept = self.kept_sets?;
        let stamp = self.stamps.as_ref()?(path)?;
        Some(kept.outside(path, stamp, || {
            self.unloaded_document(path)
                .map(|doc| Arc::new(Outside::of(&doc)))
        }))
    }

    fn unloaded_document(&self, path: &str) -> Option<Rc<Doc>> {
        self.read_outside.set(true);
        if let Some(known) = self.unloaded.borrow().get(path) {
            return known.clone();
        }
        let doc = self.read_file(path).map(|text| {
            let readings = links::Readings {
                picked: links::parse_fresh(&text),
                other: None,
            };
            Rc::new(Doc::new(path.to_string(), text, readings))
        });
        self.unloaded
            .borrow_mut()
            .insert(path.to_string(), doc.clone());
        doc
    }

    /// `notInCorpusReasons`
    pub fn not_in_corpus_reasons(&self, path: &str) -> Vec<&'static str> {
        let mut reasons = Vec::new();
        if !path.ends_with(".md") {
            reasons.push("not-markdown");
        }
        if self.internals.as_ref().is_some_and(|i| (i.ignored)(path)) {
            reasons.push("ignored");
        }
        let in_roots = match &self.internals {
            Some(i) => (i.in_roots)(path),
            None => crate::in_roots(self.roots, path),
        };
        if !in_roots {
            reasons.push("outside-roots");
        }
        if reasons.is_empty() {
            reasons.push("outside-roots");
        }
        reasons
    }

    fn unloaded_verdict(
        &self,
        path: &str,
        reasons: &[&str],
        url: &str,
        options: &Options,
    ) -> Option<Frag> {
        let fragment = fragment_of(url)?;
        let not_judged = |reason: &'static str| {
            Some(Frag::NotJudged {
                fragment: fragment.to_string(),
                reason,
                file: Some(path.to_string()),
                page: None,
            })
        };
        if reasons.contains(&"ignored") {
            return not_judged("ignored");
        }
        if path.ends_with(".md") {
            if let Some(kept) = self.kept_outside(path) {
                self.read_outside.set(true);
                return match kept {
                    None => not_judged("unreadable"),
                    Some(o) => self.verdict_in(&o.lines, url, options, || {
                        self.anchor_set(path, options.rule, Some(&o.sets), || Arc::clone(&o.source))
                    }),
                };
            }
            return match self.unloaded_document(path) {
                None => not_judged("unreadable"),
                Some(doc) => self.verdict_on(Some(&doc), url, options),
            };
        }
        let Some(text) = self.read_file(path) else {
            return not_judged("unreadable");
        };
        if text.contains('\u{0}') || text.contains('\u{fffd}') || text.starts_with("%PDF-") {
            return not_judged("not-text");
        }
        match judge_line(fragment, text.as_str()) {
            None => not_judged("not-markdown"),
            line => line,
        }
    }

    fn directory_verdict(&self, path: &str, url: &str, options: &Options) -> Option<Frag> {
        let fragment = fragment_of(url)?;
        let pages = options.rule.directory_pages();
        if pages.is_empty() {
            return Some(Frag::NotJudged {
                fragment: fragment.to_string(),
                reason: "no-page-rule",
                file: None,
                page: None,
            });
        }
        let page_path = pages
            .iter()
            .map(|p| join(path, p))
            .find(|p| self.in_file_index(p));
        let Some(page_path) = page_path else {
            return Some(Frag::NotJudged {
                fragment: fragment.to_string(),
                reason: "no-directory-page",
                file: None,
                page: Some(pages.join(" or ")),
            });
        };
        if let Some(loaded) = self.documents.get(page_path.as_str()) {
            return self.verdict_on(Some(loaded), url, options);
        }
        self.unloaded_verdict(
            &page_path,
            &self.not_in_corpus_reasons(&page_path),
            url,
            options,
        )
    }

    fn self_target(&self, url: &str, from: &str, options: &Options) -> Target {
        let doc = self.documents.get(from);
        if doc.is_none()
            && let Some(fragment) = fragment_of(url)
        {
            return Target::This {
                fragment: Some(Frag::NotJudged {
                    fragment: fragment.to_string(),
                    reason: "not-loaded",
                    file: None,
                    page: None,
                }),
            };
        }
        Target::This {
            fragment: self.verdict_on(doc, url, options),
        }
    }

    fn file_target(&self, path: String, url: &str, from: &str, options: &Options) -> Target {
        if path == from {
            return self.self_target(url, from, options);
        }
        if let Some(doc) = self.documents.get(path.as_str()) {
            return Target::Document {
                fragment: self.verdict_on(Some(doc), url, options),
                path,
            };
        }
        let reasons = self.not_in_corpus_reasons(&path);
        let fragment = self.unloaded_verdict(&path, &reasons, url, options);
        Target::NotInCorpus {
            path,
            reasons,
            fragment,
        }
    }

    /// `resolveLink` for an internal link.
    /// [`Corpus::resolve`], and whether its answer is read from the corpus alone: a resolution that
    /// reached a file outside its documents, read now or read before, is not, and is never kept
    /// across calls (bug 0698: the kept answers vouch for what they keep, fail-closed).
    pub fn resolve_vouched(&self, url: &str, from: &str, options: &Options) -> (Target, bool) {
        self.read_outside.set(false);
        let target = self.resolve(url, from, options);
        (target, !self.read_outside.get())
    }

    pub fn resolve(&self, url: &str, from: &str, options: &Options) -> Target {
        let Some(targets) = link_targets(url, from, options) else {
            return Target::Missing {
                tried: vec![url.to_string()],
            };
        };
        if targets.is_empty() {
            return self.self_target(url, from, options);
        }
        let mut tried = Vec::new();
        for target in &targets {
            for candidate in candidates(target, options) {
                if self.in_file_index(&candidate) {
                    return self.file_target(candidate, url, from, options);
                }
                tried.push(candidate);
            }
        }
        for target in &targets {
            let bare = strip_slashes(target);
            if self.is_directory(bare) {
                return Target::Directory {
                    path: bare.to_string(),
                    fragment: self.directory_verdict(bare, url, options),
                };
            }
        }
        Target::Missing { tried }
    }
}

// ---------- the condition ----------

pub struct Fix {
    pub start: usize,
    pub end: usize,
    pub replacement: String,
    pub describe: String,
}

pub struct Finding {
    /// `corpus/broken-links` for the condition's own finding (the gate's id; a builder puts the
    /// rule's context in its place), `md/fragment-not-judged` for a fragment it cannot judge.
    pub rule_id: &'static str,
    pub element: String,
    pub doc: usize,
    pub line: usize,
    pub message: String,
    /// The fragment's remedy; the rule's own suggestion is not in it.
    pub suggestion: Option<String>,
    pub fix: Option<Fix>,
    pub bypass: bool,
}

impl Finding {
    /// The document the finding is in, as its place in the corpus.
    pub fn doc_index(&self) -> usize {
        self.doc
    }
}

fn count(n: &str, one: bool, noun: &str) -> String {
    format!("{n} {noun}{}", if one { "" } else { "s" })
}

fn fragment_message(url: &str, verdict: Option<&Frag>, place: &str) -> Option<String> {
    let verdict = verdict?;
    let fragment = match verdict {
        Frag::Found | Frag::NotJudged { .. } => return None,
        Frag::Absent { fragment, .. }
        | Frag::Malformed { fragment }
        | Frag::OutOfRange { fragment, .. } => fragment,
    };
    let written = if url.strip_prefix('#') == Some(fragment.as_str()) {
        format!("\"{url}\"")
    } else {
        format!("\"{url}\" — \"#{fragment}\"")
    };
    Some(match verdict {
        Frag::Malformed { .. } => {
            format!("broken fragment: {written} is not valid percent-encoding")
        }
        Frag::OutOfRange {
            lines,
            line,
            column,
            ..
        } => {
            if *line < 1.0 {
                format!("broken fragment: {written} names line 0; lines are numbered from 1")
            } else if column.is_some_and(|c| c.0 < 1.0) {
                format!("broken fragment: {written} names column 0; columns are numbered from 1")
            } else {
                match column {
                    None => format!(
                        "broken fragment: {written} is past the end of {place}, which has {}",
                        count(&lines.to_string(), *lines == 1, "line")
                    ),
                    Some((_, length)) => format!(
                        "broken fragment: {written} is past the end of line {} of {place}, which has {}",
                        js_number(*line),
                        count(&length.to_string(), *length == 1, "character")
                    ),
                }
            }
        }
        Frag::Absent {
            rule,
            uncounted: Some((element, attribute)),
            ..
        } => {
            let article = if element.starts_with(['a', 'e', 'i', 'o', 'u']) {
                "an"
            } else {
                "a"
            };
            format!(
                "broken fragment: {written} names the {attribute} of {article} <{element}> in {place}, which the {rule} anchor rule does not count as an anchor"
            )
        }
        Frag::Absent { rule, .. } => {
            format!(
                "broken fragment: {written} is no heading or anchor in {place} under the {rule} anchor rule"
            )
        }
        Frag::Found | Frag::NotJudged { .. } => return None,
    })
}

fn fragment_remedy(verdict: Option<&Frag>, words: &Words) -> Option<String> {
    let publisher = format!(
        "If the target is published by another renderer, pass its rule as `{}`.",
        words.step("anchorRule")
    );
    match verdict? {
        Frag::OutOfRange {
            lines,
            line,
            column,
            ..
        } => Some(if *lines == 0 {
            "The file is empty: link it without a line.".to_string()
        } else if column.is_none() {
            format!("Point the fragment at a line the file has (1 to {lines}).")
        } else {
            format!(
                "Point the fragment at a column line {} has, or drop the column.",
                js_number(*line)
            )
        }),
        Frag::Absent {
            rule,
            uncounted: Some(_),
            ..
        } => Some(format!(
            "Point the fragment at a heading or an anchor the {rule} rule counts. {publisher}"
        )),
        Frag::Absent {
            nearest, case_only, ..
        } => {
            let near = if nearest.is_empty() {
                "Point the fragment at a heading or anchor in the target.".to_string()
            } else {
                let list: Vec<String> = nearest.iter().map(|id| format!("#{id}")).collect();
                format!(
                    "The nearest: {}{}",
                    list.join(", "),
                    match case_only {
                        None => ".".to_string(),
                        Some(c) => format!(" (#{c} differs only in letter case)."),
                    }
                )
            };
            Some(format!("{near} {publisher}"))
        }
        _ => None,
    }
}

fn not_judged_why(reason: &str, page: Option<&str>) -> String {
    match reason {
        "ignored" => "the corpus ignores the file".into(),
        "not-markdown" => "it is not Markdown, and the fragment is not a line (`#L5`)".into(),
        "not-text" => "it is not a text file and has neither anchors nor lines".into(),
        "no-directory-page" => format!(
            "the directory has no {}, the page the anchor rule shows for it",
            page.unwrap_or("page")
        ),
        "no-page-rule" => "the anchor rule names no page for a directory".into(),
        "unreadable" => "the file cannot be read".into(),
        _ => "the linking document is not one the corpus loaded, so its anchors are unknown".into(),
    }
}

fn not_judged_remedy(reason: &str, page: Option<&str>, words: &Words) -> String {
    match reason {
        "ignored" => {
            "Remove the file from the corpus's `ignore`, or link it without a fragment.".into()
        }
        "not-markdown" => "Link the file without a fragment, or link a line of it as `#L5`.".into(),
        "not-text" => "Link the file without a fragment.".into(),
        "no-directory-page" => format!(
            "Add a {} to the directory, or link a file in it.",
            page.unwrap_or("page")
        ),
        "no-page-rule" => format!(
            "Link a file in the directory, or pass an `{}` that names a directory page.",
            words.step("anchorRule")
        ),
        "unreadable" => "Make the file readable, or link it without a fragment.".into(),
        _ => "Resolve the link against a corpus that loads its document.".into(),
    }
}

/// `writeDestination`.
fn write_destination(target: &str, angle: bool) -> Option<String> {
    if ENTITY_RE.with(|re| re.find(target).is_some()) || target.contains(['<', '>', '\\', '\n']) {
        return None;
    }
    if angle {
        return Some(target.to_string());
    }
    Some(
        if target.chars().any(|c| js_ws(c) || c == '(' || c == ')') {
            format!("<{target}>")
        } else {
            target.to_string()
        },
    )
}

struct Unjudged {
    path: String,
    reason: &'static str,
    page: Option<String>,
    first: Option<(usize, usize)>,
    n_links: usize,
    sites: Vec<String>,
    seen: HashSet<String>,
}

/// One internal link with its document.
pub struct Item<'a> {
    pub doc: usize,
    pub link: &'a Link,
}

impl<'a> Corpus<'a> {
    pub fn moved_link_fix(
        &self,
        doc: &Doc,
        link: &Link,
        link_count: usize,
        by_basename: &HashMap<&str, Vec<&str>>,
        options: &Options,
    ) -> Option<Fix> {
        let (start, end) = link.span?;
        let (path, rest) = split_path(&link.url);
        let base = &path[strip_slashes(path).rfind('/').map_or(0, |i| i + 1)..];
        let matches = by_basename.get(base)?;
        if matches.len() != 1 {
            return None;
        }
        let target = matches[0];
        let url = format!("{}{rest}", relative_link_path(&doc.rel, target));
        if url == link.url {
            return None;
        }
        let moved = self.resolve(&url, &doc.rel, options);
        if moved.path() != Some(target) {
            return None;
        }
        if fragment_of(&url).is_some() && !matches!(moved.fragment(), Some(Frag::Found)) {
            return None;
        }
        let text = &doc.text;
        let tb = text.as_bytes();
        let angle = start >= 1 && tb.get(start - 1) == Some(&b'<') && tb.get(end) == Some(&b'>');
        let replacement = write_destination(&url, angle)?;
        let fixed = format!("{}{}{}", text.get(..start)?, replacement, text.get(end..)?);
        let at = if replacement.starts_with('<') && !angle {
            start + 1
        } else {
            start
        };
        let after = links::collect(
            &links::parse_fresh(&fixed),
            &std::sync::Arc::from(fixed.as_str()),
        );
        if after.links.len() != link_count
            || !after
                .links
                .iter()
                .any(|l| l.url == url && l.span.map(|s| s.0) == Some(at))
        {
            return None;
        }
        Some(Fix {
            start: doc.unit(start),
            end: doc.unit(start) + link.url.encode_utf16().count(),
            describe: format!("rewrite link \"{}\" → \"{}\"", link.url, replacement),
            replacement,
        })
    }

    /// `linkResolves(corpus, options).evaluate(links)`, and each link's target.
    pub fn evaluate(
        &self,
        docs: &[Doc],
        counts: &[usize],
        items: &[Item],
        options: &Options,
        words: &Words,
    ) -> (Vec<Target>, Vec<Finding>) {
        let by_basename = by_basename(self.files);
        let mut targets = Vec::with_capacity(items.len());
        let mut found: Vec<Finding> = Vec::new();
        let mut reported: HashSet<(usize, usize)> = HashSet::new();
        let mut not_judged = NotJudged::default();
        for item in items {
            let doc = &docs[item.doc];
            let link = item.link;
            let target = self.resolve(&link.url, &doc.rel, options);
            let reachable = match &target {
                Target::This { .. } | Target::Document { .. } | Target::NotInCorpus { .. } => true,
                Target::Directory { .. } => options.resolve_directories,
                _ => false,
            };
            let def_suffix = link
                .definition
                .as_ref()
                .map_or(String::new(), |(label, _)| {
                    format!(" (the definition of [{label}])")
                });
            let line = link.definition.as_ref().map_or(link.line, |d| d.1);
            if reachable {
                let place = match &target {
                    Target::This { .. } => "this document".to_string(),
                    Target::Directory { path, .. } => format!("the page of {path}/"),
                    _ => target.path().unwrap_or("").to_string(),
                };
                if let Some(Frag::NotJudged {
                    reason, file, page, ..
                }) = target.fragment()
                {
                    let path = file.clone().unwrap_or_else(|| match &target {
                        Target::This { .. } => doc.rel.clone(),
                        _ => target.path().unwrap_or("").to_string(),
                    });
                    not_judged.note((path, reason, page), (item.doc, line), doc, link);
                } else if let Some(message) = fragment_message(&link.url, target.fragment(), &place)
                    && (link.definition.is_none() || reported.insert((item.doc, line)))
                {
                    found.push(Finding {
                        rule_id: crate::rule_ids::corpus::BROKEN_LINKS,
                        element: format!("{} → {}", doc.rel, link.url),
                        doc: item.doc,
                        line,
                        message: format!("{message}{def_suffix}"),
                        suggestion: fragment_remedy(target.fragment(), words),
                        fix: None,
                        bypass: false,
                    });
                }
            } else if !matches!(target, Target::External)
                && (link.definition.is_none() || reported.insert((item.doc, line)))
            {
                let hint = directory_hint(&target, link, doc, options, words);
                found.push(Finding {
                    rule_id: crate::rule_ids::corpus::BROKEN_LINKS,
                    element: format!("{} → {}", doc.rel, link.url),
                    doc: item.doc,
                    line,
                    message: format!("broken link: \"{}\" does not resolve to a file in the repo{hint}{def_suffix}", link.url),
                    suggestion: None,
                    fix: self.moved_link_fix(doc, link, counts[item.doc], &by_basename, options),
                    bypass: false,
                });
            }
            targets.push(target);
        }
        found.extend(not_judged.list.into_iter().map(|u| u.finding(words)));
        (targets, found)
    }
}

/// Each file of the index by its base name.
pub(crate) fn by_basename(files: &[String]) -> HashMap<&str, Vec<&str>> {
    let mut by_basename: HashMap<&str, Vec<&str>> = HashMap::new();
    for rel in files {
        by_basename
            .entry(&rel[rel.rfind('/').map_or(0, |i| i + 1)..])
            .or_default()
            .push(rel);
    }
    by_basename
}

/// A link to a directory that this check does not resolve: which directory it is, and which root
/// it was found under when the link reads two ways.
fn directory_hint(
    target: &Target,
    link: &Link,
    doc: &Doc,
    options: &Options,
    words: &Words,
) -> String {
    let Target::Directory { path, .. } = target else {
        return String::new();
    };
    let all: Vec<String> = link_targets(&link.url, &doc.rel, options)
        .unwrap_or_default()
        .iter()
        .map(|t| strip_slashes(t).to_string())
        .collect();
    let label = if all.len() > 1 {
        if all.iter().position(|t| t == path) == Some(0) {
            " (repo-root)"
        } else {
            " (content-root)"
        }
    } else {
        ""
    };
    format!(
        " — \"{path}\"{label} is a real directory; this check runs with {} off",
        words.step("resolveDirectories")
    )
}

/// The links whose fragment is not judged, one entry per path and reason, in the order first met.
#[derive(Default)]
struct NotJudged {
    list: Vec<Unjudged>,
    at: HashMap<(String, &'static str), usize>,
}

impl NotJudged {
    /// One such link: counted once (a definition once per site, an inline link once per place).
    fn note(
        &mut self,
        (path, reason, page): (String, &'static str, &Option<String>),
        (d, line): (usize, usize),
        doc: &Doc,
        link: &Link,
    ) {
        let at = *self.at.entry((path.clone(), reason)).or_insert_with(|| {
            self.list.push(Unjudged {
                path,
                reason,
                page: page.clone(),
                first: None,
                n_links: 0,
                sites: Vec::new(),
                seen: HashSet::new(),
            });
            self.list.len() - 1
        });
        let entry = &mut self.list[at];
        let site = format!("{}:{line}", doc.rel);
        let key2 = match (&link.definition, link.span) {
            (Some(_), _) => site.clone(),
            (None, Some((s, _))) => format!("{site}\u{0}{}", doc.unit(s)),
            (None, None) => format!("{site}\u{0}undefined"),
        };
        if entry.seen.insert(key2) {
            if entry.first.is_none() {
                entry.first = Some((d, line));
            }
            entry.n_links += 1;
            if !entry.sites.contains(&site) {
                entry.sites.push(site);
            }
        }
    }
}

impl Unjudged {
    /// `md/fragment-not-judged`: the links into one file whose fragment is not judged, and why.
    fn finding(self, words: &Words) -> Finding {
        let shown: Vec<String> = if self.sites.len() > 5 {
            let mut s: Vec<String> = self.sites[..5].to_vec();
            s.push(format!("{} more", self.sites.len() - 5));
            s
        } else {
            self.sites.clone()
        };
        let (doc, line) = self.first.unwrap_or((usize::MAX, 0));
        Finding {
            rule_id: "md/fragment-not-judged",
            element: format!("{} (fragments)", self.path),
            doc,
            line,
            message: format!(
                "the fragment of {} into {} is not judged: {}, so this rule cannot judge whether it names a place there ({})",
                count(&self.n_links.to_string(), self.n_links == 1, "link"),
                self.path,
                not_judged_why(self.reason, self.page.as_deref()),
                shown.join(", ")
            ),
            suggestion: Some(not_judged_remedy(self.reason, self.page.as_deref(), words)),
            fix: None,
            bypass: true,
        }
    }
}

pub fn finding_json(root: &str, docs: &[Doc], f: &Finding) -> Value {
    let mut o = Map::new();
    let file = docs
        .get(f.doc)
        .map_or(String::new(), |d| format!("{root}/{}", d.rel));
    o.insert("ruleId".into(), f.rule_id.into());
    o.insert("element".into(), f.element.clone().into());
    o.insert("file".into(), file.clone().into());
    o.insert("line".into(), f.line.into());
    o.insert("message".into(), f.message.clone().into());
    if let Some(s) = &f.suggestion {
        o.insert("suggestion".into(), s.clone().into());
    }
    if let Some(fix) = &f.fix {
        o.insert(
            "fix".into(),
            json!({ "file": file, "start": fix.start, "end": fix.end, "replacement": fix.replacement, "describe": fix.describe }),
        );
    }
    if f.bypass {
        o.insert("bypassFilters".into(), true.into());
    }
    Value::Object(o)
}

/// Both option sets over every internal link, in document order. Returns the JSON when asked.
pub fn judge(
    root: &Path,
    roots: &[String],
    files: &[String],
    docs: &[Doc],
    extracted: &[DocLinks],
    want_json: bool,
) -> Value {
    let corpus = Corpus::new(root, roots, files, docs);
    let items: Vec<Item> = extracted
        .iter()
        .enumerate()
        .flat_map(|(doc, x)| {
            x.links
                .iter()
                .filter(|l| !l.external)
                .map(move |link| Item { doc, link })
        })
        .collect();
    let counts: Vec<usize> = extracted.iter().map(|x| x.links.len()).collect();
    let root_text = root.to_string_lossy();
    let root_text = if root_text.len() > 1 {
        root_text.trim_end_matches('/')
    } else {
        &root_text
    };
    let mut out = Map::new();
    let mut summary = Vec::new();
    for (name, options) in [("site", &SITE_OPTS), ("repo", &REPO_OPTS)] {
        let (targets, findings) = corpus.evaluate(docs, &counts, &items, options, &TYPESCRIPT);
        summary.push(format!("{name}: {} findings", findings.len()));
        if want_json {
            out.insert(
                name.into(),
                json!({
                    "targets": targets.iter().map(Target::json).collect::<Vec<_>>(),
                    "findings": findings.iter().map(|f| finding_json(root_text, docs, f)).collect::<Vec<_>>(),
                }),
            );
        }
    }
    eprintln!(
        "judged {} internal links | {}",
        items.len(),
        summary.join(", ")
    );
    Value::Object(out)
}

#[cfg(test)]
mod tests {
    use super::{
        AnchorSource, Corpus, KeptAnchorSets, KeptFileSets, REPO_OPTS, SITE_OPTS, Target,
        alias_base, anchor_source, github_ids, vitepress_ids,
    };
    use crate::links::{self, Doc};
    use std::path::Path;
    use std::sync::Arc;

    /// A held corpus's index of `docs` by path, as `MdCorpus` keeps it: the later one on a shared path.
    fn index_of(docs: &[Doc]) -> std::collections::HashMap<String, usize> {
        docs.iter()
            .enumerate()
            .map(|(i, d)| (d.rel.clone(), i))
            .collect()
    }

    fn paths(files: &[&str]) -> Vec<String> {
        files.iter().map(|f| (*f).to_string()).collect()
    }

    fn doc(rel: &str, text: &str) -> Doc {
        let readings = links::Readings {
            picked: links::parse_fresh(text),
            other: None,
        };
        Doc::new(rel.to_string(), text.to_string(), readings)
    }

    /// A loaded document's fragment is judged against what its holder keeps of its anchors, read
    /// once, not against its tree read again for each link (finding 5946); a document the corpus
    /// did not load is read for its anchors as before.
    #[test]
    fn a_kept_anchor_source_is_what_a_fragment_is_judged_against() {
        let docs = vec![doc("a.md", "# Read\n\n<a id=\"box\"></a>\n")];
        let files = vec!["a.md".to_string()];
        let kept = Arc::new(AnchorSource {
            headings: vec!["Kept".to_string()],
            html: Vec::new(),
        });
        let root = Path::new("/nowhere");
        let read = anchor_source(&docs[0]);
        assert_eq!(read.headings, ["Read"]);
        assert_eq!(read.html, [("a".to_string(), "id", "box".to_string())]);
        let corpus =
            Corpus::new(root, &[], &files, &docs).with_anchor_sources(Box::new(move |rel| {
                (rel == "a.md").then(|| Arc::clone(&kept))
            }));
        let found = |url: &str| match corpus.resolve(url, "a.md", &REPO_OPTS) {
            Target::This { fragment } => fragment.map(|f| f.json()["kind"].clone()),
            _ => None,
        };
        assert_eq!(found("#kept"), Some("found".into()));
        assert_eq!(found("#read"), Some("absent".into()));
        assert_eq!(found("#box"), Some("absent".into()));
    }

    /// The file sets a held corpus keeps resolve a path, a file of a folder and a folder as the
    /// sets made with the corpus do.
    #[test]
    fn kept_file_sets_resolve_as_made_ones() {
        let docs = vec![doc("a.md", "# A\n")];
        let files = paths(&["a.md", "d/e/f.txt", "d/g.md"]);
        let kept = KeptFileSets::of(&files);
        let root = Path::new("/nowhere");
        let made = Corpus::new(root, &[], &files, &docs);
        let by_rel = index_of(&docs);
        let held = Corpus::kept(root, &[], &files, &docs, &kept, &by_rel);
        for url in ["d/g.md", "./d/e/f.txt", "d/e", "d", "missing.md", "d/e/"] {
            assert_eq!(
                made.resolve(url, "a.md", &REPO_OPTS).json(),
                held.resolve(url, "a.md", &REPO_OPTS).json(),
                "{url}"
            );
        }
    }

    /// Bug 0700: a held corpus, its documents read through its kept index and its anchor sets kept
    /// across resolvers, answers as a corpus made for one call: links into its documents, with and
    /// without a fragment, under either built-in rule (the kept sets are keyed by rule as well as by
    /// document), and on a path two documents share (the later one, in both).
    #[test]
    fn a_held_corpus_resolves_as_one_made_for_the_call() {
        let docs = vec![
            doc("a.md", "# A\n\n## One\n"),
            doc("b.md", "# B\n\n## Snake_Case\n"),
            doc("c.md", "# C\n\n## First\n"),
            doc("c.md", "# C\n\n## Second\n"),
        ];
        let headings = ["Snake_Case".to_string()];
        assert_ne!(
            github_ids(&headings),
            vitepress_ids(&headings),
            "the rules differ here"
        );
        let files = paths(&["a.md", "b.md", "c.md"]);
        let root = Path::new("/nowhere");
        let made = Corpus::new(root, &[], &files, &docs);
        let by_rel = index_of(&docs);
        let (file_sets, anchor_sets) = (KeptFileSets::of(&files), KeptAnchorSets::default());
        let urls = [
            "b.md",
            "b.md#snake_case",
            "b.md#snake-case",
            "#one",
            "#two",
            "c.md#first",
            "c.md#second",
            "./a.md#one",
        ];
        for pass in 0..2 {
            for opts in [&REPO_OPTS, &SITE_OPTS] {
                let held = Corpus::kept(root, &[], &files, &docs, &file_sets, &by_rel)
                    .with_kept_anchor_sets(&anchor_sets);
                for url in urls {
                    assert_eq!(
                        made.resolve(url, "a.md", opts).json(),
                        held.resolve(url, "a.md", opts).json(),
                        "pass {pass}, {:?}, {url}",
                        opts.rule
                    );
                }
            }
        }
    }

    /// `aliasBase` tries each alias in turn: a first alias with no usable prefix does not hide a
    /// later one's (finding 4989).
    #[test]
    fn every_alias_is_tried_for_the_prefix() {
        let aliases = ["install-x".to_string(), "user-content-install".to_string()];
        assert_eq!(
            alias_base("user-content-instal", "install", &aliases),
            "instal"
        );
        assert_eq!(alias_base("instal", "install", &aliases), "instal");
        assert_eq!(
            alias_base("user-content-instal", "install", &[]),
            "user-content-instal"
        );
    }

    /// Bug 0712: the line lengths a kept file is judged by are the text's own, line for line: the
    /// count, and each line's length in UTF-16 code units, its `\r` aside, past the last line too.
    #[test]
    fn kept_line_lengths_are_the_texts() {
        use super::{LineLengths, Lines};
        for text in [
            "",
            "a",
            "a\n",
            "a\r\nbb\r\n",
            "ab\u{1F600}\n\nc",
            "\n\n",
            "x\r",
            "é\u{1F600}\r\n# H\n",
        ] {
            let kept = LineLengths::of(text);
            assert_eq!(kept.count(), text.count(), "{text:?}");
            for i in 0..text.count() + 2 {
                assert_eq!(kept.length(i), text.length(i), "{text:?} line {i}");
            }
        }
    }

    /// Bug 0712: a held corpus reads a Markdown file outside it once while the file is as it was (a
    /// text corpus's file always is), however many resolutions reach it; each answer still reads
    /// outside the corpus, so no host keeps it.
    #[test]
    fn a_held_corpus_reads_a_file_outside_it_once() {
        use super::Frag;
        use crate::link_rule::MdCorpus;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let files = vec![
            (
                "docs/a.md".to_string(),
                "# A\n\n[o](../o/y.md#old)\n".to_string(),
            ),
            ("o/y.md".to_string(), "# Y\n\n## Old\n".to_string()),
        ];
        let options = crate::corpus_load::Options {
            roots: Some(vec!["docs/**".to_string()]),
            ..Default::default()
        };
        let loaded = crate::corpus_load::corpus_from_text(&files, None, &options).unwrap();
        let reads = Arc::new(AtomicUsize::new(0));
        let (texts, counted) = (files.clone(), Arc::clone(&reads));
        let c = MdCorpus::new(
            &loaded,
            Box::new(move |rel: &str| {
                counted.fetch_add(1, Ordering::Relaxed);
                texts.iter().find(|(p, _)| p == rel).map(|(_, t)| t.clone())
            }),
        )
        .unwrap()
        .of_texts(true);
        let root = Path::new(&loaded.root);
        let before = reads.load(Ordering::Relaxed);
        for _ in 0..3 {
            let (target, vouched) =
                c.resolver(root)
                    .resolve_vouched("../o/y.md#old", "docs/a.md", &REPO_OPTS);
            assert!(!vouched, "an answer read outside the corpus is vouched for");
            assert!(matches!(
                target,
                Target::NotInCorpus {
                    fragment: Some(Frag::Found),
                    ..
                }
            ));
        }
        assert_eq!(reads.load(Ordering::Relaxed) - before, 1);
    }

    /// Bug 0712: a file modified or changed less than two seconds ago is not stamped, so not kept:
    /// a second change within a coarse clock's grain would leave its stamp as it was. Its time of
    /// change counts even when its time of modification is set far back; a file that cannot be read
    /// is not stamped either.
    #[test]
    fn a_file_changed_less_than_two_seconds_ago_is_not_stamped() {
        use super::Stamp;
        let dir = std::env::temp_dir().join(format!("eess-stamp-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("y.md");
        std::fs::write(&file, "# Y\n").unwrap();
        assert_eq!(Stamp::of(&file), None, "just written");
        let old = std::time::UNIX_EPOCH + std::time::Duration::from_secs(946_684_800);
        std::fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(old)
            .unwrap();
        assert_eq!(
            Stamp::of(&file),
            None,
            "modified long ago, changed just now"
        );
        assert_eq!(Stamp::of(&dir.join("missing.md")), None, "missing");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

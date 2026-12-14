//! Port of eess-md's parse choice (`model/prose.ts`), document (`model/document.ts`), section index
//! (`model/sections.ts`) and link walk (`model/links.ts`, `definitions.ts`, `destination.ts`).
//! Offsets and columns are bytes here; `urlStart`/`urlEnd` are converted to UTF-16 units at the end.
use crate::num::{isize_of, u32_of, usize_of};
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use markdown::mdast::Node;
use markdown::to_mdast;

use crate::html::{self, Cause, HtmlRead, InlineKind, js_trim, js_ws};
use crate::model::Path as SectionPath;
use crate::piece::Piece;

// ---------- parsing ----------

pub fn fix_up(node: &mut Node) {
    if let Some(children) = node.children_mut() {
        for child in children.iter_mut() {
            fix_up(child);
        }
    }
    // The same two steps as the hand-off's adapter (`handoff::adapt`) that the link walk can see.
    if let Node::ListItem(item) = node
        && item.checked.is_some()
        && let Some(Node::Paragraph(p)) = item.children.first_mut()
    {
        let opens_with_text = matches!(p.children.first(), Some(Node::Text(_)));
        if !opens_with_text && let Some(pos) = p.position.as_mut() {
            pos.start.column = pos.start.column.saturating_sub(4);
            pos.start.offset = pos.start.offset.saturating_sub(4);
        }
    }
    if matches!(node, Node::List(_) | Node::ListItem(_)) {
        let last_end = node
            .children()
            .and_then(|c| c.last())
            .and_then(|c| c.position())
            .map(|p| p.end.clone());
        if let (Some(end), Some(pos)) = (last_end, node.position_mut()) {
            pos.end = end;
        }
    }
}

pub fn parse_with(text: &str, front_matter: bool) -> Node {
    let options = crate::front_matter::options(text, front_matter);
    let mut root = to_mdast(text, &options).unwrap_or_else(|_| {
        Node::Root(markdown::mdast::Root {
            children: Vec::new(),
            position: None,
        })
    });
    // A byte order mark keeps its place: every offset is where it names in the text eess-md read,
    // so what it slices is what the node holds (finding 6096; stock 8595143 slices one character
    // early, eess bug 0669).
    fix_up(&mut root);
    root
}

pub fn first_child(root: &Node) -> Option<&Node> {
    root.children().and_then(|c| c.first())
}

pub fn is_external(url: &str) -> bool {
    let b = url.as_bytes();
    if b.starts_with(b"//") {
        return true;
    }
    if !b.first().is_some_and(u8::is_ascii_alphabetic) {
        return false;
    }
    for &c in &b[1..] {
        if c == b':' {
            return true;
        }
        if !(c.is_ascii_alphanumeric() || matches!(c, b'+' | b'.' | b'-')) {
            return false;
        }
    }
    false
}

fn start_line(node: &Node) -> usize {
    node.position().map_or(0, |p| p.start.line)
}

/// Both readings of a text: the one `parseMarkdown` picks, and the other when the text opens with a
/// line-1 `---` block (`otherReading`).
#[derive(Clone)]
pub struct Readings {
    pub picked: Node,
    pub other: Option<Node>,
}

pub fn parse_readings(text: &str, want_other: bool) -> Readings {
    let as_fm = parse_with(text, true);
    let Some(block) = crate::front_matter::block(&as_fm) else {
        return Readings {
            picked: as_fm,
            other: None,
        };
    };
    let opens = text.starts_with("---") || text.starts_with("\u{feff}---");
    if !crate::front_matter::plain_reading_needed(block) {
        let other = (want_other && opens).then(|| parse_with(text, false));
        return Readings {
            picked: as_fm,
            other,
        };
    }
    let whole = parse_with(text, false);
    if crate::front_matter::not_front_matter_because(block, &whole).is_none() {
        Readings {
            picked: as_fm,
            other: opens.then_some(whole),
        }
    } else {
        Readings {
            picked: whole,
            other: opens.then_some(as_fm),
        }
    }
}

pub fn parse_fresh(text: &str) -> Node {
    parse_readings(text, false).picked
}

// ---------- document ----------

#[derive(Clone)]
pub struct Section {
    pub name: Piece,
    pub depth: u8,
    pub line: usize,
    pub end_line: usize,
}

/// A copy is cheap: the text, the section index and the unit map are shared by every copy, so every
/// corpus holding a text holds them once (findings 4278, 4312); only `rel` is a copy's own.
#[derive(Clone)]
pub struct Doc {
    pub rel: String,
    /// Shared with the field readers' document (`docs::D`) made from it.
    pub text: Arc<str>,
    /// Both readings, until [`Doc::lighten`] drops them: a held corpus keeps only its text and what
    /// was read from it (finding 4278), and a reading asked for later is read again from the text.
    trees: Option<(Node, Option<Node>)>,
    pub sections: Arc<[Section]>,
    /// Byte offset to UTF-16 unit: see [`Units`].
    units: Units,
}

/// Byte offset to UTF-16 unit for a text: each character that is not ASCII, as its first byte, the
/// byte after it, and how many more bytes than UTF-16 units the text holds up to that byte. An ASCII
/// text holds none. (A map of every byte cost four bytes per byte of text: finding 4278.)
#[derive(Clone)]
pub struct Units(Arc<[(u32, u32, u32)]>);

impl Units {
    pub fn of(text: &str) -> Units {
        let mut marks = Vec::new();
        if !text.is_ascii() {
            let mut ahead = 0u32;
            for (i, c) in text.char_indices() {
                if !c.is_ascii() {
                    ahead += u32_of(c.len_utf8() - c.len_utf16());
                    marks.push((u32_of(i), u32_of(i + c.len_utf8()), ahead));
                }
            }
        }
        Units(marks.into())
    }

    /// The UTF-16 unit at `byte` of a text of `len` bytes: a byte inside a character is that
    /// character's first unit.
    pub fn unit(&self, byte: usize, len: usize) -> usize {
        let b = u32_of(byte.min(len));
        // The last character starting at or before `b`.
        let n = self.0.partition_point(|&(start, _, _)| start <= b);
        if n == 0 {
            return b as usize;
        }
        let (start, end, ahead) = self.0[n - 1];
        if b >= end {
            return (b - ahead) as usize;
        }
        let before = if n >= 2 { self.0[n - 2].2 } else { 0 };
        (start - before) as usize
    }
}

fn node_text(node: &Node, out: &mut String) {
    match node {
        Node::InlineCode(c) => {
            out.push('`');
            out.push_str(&c.value);
            out.push('`');
        }
        _ => {
            if let Some(v) = value_of(node) {
                out.push_str(v);
            } else if let Some(children) = node.children() {
                for c in children {
                    node_text(c, out);
                }
            }
        }
    }
}

fn value_of(node: &Node) -> Option<&str> {
    Some(match node {
        Node::Text(x) => &x.value,
        Node::InlineCode(x) => &x.value,
        Node::Html(x) => &x.value,
        Node::Code(x) => &x.value,
        Node::Yaml(x) => &x.value,
        Node::Toml(x) => &x.value,
        Node::Math(x) => &x.value,
        Node::InlineMath(x) => &x.value,
        _ => return None,
    })
}

fn text_of(node: &Node, out: &mut String) {
    if let Some(v) = value_of(node) {
        out.push_str(v);
    } else if let Some(children) = node.children() {
        for c in children {
            text_of(c, out);
        }
    }
}

pub fn line_count(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let t = text.strip_suffix('\n').unwrap_or(text);
    t.bytes().filter(|b| *b == b'\n').count() + 1
}

impl Doc {
    pub fn new(rel: String, text: String, readings: Readings) -> Doc {
        Doc::shared(rel, text.into(), readings)
    }

    /// [`Doc::new`] over a text already shared.
    pub fn shared(rel: String, text: Arc<str>, readings: Readings) -> Doc {
        let Readings {
            picked: root,
            other,
        } = readings;
        let end = line_count(&text);
        let mut sections: Vec<Section> = Vec::new();
        let mut open: Vec<usize> = Vec::new();
        for node in root.children().map_or(&[][..], |c| c.as_slice()) {
            if let Node::Heading(h) = node {
                let mut name = String::new();
                node_text(node, &mut name);
                let line = start_line(node);
                while open.last().is_some_and(|&o| sections[o].depth >= h.depth) {
                    if let Some(closed) = open.pop() {
                        sections[closed].end_line = line.saturating_sub(1);
                    }
                }
                open.push(sections.len());
                let within = node
                    .position()
                    .map_or(0..0, |p| p.start.offset..p.end.offset);
                sections.push(Section {
                    name: Piece::found(&text, within, js_trim(&name)),
                    depth: h.depth,
                    line,
                    end_line: end,
                });
            }
        }
        let units = Units::of(&text);
        Doc {
            rel,
            text,
            trees: Some((root, other)),
            sections: sections.into(),
            units,
        }
    }

    /// The tree of the reading `parseMarkdown` picks while the document holds it; `None` once it is
    /// lightened (bug 0707: what reads a held document's tree reads it before, not by a parse again).
    pub fn tree(&self) -> Option<&Node> {
        self.trees.as_ref().map(|(root, _)| root)
    }

    /// The reading `parseMarkdown` picks. A lightened document reads it again from its text: the
    /// same parse, so the same tree.
    pub fn root(&self) -> Cow<'_, Node> {
        match &self.trees {
            Some((root, _)) => Cow::Borrowed(root),
            None => Cow::Owned(parse_readings(&self.text, false).picked),
        }
    }

    /// The other reading of a text that opens with a line-1 `---` block (`otherReading`). Only a
    /// document made from both readings (`parse_readings(text, true)`) may be lightened.
    pub fn other(&self) -> Option<Cow<'_, Node>> {
        match &self.trees {
            Some((_, other)) => other.as_ref().map(Cow::Borrowed),
            None => parse_readings(&self.text, true).other.map(Cow::Owned),
        }
    }

    /// Drops the readings; [`Doc::root`] and [`Doc::other`] read them again when asked.
    pub fn lighten(&mut self) {
        self.trees = None;
    }

    pub fn unit(&self, byte: usize) -> usize {
        self.units.unit(byte, self.text.len())
    }

    /// What the unit map allocates.
    pub fn units_weight(&self) -> usize {
        crate::weight::chunk(16 + std::mem::size_of_val(&*self.units.0))
    }

    /// The names of the sections `line` is in, outermost first, shared with the path at the line
    /// asked last when it is the same (`last`): the links of one section hold one path.
    fn section_path_shared(
        &self,
        line: usize,
        last: &mut Option<(Vec<usize>, SectionPath)>,
    ) -> SectionPath {
        let at: Vec<usize> = (0..self.sections.len())
            .filter(|&i| self.sections[i].line <= line && line <= self.sections[i].end_line)
            .collect();
        if let Some((was, path)) = last.as_ref()
            && *was == at
        {
            return Arc::clone(path);
        }
        let path: SectionPath = at.iter().map(|&i| self.sections[i].name.clone()).collect();
        *last = Some((at, Arc::clone(&path)));
        path
    }
}

// ---------- links ----------

/// A block a link is in: its line, and its first line's text from where the block starts (a piece
/// of the document's text).
#[derive(Debug, PartialEq, Eq)]
pub struct Block {
    pub line: usize,
    pub text: Piece,
}

#[derive(Debug, Clone)]
pub struct Link {
    pub url: String,
    pub text: String,
    pub line: usize,
    pub external: bool,
    /// The URL's span in the source, in bytes.
    pub span: Option<(usize, usize)>,
    /// The definition's label and line, for a reference-style link.
    pub definition: Option<(String, usize)>,
    pub block_path: Vec<Arc<Block>>,
    pub section_path: SectionPath,
    pub only_where: Option<&'static str>,
    pub shadowed_at: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Unread {
    pub line: usize,
    pub cause: Cause,
    pub attributes: Option<Vec<String>>,
    pub block_path: Vec<Arc<Block>>,
    pub section_path: SectionPath,
}

struct DefSite {
    label: String,
    line: usize,
    url: String,
    span: Option<(usize, usize)>,
}

/// `destinationAt`.
fn destination_at(raw: &str, from: usize) -> Option<usize> {
    let mut i = from;
    let mut line_endings = 0;
    if i > raw.len() || !raw.is_char_boundary(i) {
        return Some(i);
    }
    for c in raw[i..].chars() {
        if !js_ws(c) {
            break;
        }
        if c == '\n' {
            line_endings += 1;
            if line_endings > 1 {
                return None;
            }
        }
        i += c.len_utf8();
    }
    Some(if raw.as_bytes().get(i) == Some(&b'<') {
        i + 1
    } else {
        i
    })
}

/// `writtenAt`.
fn written_at(raw: &str, at: usize, url: &str) -> bool {
    if url.is_empty() || at > raw.len() || !raw.as_bytes()[at..].starts_with(url.as_bytes()) {
        return false;
    }
    match raw[at + url.len()..].chars().next() {
        None => true,
        Some(c) => js_ws(c) || c == '>' || c == ')',
    }
}

fn label_close(raw: &[u8]) -> Option<usize> {
    let mut i = 1;
    while i < raw.len() && raw[i] != b']' {
        i += if raw[i] == b'\\' { 2 } else { 1 };
    }
    (i < raw.len()).then_some(i)
}

fn definitions_of<'a>(root: &'a Node, source: &str) -> HashMap<&'a str, DefSite> {
    let mut out = HashMap::new();
    fn walk<'a>(node: &'a Node, source: &str, out: &mut HashMap<&'a str, DefSite>) {
        if let Node::Definition(d) = node
            && !out.contains_key(d.identifier.as_str())
        {
            let mut label = d.label.clone().unwrap_or_else(|| d.identifier.clone());
            let mut span = None;
            if let Some(pos) = &d.position {
                let (start, end) = (pos.start.offset, pos.end.offset);
                if let Some(raw) = source.get(start..end) {
                    let rb = raw.as_bytes();
                    let close = label_close(rb);
                    if let (true, Some(close)) = (raw.starts_with('['), close) {
                        label = String::from_utf8_lossy(&rb[1..close]).into_owned();
                    }
                    if let Some(close) = close
                        && rb.get(close + 1) == Some(&b':')
                        && let Some(at) = destination_at(raw, close + 2)
                        && written_at(raw, at, &d.url)
                    {
                        span = Some((start + at, start + at + d.url.len()));
                    }
                }
            }
            out.insert(
                d.identifier.as_str(),
                DefSite {
                    label,
                    line: start_line(node),
                    url: d.url.clone(),
                    span,
                },
            );
        }
        if let Some(children) = node.children() {
            for c in children {
                walk(c, source, out);
            }
        }
    }
    walk(root, source, &mut out);
    out
}

const LABEL_ALONE: &str = r"^\s*(?:(?:[-*+]|\d+[.)])\s+)?(?:\*\*([^*_\n]+?):\*\*|\*\*([^*_\n]+?)\*\*\s*:|__([^*_\n]+?)__\s*:|[^\s:*_][^:\n]*?\s*:)\s*$";

thread_local! {
    static LABEL_ALONE_RE: regress::Regex = crate::fixed_regex(LABEL_ALONE, "");
}

fn is_label_alone(text: &str) -> bool {
    // A label ends with a colon, optionally wrapped: no colon, no label.
    if !text.contains(':') {
        return false;
    }
    LABEL_ALONE_RE.with(|re| re.find(text).is_some())
}

pub fn read_html_node(node: &Node, ctx: Option<(&str, usize)>) -> HtmlRead {
    let Node::Html(h) = node else {
        return HtmlRead::default();
    };
    let first_line = start_line(node);
    let end = h.position.as_ref().map(|p| p.end.offset);
    let ended = match (ctx, end) {
        (Some((source, depth)), Some(end)) => html::ended_by_blank_line_in(end, source, depth),
        _ => false,
    };
    let mut read = html::tokenize_html(&h.value, first_line, ended);
    if let Some((source, _)) = ctx {
        for k in 0..read.unfinished.len() {
            if read.unfinished[k].cause == Cause::SplitTag
                && !finishes_once_joined(node, source, &read.unfinished[k])
            {
                read.unfinished[k].cause = Cause::Unterminated;
            }
        }
    }
    read
}

fn html_node_at(root: &Node, offset: usize) -> Option<&Node> {
    if let Node::Html(h) = root {
        return (h.position.as_ref().map(|p| p.start.offset) == Some(offset)).then_some(root);
    }
    root.children()?
        .iter()
        .find_map(|c| html_node_at(c, offset))
}

fn finishes_once_joined(node: &Node, source: &str, cut: &html::Unfinished) -> bool {
    let Some(pos) = node.position() else {
        return false;
    };
    let (start, end) = (pos.start.offset, pos.end.offset);
    let sb = source.as_bytes();
    let find_nl = |from: usize| {
        sb.get(from..)
            .and_then(|s| s.iter().position(|b| *b == b'\n'))
            .map(|p| p + from)
    };
    let Some(line_end) = find_nl(end) else {
        return false;
    };
    let mut after = line_end + 1;
    while let Some(next) = find_nl(after) {
        let line = &sb[after..next];
        let body = line.strip_suffix(b"\r").unwrap_or(line);
        if !body.iter().all(|b| matches!(b, b' ' | b'\t' | b'>')) {
            break;
        }
        after = next + 1;
    }
    if after == line_end + 1 {
        return false;
    }
    let joined = format!("{}{}", &source[..line_end + 1], &source[after..]);
    let again_root = parse_fresh(&joined);
    let Some(again @ Node::Html(h)) = html_node_at(&again_root, start) else {
        return false;
    };
    let read = html::tokenize_html(&h.value, start_line(again), false);
    read.starts
        .iter()
        .any(|t| t.start == cut.start && t.name == cut.name)
}

fn seen_text(node: &Node, out: &mut String) {
    match node {
        Node::Text(t) => out.push_str(&t.value),
        Node::InlineCode(t) => out.push_str(&t.value),
        _ => {
            if let Some(children) = node.children() {
                for c in children {
                    seen_text(c, out);
                }
            }
        }
    }
}

fn text_spans(node: &Node, out: &mut Vec<(usize, usize)>) {
    if let Node::Text(t) = node {
        if let Some(p) = &t.position {
            out.push((p.start.offset, p.end.offset));
        }
        return;
    }
    if let Some(children) = node.children() {
        for c in children {
            text_spans(c, out);
        }
    }
}

type Path = Vec<Arc<Block>>;

struct Walker<'a> {
    source: &'a str,
    /// The source, shared: a block's text is a piece of it.
    shared: &'a Arc<str>,
    lines: Vec<&'a str>,
    definitions: HashMap<&'a str, DefSite>,
    links: Vec<Link>,
    unread: Vec<Unread>,
    error: Option<String>,
    blocks: Vec<Arc<Block>>,
    unread_labels: Vec<UnreadLabel>,
}

/// A label written where no block starts, or in a form the grammar does not read.
pub struct UnreadLabel {
    pub line: usize,
    pub label: String,
    pub format: bool,
}

const WRAPPED_LABEL: &str = r"^\s*(?:(?:[-*+]|\d+[.)])\s+)?(?:\*\*([^*_\n]+?):\*\*|\*\*([^*_\n]+?)\*\*\s*:|__([^*_\n]+?)__\s*:)";
thread_local! {
    static WRAPPED_LABEL_RE: regress::Regex = crate::fixed_regex(WRAPPED_LABEL, "");
    static STRONG_INSIDE_RE: regress::Regex = crate::fixed_regex(r"^\s*([^:\n]+?)\s*:", "");
}

/// `wrappedLabelOf`
pub fn wrapped_label_of(line: &str) -> Option<String> {
    if !line.contains(':') {
        return None;
    }
    WRAPPED_LABEL_RE.with(|re| {
        let m = re.find(line)?;
        (1..=3)
            .find_map(|g| m.group(g))
            .map(|r| line[r].to_string())
    })
}

pub fn label_alone(text: &str) -> bool {
    is_label_alone(text)
}

/// `strongLabel`
fn strong_label(node: &Node, next: Option<&Node>) -> Option<String> {
    if !matches!(node, Node::Strong(_)) {
        return None;
    }
    let mut text = String::new();
    text_of(node, &mut text);
    if let Some(inside) = STRONG_INSIDE_RE.with(|re| {
        re.find(&text)
            .and_then(|m| m.group(1))
            .map(|r| text[r].to_string())
    }) {
        return Some(inside);
    }
    if let Some(Node::Text(t)) = next
        && t.value.trim_start_matches(js_ws).starts_with(':')
    {
        return Some(js_trim(&text).to_string());
    }
    None
}

impl<'a> Walker<'a> {
    fn block_of(&self, node: &Node) -> Block {
        let first = match node {
            Node::ListItem(item) => item.children.first().unwrap_or(node),
            _ => node,
        };
        let (line, column) = first
            .position()
            .map_or((0, 1), |p| (p.start.line, p.start.column));
        let whole = if line >= 1 {
            self.lines.get(line - 1).copied().unwrap_or("")
        } else {
            ""
        };
        let mut text = whole.get(column.saturating_sub(1)..).unwrap_or("");
        // TASK_BOX: /^\[[ xX]\]\s+/
        let b = text.as_bytes();
        if b.len() > 3 && b[0] == b'[' && matches!(b[1], b' ' | b'x' | b'X') && b[2] == b']' {
            let rest = &text[3..];
            let trimmed = rest.trim_start_matches(js_ws);
            if trimmed.len() < rest.len() {
                text = trimmed;
            }
        }
        // `text` is a slice of a line of the source.
        let at = (text.as_ptr() as usize).wrapping_sub(self.source.as_ptr() as usize);
        Block {
            line,
            text: Piece::range(self.shared, at, text.len()).unwrap_or_else(|| Piece::own(text)),
        }
    }

    fn enter(&mut self, path: &Path, block: Block) -> Path {
        if path.last().is_some_and(|b| b.line == block.line) {
            return path.clone();
        }
        let mut inner = path.clone();
        let block = Arc::new(block);
        self.blocks.push(block.clone());
        inner.push(block);
        inner
    }

    fn html(&mut self, node: &Node, after: &[Node], path: &Path, depth: usize) {
        let Node::Html(h) = node else { return };
        let read = read_html_node(node, Some((self.source, depth)));
        for tag in read.starts.iter().filter(|t| html::is_link_start(t)) {
            let Some(href) = html::attribute_of(tag, "href") else {
                continue;
            };
            let text = if tag.name == "a" {
                match html::element_text(&h.value, tag, &read) {
                    Some(t) => t,
                    None => {
                        let mut text = String::new();
                        for next in after {
                            if matches!(next, Node::Html(_))
                                && read_html_node(next, None)
                                    .ends
                                    .iter()
                                    .any(|e| e.name == "a")
                            {
                                break;
                            }
                            seen_text(next, &mut text);
                        }
                        text
                    }
                }
            } else {
                String::new()
            };
            self.links.push(Link {
                url: href.value.clone(),
                text: html::collapse_ws(&text),
                line: href.line,
                external: is_external(&href.value),
                span: None,
                definition: None,
                block_path: path.clone(),
                section_path: no_path(),
                only_where: None,
                shadowed_at: None,
            });
        }
        for u in &read.unfinished {
            if u.name == "a" || u.name == "area" {
                self.unread.push(Unread {
                    line: u.line,
                    cause: u.cause,
                    attributes: None,
                    block_path: path.clone(),
                    section_path: no_path(),
                });
            }
        }
    }

    fn inline(&mut self, node: &Node, path: &Path, depth: usize) {
        // No `<` in the container's source: no tag start to classify.
        let Some(pos) = node.position() else { return };
        let (from, end) = (pos.start.offset, pos.end.offset);
        if !self
            .source
            .as_bytes()
            .get(from..end)
            .is_some_and(|s| s.contains(&b'<'))
        {
            return;
        }
        let mut spans = Vec::new();
        text_spans(node, &mut spans);
        for (kind, line) in
            html::inline_tag_starts(&spans, from, end, pos.start.line, self.source, depth)
        {
            match kind {
                InlineKind::UnquotedSlash(_, attributes) => self.unread.push(Unread {
                    line,
                    cause: Cause::UnquotedSlash,
                    attributes: Some(attributes),
                    block_path: path.clone(),
                    section_path: no_path(),
                }),
                InlineKind::RefusedTag(_) => self.unread.push(Unread {
                    line,
                    cause: Cause::RefusedTag,
                    attributes: None,
                    block_path: path.clone(),
                    section_path: no_path(),
                }),
                InlineKind::NotATag | InlineKind::NoHref(_) => {}
            }
        }
    }

    fn visit_children(&mut self, children: &'a [Node], path: &Path, depth: usize) {
        let mut i = 0;
        while i < children.len() {
            let child = &children[i];
            if matches!(child, Node::Html(_)) {
                self.html(child, &children[i + 1..], path, depth);
                i += 1;
                continue;
            }
            if matches!(child, Node::Paragraph(_))
                && matches!(children.get(i + 1), Some(Node::List(_)))
            {
                let label = self.block_of(child);
                if is_label_alone(&label.text) {
                    let inner = self.enter(path, label);
                    self.visit(child, &inner, depth);
                    while matches!(children.get(i + 1), Some(Node::List(_))) {
                        self.visit(&children[i + 1], &inner, depth);
                        i += 1;
                    }
                    i += 1;
                    continue;
                }
            }
            if let Some(label) = strong_label(child, children.get(i + 1)) {
                let (line, column) = child
                    .position()
                    .map_or((0, 1), |p| (p.start.line, p.start.column));
                let whole = if line >= 1 {
                    self.lines.get(line - 1).copied().unwrap_or("")
                } else {
                    ""
                };
                let rest = whole.get(column.saturating_sub(1)..).unwrap_or("");
                let at_start = path.last().is_some_and(|block| {
                    let cut = isize_of(block.text.len()) - isize_of(rest.len());
                    let cut = usize_of(if cut < 0 {
                        (isize_of(block.text.len()) + cut).max(0)
                    } else {
                        cut
                    });
                    block.line == line
                        && block
                            .text
                            .get(..cut)
                            .is_some_and(|lead| lead.bytes().all(|b| b == b'*' || b == b'_'))
                });
                if !at_start {
                    self.unread_labels.push(UnreadLabel {
                        line,
                        label,
                        format: false,
                    });
                } else if path
                    .last()
                    .and_then(|b| wrapped_label_of(&b.text))
                    .as_deref()
                    != Some(label.as_str())
                {
                    self.unread_labels.push(UnreadLabel {
                        line,
                        label,
                        format: true,
                    });
                }
            }
            self.visit(child, path, depth);
            i += 1;
        }
    }

    fn visit(&mut self, node: &'a Node, path: &Path, depth: usize) {
        match node {
            Node::Heading(h) => {
                let empty = Vec::new();
                self.inline(node, &empty, depth);
                self.visit_children(&h.children, &empty, depth);
                return;
            }
            Node::ListItem(_) | Node::Paragraph(_) => {
                let block = self.block_of(node);
                let inner = self.enter(path, block);
                if matches!(node, Node::Paragraph(_)) {
                    self.inline(node, &inner, depth);
                }
                if let Some(children) = node.children() {
                    self.visit_children(children, &inner, depth);
                }
                return;
            }
            Node::TableCell(_) => self.inline(node, path, depth),
            Node::LinkReference(r) => match self.definitions.get(r.identifier.as_str()) {
                None => {
                    self.error.get_or_insert_with(|| {
                        format!(
                            "reference [{}] has no definition",
                            r.label.as_deref().unwrap_or(&r.identifier)
                        )
                    });
                }
                Some(site) => {
                    let mut text = String::new();
                    text_of(node, &mut text);
                    self.links.push(Link {
                        url: site.url.clone(),
                        text,
                        line: start_line(node),
                        external: is_external(&site.url),
                        span: site.span,
                        definition: Some((site.label.clone(), site.line)),
                        block_path: path.clone(),
                        section_path: no_path(),
                        only_where: None,
                        shadowed_at: None,
                    });
                }
            },
            Node::Link(l) => {
                let mut span = None;
                if let Some(pos) = &l.position {
                    let (start, end) = (pos.start.offset, pos.end.offset);
                    if let Some(raw) = self.source.get(start..end) {
                        let text_end = l
                            .children
                            .last()
                            .and_then(|c| c.position())
                            .map_or(start + 1, |p| p.end.offset)
                            .saturating_sub(start);
                        if raw
                            .as_bytes()
                            .get(text_end..)
                            .is_some_and(|r| r.starts_with(b"]("))
                            && let Some(at) = destination_at(raw, text_end + 2)
                            && written_at(raw, at, &l.url)
                        {
                            span = Some((start + at, start + at + l.url.len()));
                        }
                    }
                }
                let mut text = String::new();
                text_of(node, &mut text);
                self.links.push(Link {
                    url: l.url.clone(),
                    text,
                    line: start_line(node),
                    external: is_external(&l.url),
                    span,
                    definition: None,
                    block_path: path.clone(),
                    section_path: no_path(),
                    only_where: None,
                    shadowed_at: None,
                });
            }
            _ => {}
        }
        if let Some(children) = node.children() {
            let depth = if matches!(node, Node::Blockquote(_)) {
                depth + 1
            } else {
                depth
            };
            self.visit_children(children, path, depth);
        }
    }
}

pub struct Collected {
    pub links: Vec<Link>,
    pub unread: Vec<Unread>,
    pub error: Option<String>,
    pub blocks: Vec<Arc<Block>>,
    pub unread_labels: Vec<UnreadLabel>,
}

/// The path of a link not yet placed in its sections.
fn no_path() -> SectionPath {
    Arc::from([])
}

/// `collectLinkBlocks`: the links and the unread HTML links of one tree.
pub fn collect(root: &Node, shared: &Arc<str>) -> Collected {
    let source: &str = shared;
    let mut w = Walker {
        source,
        shared,
        lines: source.split('\n').collect(),
        definitions: definitions_of(root, source),
        links: Vec::new(),
        unread: Vec::new(),
        error: None,
        blocks: Vec::new(),
        unread_labels: Vec::new(),
    };
    if let Some(children) = root.children() {
        w.visit_children(children, &Vec::new(), 0);
    }
    Collected {
        links: w.links,
        unread: w.unread,
        error: w.error,
        blocks: w.blocks,
        unread_labels: w.unread_labels,
    }
}

pub struct DocLinks {
    pub links: Vec<Link>,
    pub unread: Vec<Unread>,
    pub one_reading: Vec<Link>,
    pub error: Option<String>,
    pub blocks: Vec<Arc<Block>>,
    pub unread_labels: Vec<UnreadLabel>,
    /// The unread links of the picked reading alone, as the declaration scan reads them.
    pub picked_unread_paths: Vec<Vec<Arc<Block>>>,
}

/// `linksOf`, `unreadLinksOf` and `oneReadingLinksOf` for one document.
pub fn links_of(doc: &Doc) -> DocLinks {
    let root = doc.root();
    let picked = collect(&root, &doc.text);
    let mut last_path = None;
    let mut error = picked.error;
    let mut links = picked.links;
    let mut unread = picked.unread;
    let (blocks, unread_labels) = (picked.blocks, picked.unread_labels);
    let picked_unread_paths: Vec<Vec<Arc<Block>>> =
        unread.iter().map(|u| u.block_path.clone()).collect();
    let mut one_reading = Vec::new();
    if let Some(other) = doc.other() {
        let other = &*other;
        let theirs = collect(other, &doc.text);
        error = error.or(theirs.error);
        let seen: HashSet<(usize, &str)> = links.iter().map(|l| (l.line, l.url.as_str())).collect();
        let picked_is_fm = matches!(first_child(&root), Some(Node::Yaml(_)));
        let fm = if picked_is_fm {
            first_child(&root)
        } else {
            first_child(other)
        };
        let block_end = match fm {
            Some(Node::Yaml(y)) => y.position.as_ref().map_or(0, |p| p.end.line),
            _ => 0,
        };
        let only_where = if picked_is_fm {
            "markdown"
        } else {
            "front-matter"
        };
        for l in theirs.links {
            if l.external || seen.contains(&(l.line, l.url.as_str())) {
                continue;
            }
            let mut l = l;
            l.only_where = Some(only_where);
            if only_where == "front-matter"
                && let Some((label, _)) = &l.definition
            {
                let label = label.to_lowercase();
                l.shadowed_at = links
                    .iter()
                    .find(|p| {
                        p.line == l.line
                            && p.definition.as_ref().is_some_and(|(pl, pline)| {
                                pl.to_lowercase() == label && *pline <= block_end
                            })
                    })
                    .and_then(|p| p.definition.as_ref().map(|d| d.1));
            }
            l.section_path = doc.section_path_shared(l.line, &mut last_path);
            one_reading.push(l);
        }
        let seen_unread: HashSet<(usize, Cause)> =
            unread.iter().map(|u| (u.line, u.cause)).collect();
        unread.extend(
            theirs
                .unread
                .into_iter()
                .filter(|u| !seen_unread.contains(&(u.line, u.cause))),
        );
    }
    for l in &mut links {
        l.section_path = doc.section_path_shared(l.line, &mut last_path);
    }
    for u in &mut unread {
        u.section_path = doc.section_path_shared(u.line, &mut last_path);
    }
    DocLinks {
        links,
        unread,
        one_reading,
        error,
        blocks,
        unread_labels,
        picked_unread_paths,
    }
}

#[cfg(test)]
mod tests {
    use super::{Node, Units, parse_with};

    /// In a document that opens with a byte order mark, a link's position names the link in the text
    /// eess-md read, mark included, so a slice of it is the link (finding 6096; stock 8595143's is one
    /// character early, eess bug 0669, and a link fix there finds no link to rewrite).
    #[test]
    fn a_byte_order_mark_keeps_its_place_in_every_offset() {
        fn walk<'t>(node: &Node, text: &'t str, into: &mut Vec<&'t str>) {
            if let (Node::Link(_), Some(p)) = (node, node.position()) {
                into.push(&text[p.start.offset..p.end.offset]);
            }
            for child in node.children().into_iter().flatten() {
                walk(child, text, into);
            }
        }
        let text = "\u{feff}See [a](b.md) and [c](d.md).\n";
        let mut slices = Vec::new();
        walk(&parse_with(text, false), text, &mut slices);
        assert_eq!(slices, ["[a](b.md)", "[c](d.md)"]);
    }

    /// The map of every byte that [`Units`] replaces.
    fn every_byte(text: &str) -> Vec<u32> {
        let mut map = vec![0u32; text.len() + 1];
        let mut u = 0u32;
        for (i, c) in text.char_indices() {
            for k in 0..c.len_utf8() {
                map[i + k] = u;
            }
            u += c.len_utf16() as u32;
        }
        map[text.len()] = u;
        map
    }

    #[test]
    fn units_are_the_map_of_every_byte() {
        for text in [
            "",
            "plain ascii",
            "é",
            "a→b — c 😀 d",
            "😀😀x",
            "\u{feff}---\ntitle: ünïcode\n---\n# Hé\n",
            "日本語のテキスト and ascii",
        ] {
            let map = every_byte(text);
            let units = Units::of(text);
            for byte in 0..text.len() + 3 {
                assert_eq!(
                    units.unit(byte, text.len()),
                    map[byte.min(map.len() - 1)] as usize,
                    "{text:?} at {byte}"
                );
            }
        }
    }
}

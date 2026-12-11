//! Port of eess-md's `model/html-attributes.ts`: the reader of HTML tags and attributes.
//! Indexes are bytes; every delimiter the grammar reads is ASCII, so the reading is the same.
use crate::num::isize_of;
use crate::tables::ENTITIES;

pub fn js_ws(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// JavaScript's `s.trim()`.
pub fn js_trim(s: &str) -> &str {
    s.trim_matches(js_ws)
}

/// `s.replace(/\s+/g, ' ').trim()`.
pub fn collapse_ws(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_ws = false;
    for c in s.chars() {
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
    js_trim(&out).to_string()
}

/// Lower-case one UTF-16 unit at a time, as `value[i].toLowerCase()` does.
fn lower_units(s: &str, out: &mut String) {
    for c in s.chars() {
        if (c as u32) > 0xffff {
            out.push(c);
        } else {
            out.extend(c.to_lowercase());
        }
    }
}

#[derive(Debug, Clone)]
pub struct Attr {
    pub name: String,
    pub value: String,
    /// The quote it was written in (`"` or `'`), if any.
    pub quote: Option<char>,
    pub line: usize,
}

#[derive(Debug, Clone)]
pub struct StartTag {
    pub name: String,
    pub attributes: Vec<Attr>,
    /// 1-based line of the tag's `<`.
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone)]
pub struct EndTag {
    pub name: String,
    pub line: usize,
    pub start: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Cause {
    SplitTag,
    Unterminated,
    UnquotedSlash,
    RefusedTag,
}

impl Cause {
    pub fn name(self) -> &'static str {
        match self {
            Cause::SplitTag => "split-tag",
            Cause::Unterminated => "unterminated",
            Cause::UnquotedSlash => "unquoted-slash",
            Cause::RefusedTag => "refused-tag",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Unfinished {
    pub name: String,
    pub line: usize,
    pub start: usize,
    pub cause: Cause,
}

#[derive(Debug, Default)]
pub struct HtmlRead {
    pub starts: Vec<StartTag>,
    pub ends: Vec<EndTag>,
    pub unfinished: Vec<Unfinished>,
    /// Unfinished tags inside a GFM tagfilter element whose end tag the node holds: not reported.
    pub silenced: Vec<Unfinished>,
}

const TAGFILTER: [&str; 9] = [
    "title",
    "textarea",
    "style",
    "xmp",
    "iframe",
    "noembed",
    "noframes",
    "script",
    "plaintext",
];

fn is_space(b: Option<u8>) -> bool {
    matches!(b, Some(b' ' | b'\t' | b'\n' | b'\r' | 0x0c))
}
fn is_md_space(b: Option<u8>) -> bool {
    matches!(b, Some(b' ' | b'\t' | b'\n' | b'\r'))
}
fn is_alpha(b: Option<u8>) -> bool {
    matches!(b, Some(c) if c.is_ascii_alphabetic())
}

fn find(hay: &[u8], needle: u8, from: usize) -> Option<usize> {
    if from >= hay.len() {
        return None;
    }
    hay[from..]
        .iter()
        .position(|b| *b == needle)
        .map(|p| p + from)
}

fn named(name: &str) -> Option<&'static str> {
    ENTITIES
        .binary_search_by(|(n, _)| n.as_bytes().cmp(name.as_bytes()))
        .ok()
        .map(|i| ENTITIES[i].1)
}

/// A character reference at `at` (an `&`), with its `;`: the decoded text and its length.
fn reference_at(text: &str, at: usize) -> Option<(String, usize)> {
    let b = text.as_bytes();
    let mut i = at + 1;
    if b.get(i) == Some(&b'#') {
        i += 1;
        let (radix, max) = if matches!(b.get(i), Some(b'x' | b'X')) {
            i += 1;
            (16, 6)
        } else {
            (10, 7)
        };
        let s = i;
        while i < b.len() && i - s < max && (b[i] as char).is_digit(radix) {
            i += 1;
        }
        if i == s || b.get(i) != Some(&b';') {
            return None;
        }
        let code = u32::from_str_radix(&text[s..i], radix).unwrap_or(0);
        let safe = if code == 0 || code > 0x10ffff || (0xd800..=0xdfff).contains(&code) {
            0xfffd
        } else {
            code
        };
        return Some((
            char::from_u32(safe).unwrap_or('\u{fffd}').to_string(),
            i + 1 - at,
        ));
    }
    if !is_alpha(b.get(i).copied()) {
        return None;
    }
    let s = i;
    i += 1;
    while i < b.len() && i - s < 32 && b[i].is_ascii_alphanumeric() {
        i += 1;
    }
    if i - s < 2 || b.get(i) != Some(&b';') {
        return None;
    }
    named(&text[s..i]).map(|d| (d.to_string(), i + 1 - at))
}

pub fn decode_references(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let b = text.as_bytes();
    let mut i = 0;
    let mut last = 0;
    while i < b.len() {
        if b[i] == b'&'
            && let Some((decoded, len)) = reference_at(text, i)
        {
            out.push_str(&text[last..i]);
            out.push_str(&decoded);
            i += len;
            last = i;
            continue;
        }
        i += 1;
    }
    out.push_str(&text[last..]);
    out
}

/// Where a comment or bogus comment starting at `at` ends (exclusive).
pub fn comment_end(t: &[u8], at: usize) -> Option<usize> {
    if t.get(at) != Some(&b'<') {
        return None;
    }
    let rest = &t[at..];
    if rest.starts_with(b"<!--") {
        if rest.starts_with(b"<!-->") {
            return Some(at + 5);
        }
        if rest.starts_with(b"<!--->") {
            return Some(at + 6);
        }
        let mut k = at + 4;
        while k < t.len() {
            if t[k..].starts_with(b"-->") {
                return Some(k + 3);
            }
            if t[k..].starts_with(b"--!>") {
                return Some(k + 4);
            }
            k += 1;
        }
        return Some(t.len());
    }
    let next = t.get(at + 1).copied()?;
    let bogus = next == b'!' || next == b'?' || (next == b'/' && !is_alpha(t.get(at + 2).copied()));
    if !bogus {
        return None;
    }
    Some(find(t, b'>', at + 2).map_or(t.len(), |c| c + 1))
}

fn holds_end_tag(text: &str, name: &str) -> bool {
    let lower = text.to_lowercase();
    let needle = format!("</{name}");
    let lb = lower.as_bytes();
    let mut from = 0;
    while let Some(p) = lower[from..].find(&needle) {
        let k = from + p;
        match lb.get(k + needle.len()).copied() {
            None => return true,
            Some(c) if is_space(Some(c)) || c == b'/' || c == b'>' => return true,
            _ => {}
        }
        from = k + 1;
        while from < lower.len() && !lower.is_char_boundary(from) {
            from += 1;
        }
    }
    false
}

/// A place in an `html` node's value: the byte at `i`, on line `line`.
struct Cursor<'a> {
    v: &'a [u8],
    i: usize,
    line: usize,
}

impl Cursor<'_> {
    /// One byte on, counting the line a `\n` ends.
    fn step(&mut self) {
        if self.v[self.i] == b'\n' {
            self.line += 1;
        }
        self.i += 1;
    }
    /// On while there is a byte and `f` holds for it.
    fn step_while(&mut self, f: impl Fn(u8) -> bool) {
        while self.i < self.v.len() && f(self.v[self.i]) {
            self.step();
        }
    }
    /// On to `to`.
    fn step_to(&mut self, to: usize) {
        while self.i < to {
            self.step();
        }
    }
    fn peek(&self) -> Option<u8> {
        self.v.get(self.i).copied()
    }
}

/// What reading one attribute found: the attribute, or a quoted value that never closes (what
/// follows its quote, to the end of the node).
enum AttrRead<'a> {
    Attr {
        name: String,
        raw: &'a str,
        quote: Option<char>,
        line: usize,
    },
    Unclosed(&'a str),
}

/// One attribute of a tag, from its name through its value, if it has one.
fn read_attribute<'a>(cur: &mut Cursor, value: &'a str) -> AttrRead<'a> {
    let n = cur.v.len();
    let line = cur.line;
    let s = cur.i;
    if cur.peek() == Some(b'=') {
        cur.step();
    }
    cur.step_while(|c| !is_space(Some(c)) && c != b'/' && c != b'>' && c != b'=');
    let mut name = String::new();
    lower_units(&value[s..cur.i], &mut name);
    let mut raw: &str = "";
    let mut quote: Option<char> = None;
    let before = (cur.i, cur.line);
    cur.step_while(|c| is_space(Some(c)));
    if cur.peek() == Some(b'=') {
        cur.step();
        cur.step_while(|c| is_space(Some(c)));
        let q = cur.peek();
        if q == Some(b'"') || q == Some(b'\'') {
            quote = q.map(char::from);
            cur.step();
            match find(cur.v, q.unwrap_or(b'"'), cur.i) {
                None => {
                    let rest = &value[cur.i.min(n)..];
                    cur.step_to(n);
                    return AttrRead::Unclosed(rest);
                }
                Some(close) => {
                    raw = &value[cur.i..close];
                    cur.step_to(close + 1);
                }
            }
        } else {
            let s = cur.i;
            cur.step_while(|c| !is_space(Some(c)) && c != b'>');
            raw = &value[s..cur.i];
        }
    } else {
        cur.i = before.0;
        cur.line = before.1;
    }
    AttrRead::Attr {
        name,
        raw,
        quote,
        line,
    }
}

/// A tag's attributes up to its `>` (the first of each name kept): them, whether the `>` came,
/// and, when a quoted value never closed, whether what follows its quote holds a `>`.
fn read_attributes(cur: &mut Cursor, value: &str) -> (Vec<Attr>, bool, Option<bool>) {
    let n = cur.v.len();
    let mut attributes: Vec<Attr> = Vec::new();
    while cur.i < n {
        cur.step_while(|c| is_space(Some(c)));
        let Some(c) = cur.peek() else { break };
        if c == b'>' {
            cur.step();
            return (attributes, true, None);
        }
        if c == b'/' {
            cur.step();
            continue;
        }
        match read_attribute(cur, value) {
            AttrRead::Unclosed(rest) => return (attributes, false, Some(rest.contains('>'))),
            AttrRead::Attr {
                name,
                raw,
                quote,
                line,
            } => {
                if !attributes.iter().any(|a| a.name == name) {
                    attributes.push(Attr {
                        name,
                        value: decode_references(raw),
                        quote,
                        line,
                    });
                }
            }
        }
    }
    (attributes, false, None)
}

/// Tokenize the value of one `html` node.
pub fn tokenize_html(value: &str, first_line: usize, ended_by_blank_line: bool) -> HtmlRead {
    let v = value.as_bytes();
    let n = v.len();
    let mut read = HtmlRead::default();
    let mut open: Vec<(String, bool)> = Vec::new();
    let mut cur = Cursor {
        v,
        i: 0,
        line: first_line,
    };
    while cur.i < n {
        if v[cur.i] != b'<' {
            cur.step();
            continue;
        }
        if let Some(cut) = comment_end(v, cur.i) {
            cur.step_to(cut);
            continue;
        }
        let is_end = v.get(cur.i + 1) == Some(&b'/');
        let name_at = if is_end { cur.i + 2 } else { cur.i + 1 };
        if !is_alpha(v.get(name_at).copied()) {
            cur.step();
            continue;
        }
        let (tag_line, tag_start) = (cur.line, cur.i);
        cur.step_to(name_at);
        let s = cur.i;
        cur.step_while(|c| !is_space(Some(c)) && c != b'/' && c != b'>');
        let mut name = String::new();
        lower_units(&value[s..cur.i], &mut name);
        let (attributes, finished, in_quote) = read_attributes(&mut cur, value);
        if finished && is_end {
            if let Some(at) = open.iter().rposition(|o| o.0 == name) {
                open.truncate(at);
            }
            read.ends.push(EndTag {
                name,
                line: tag_line,
                start: tag_start,
            });
            continue;
        }
        if finished {
            if TAGFILTER.contains(&name.as_str()) {
                let closes = holds_end_tag(&value[cur.i..], &name);
                open.push((name.clone(), closes));
            }
            read.starts.push(StartTag {
                name,
                attributes,
                line: tag_line,
                start: tag_start,
                end: cur.i,
            });
            continue;
        }
        if is_end {
            continue;
        }
        let inside = open.iter().any(|o| o.1);
        let could_close = in_quote != Some(true);
        let cause = if ended_by_blank_line && could_close {
            Cause::SplitTag
        } else {
            Cause::Unterminated
        };
        let tag = Unfinished {
            name,
            line: tag_line,
            start: tag_start,
            cause,
        };
        if inside {
            read.silenced.push(tag);
        } else {
            read.unfinished.push(tag);
        }
    }
    read
}

/// Whether a blank line, and not a container or the end of the document, ended the node.
pub fn ended_by_blank_line_in(end: usize, source: &str, depth: usize) -> bool {
    let s = source.as_bytes();
    let at = |k: usize| s.get(k).copied();
    let mut k = end;
    if at(k) == Some(b'\r') {
        k += 1;
    }
    if at(k) != Some(b'\n') {
        return false;
    }
    k += 1;
    for _ in 0..depth {
        while matches!(at(k), Some(b' ' | b'\t')) {
            k += 1;
        }
        if at(k) != Some(b'>') {
            break;
        }
        k += 1;
    }
    while matches!(at(k), Some(b' ' | b'\t')) {
        k += 1;
    }
    if at(k) == Some(b'\r') {
        k += 1;
    }
    at(k) == Some(b'\n')
}

/// A tag's attribute by name, in any letter case (`attributeOf`).
pub fn attribute_of<'a>(tag: &'a StartTag, name: &str) -> Option<&'a Attr> {
    if name.chars().any(char::is_uppercase) {
        let mut want = String::new();
        lower_units(name, &mut want);
        return tag.attributes.iter().find(|a| a.name == want);
    }
    tag.attributes.iter().find(|a| a.name == name)
}

/// Whether `tag` opens an HTML link: an `<a>` or an `<area>` with an `href` (`isLinkStart`).
pub fn is_link_start(tag: &StartTag) -> bool {
    (tag.name == "a" || tag.name == "area") && attribute_of(tag, "href").is_some()
}

/// The text a reader sees inside an element whose end tag the same node holds.
pub fn element_text(value: &str, tag: &StartTag, read: &HtmlRead) -> Option<String> {
    let close = read
        .ends
        .iter()
        .find(|e| e.name == tag.name && e.start >= tag.end)?;
    let inner = &value[tag.end..close.start];
    let b = inner.as_bytes();
    let mut text: Vec<u8> = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if let Some(cut) = comment_end(b, i) {
            i = cut;
            continue;
        }
        if b[i] == b'<' && (is_alpha(b.get(i + 1).copied()) || b.get(i + 1) == Some(&b'/')) {
            i = find(b, b'>', i).map_or(b.len(), |g| g + 1);
            continue;
        }
        text.push(b[i]);
        i += 1;
    }
    let text = String::from_utf8_lossy(&text);
    Some(collapse_ws(&decode_references(&text)))
}

/// How a tag start in a paragraph, heading or table cell reads; each but `NotATag` with the tag's name.
pub enum InlineKind {
    NotATag,
    NoHref(String),
    UnquotedSlash(String, Vec<String>),
    RefusedTag(String),
}

/// An attribute as CommonMark's open tag reads it: whether its raw value holds a `/`, and whether
/// it was quoted.
pub struct InlineAttr {
    pub name: String,
    pub raw_has_slash: bool,
    pub quoted: bool,
}

/// What a tag the parser refused is, by its attributes (`inlineKind`): no `href`, an unquoted value
/// holding `/` (each such attribute named), or a refusal no other row explains.
pub fn inline_kind(attributes: &[InlineAttr], name: String) -> InlineKind {
    if !attributes.iter().any(|a| a.name == "href") {
        return InlineKind::NoHref(name);
    }
    let slashed: Vec<String> = attributes
        .iter()
        .filter(|a| !a.quoted && a.raw_has_slash)
        .map(|a| a.name.clone())
        .collect();
    if slashed.is_empty() {
        InlineKind::RefusedTag(name)
    } else {
        InlineKind::UnquotedSlash(name, slashed)
    }
}

/// CommonMark's open tag (§6.6) at `at`, a `<`: its attributes and the index after its `>`.
fn open_tag_at(text: &str, at: Option<usize>) -> Option<(String, Vec<InlineAttr>, usize)> {
    let t = text.as_bytes();
    let at = at?;
    if t.get(at) != Some(&b'<') {
        return None;
    }
    let mut i = at + 1;
    if !is_alpha(t.get(i).copied()) {
        return None;
    }
    while i < t.len() && (t[i].is_ascii_alphanumeric() || t[i] == b'-') {
        i += 1;
    }
    let name = text[at + 1..i].to_ascii_lowercase();
    let mut attributes = Vec::new();
    loop {
        let s = i;
        while i < t.len() && is_md_space(Some(t[i])) {
            i += 1;
        }
        let gap = i - s;
        let c = t.get(i).copied();
        if c == Some(b'>') {
            return Some((name, attributes, i + 1));
        }
        if c == Some(b'/') && t.get(i + 1) == Some(&b'>') {
            return Some((name, attributes, i + 2));
        }
        if gap == 0 {
            return None;
        }
        let ns = i;
        if !matches!(c, Some(x) if x.is_ascii_alphabetic() || x == b'_' || x == b':') {
            return None;
        }
        i += 1;
        while i < t.len()
            && (t[i].is_ascii_alphanumeric() || matches!(t[i], b'_' | b'.' | b':' | b'-'))
        {
            i += 1;
        }
        let attr = text[ns..i].to_ascii_lowercase();
        let after_name = i;
        while i < t.len() && is_md_space(Some(t[i])) {
            i += 1;
        }
        if t.get(i) != Some(&b'=') {
            i = after_name;
            attributes.push(InlineAttr {
                name: attr,
                raw_has_slash: false,
                quoted: false,
            });
            continue;
        }
        i += 1;
        while i < t.len() && is_md_space(Some(t[i])) {
            i += 1;
        }
        let q = t.get(i).copied();
        if q == Some(b'"') || q == Some(b'\'') {
            let close = find(t, q.unwrap_or(b'"'), i + 1)?;
            attributes.push(InlineAttr {
                name: attr,
                raw_has_slash: t[i + 1..close].contains(&b'/'),
                quoted: true,
            });
            i = close + 1;
            continue;
        }
        let vs = i;
        for c in text[i..].chars() {
            if matches!(c, '"' | '\'' | '=' | '<' | '>' | '`') || js_ws(c) {
                break;
            }
            i += c.len_utf8();
        }
        if i == vs {
            return None;
        }
        attributes.push(InlineAttr {
            name: attr,
            raw_has_slash: t[vs..i].contains(&b'/'),
            quoted: false,
        });
    }
}

/// The container's source with each line's container prefix stepped over.
fn container_text(source: &[u8], from: usize, to: usize, depth: usize) -> (String, Vec<isize>) {
    let mut text: Vec<u8> = Vec::with_capacity(to.saturating_sub(from));
    let mut at = vec![-1isize; to.saturating_sub(from)];
    let mut i = from;
    let get = |k: usize| source.get(k).copied();
    while i < to {
        let c = source[i];
        at[i - from] = isize_of(text.len());
        text.push(c);
        i += 1;
        if c != b'\n' {
            continue;
        }
        for _ in 0..depth {
            while i < to && matches!(get(i), Some(b' ' | b'\t')) {
                i += 1;
            }
            if get(i) != Some(b'>') {
                break;
            }
            i += 1;
            if matches!(get(i), Some(b' ' | b'\t')) {
                i += 1;
            }
        }
        while i < to && matches!(get(i), Some(b' ' | b'\t')) {
            i += 1;
        }
    }
    (String::from_utf8_lossy(&text).into_owned(), at)
}

/// Whether `source` at `at` (a `<`) opens `<a` or `<area`, then whitespace, `/`, `>` or the end.
fn tag_start_at(source: &str, at: usize) -> bool {
    let b = source.as_bytes();
    let after = |k: usize| -> bool {
        if k >= b.len() {
            return true;
        }
        match source[k..].chars().next() {
            Some(c) => js_ws(c) || c == '/' || c == '>',
            None => true,
        }
    };
    if !matches!(b.get(at + 1), Some(b'a' | b'A')) {
        return false;
    }
    if after(at + 2) {
        return true;
    }
    b.len() >= at + 5 && b[at + 1..at + 5].eq_ignore_ascii_case(b"area") && after(at + 5)
}

/// Every tag start in an inline container that the parser left as text, classified.
/// `spans` are the source spans of the container's `text` nodes.
pub fn inline_tag_starts(
    spans: &[(usize, usize)],
    from: usize,
    end: usize,
    first_line: usize,
    source: &str,
    depth: usize,
) -> Vec<(InlineKind, usize)> {
    let sb = source.as_bytes();
    let mut built: Option<(String, Vec<isize>)> = None;
    let mut out = Vec::new();
    let mut counted = from;
    let mut line = first_line;
    let mut consumed: isize = -1;
    for &(s, e) in spans {
        let mut next = find(sb, b'<', s);
        while let Some(at) = next {
            if at >= e {
                break;
            }
            next = find(sb, b'<', at + 1);
            if !tag_start_at(source, at) {
                continue;
            }
            let mut slashes = 0;
            while at > slashes && sb[at - 1 - slashes] == b'\\' {
                slashes += 1;
            }
            if slashes % 2 == 1 {
                continue;
            }
            while counted < at {
                if sb[counted] == b'\n' {
                    line += 1;
                }
                counted += 1;
            }
            let (text, map) = built.get_or_insert_with(|| container_text(sb, from, end, depth));
            let index = if at >= from {
                map.get(at - from).copied().unwrap_or(-1)
            } else {
                -1
            };
            if index < consumed {
                continue;
            }
            let tag = open_tag_at(text, usize::try_from(index).ok());
            let Some((name, attributes, tag_end)) = tag else {
                out.push((InlineKind::NotATag, line));
                continue;
            };
            consumed = isize_of(tag_end);
            out.push((inline_kind(&attributes, name), line));
        }
    }
    out
}

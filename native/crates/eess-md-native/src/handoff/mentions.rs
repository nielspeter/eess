//! eess-md's `phrasingOf` and `findMentions`: the running text of a document as segments, and
//! every match of a pattern in it, with the line, the link and the place in the source.
//! Text is held as UTF-16 units, as the code this follows indexes it.
use crate::num::{i64_of, isize_of, u32_of, usize_of};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use super::html;
use super::tree::{At, MdNode};

type Text = Vec<u16>;

fn text_of(value: Option<&str>) -> Text {
    value.unwrap_or_default().encode_utf16().collect()
}
fn string(text: &[u16]) -> String {
    String::from_utf16_lossy(text)
}
fn line_of<N: MdNode>(node: &N) -> u32 {
    u32_of(node.line())
}
fn js_trim(text: &[u16]) -> &[u16] {
    let start = text
        .iter()
        .position(|c| !html::js_space(*c))
        .unwrap_or(text.len());
    let end = text
        .iter()
        .rposition(|c| !html::js_space(*c))
        .map_or(start, |i| i + 1);
    &text[start..end]
}

pub struct Link {
    url: Text,
    text: Text,
}

struct Segment {
    text: Text,
    line: u32,
    in_code: bool,
    link: Option<Arc<Link>>,
    title: bool,
    /// Where a text node's value starts in the source: where each of its units sits is read from
    /// there when a match needs it ([`source_offsets`]), not kept for every unit.
    start: Option<usize>,
}

struct Unread {
    text: Text,
    /// The text with inline code in its backticks, where that differs (`delimited`).
    delimited: Option<Text>,
    line: u32,
    cause: &'static str,
}

fn delimited_of(text: &Text, delimited: Text) -> Option<Text> {
    (delimited != *text).then_some(delimited)
}

/// `nodeText`: what a node reads as, with inline code in its backticks.
fn node_text<N: MdNode>(node: &N, out: &mut Text) {
    if node.kind() == "inlineCode" {
        out.push(u16::from(b'`'));
        out.extend(text_of(node.value()));
        out.push(u16::from(b'`'));
    } else if node.value().is_some() {
        out.extend(text_of(node.value()));
    } else {
        for child in node.kids() {
            node_text(child, out);
        }
    }
}
fn visible_text<N: MdNode>(node: &N, out: &mut Text) {
    match node.kind() {
        "text" | "inlineCode" => out.extend(text_of(node.value())),
        _ => {
            for child in node.kids() {
                visible_text(child, out);
            }
        }
    }
}

/// `visibleTextOf(node, true)`: inline code in its backticks.
fn visible_text_delimited<N: MdNode>(node: &N, out: &mut Text) {
    match node.kind() {
        "text" => out.extend(text_of(node.value())),
        "inlineCode" => {
            out.push(u16::from(b'`'));
            out.extend(text_of(node.value()));
            out.push(u16::from(b'`'));
        }
        _ => {
            for child in node.kids() {
                visible_text_delimited(child, out);
            }
        }
    }
}

/// For each unit of a text node's value, where it sits in the source, or -1.
fn source_offsets(value: &[u16], source: &[u16], from: usize) -> Vec<i64> {
    let mut out: Vec<i64> = Vec::with_capacity(value.len());
    let mut s = from;
    let mut after_break = false;
    let mut i = 0;
    while i < value.len() {
        let pair = (0xd800..0xdc00).contains(&value[i])
            && value
                .get(i + 1)
                .is_some_and(|c| (0xdc00..0xe000).contains(c));
        let ch = &value[i..i + if pair { 2 } else { 1 }];
        i += ch.len();
        if pair {
            out.push(-1);
        }
        let here = |s: usize| source.get(s).copied();
        if after_break {
            while s < source.len()
                && !(ch.len() == 1 && source[s] == ch[0])
                && matches!(source[s], 0x20 | 0x09 | 0x3e)
            {
                s += 1;
            }
            after_break = false;
        }
        if ch == [0x0a] && here(s) == Some(0x0d) {
            s += 1;
        }
        if here(s) == Some(u16::from(b'&'))
            && let Some((length, _)) = html::reference_length(source, s)
        {
            if ch == [u16::from(b'&')] {
                break;
            }
            out.push(-1);
            s += length;
            continue;
        }
        let starts = |s: usize| source.len() >= s + ch.len() && &source[s..s + ch.len()] == ch;
        if starts(s) {
            out.push(i64_of(s));
            s += ch.len();
            if ch == [0x0a] {
                after_break = true;
            }
            continue;
        }
        if here(s) == Some(u16::from(b'\\')) && starts(s + 1) {
            out.push(i64_of(s) + 1);
            s += 1 + ch.len();
            continue;
        }
        break;
    }
    out.resize(value.len().max(out.len()), -1);
    out
}

struct HtmlLink {
    url: Text,
    line: u32,
    segments: Vec<Segment>,
    mixed: bool,
}

/// The walk of a tree into its running text: its runs of segments and its unread texts.
#[derive(Default)]
struct Walk {
    runs: Vec<Vec<Segment>>,
    unread: Vec<Unread>,
}

/// A document's running text as `findMentions` reads it, before any pattern: what [`Walk`] read,
/// kept small. No pattern changes it, so it is read from the tree once and every pattern runs over
/// it (finding 5998). A segment whose text is where it starts in the source keeps no text of its
/// own; every other segment's text is in `units`, one after another.
#[derive(Default)]
pub struct Phrasing {
    units: Text,
    segments: Vec<Packed>,
    /// Where each run ends in `segments`.
    runs: Vec<u32>,
    links: Vec<Arc<Link>>,
    unread: Vec<Unread>,
}

/// A [`Segment`] in a [`Phrasing`]: its text is `units[at..at + len]`, or with `in_source` the
/// source's; `start` and `link` are `u32::MAX` for none.
struct Packed {
    at: u32,
    len: u32,
    line: u32,
    start: u32,
    link: u32,
    in_code: bool,
    title: bool,
    in_source: bool,
}

/// A segment as a pattern's scan reads it, from a [`Phrasing`].
struct View<'p> {
    text: &'p [u16],
    line: u32,
    in_code: bool,
    link: Option<&'p Arc<Link>>,
    title: bool,
    start: Option<usize>,
}

impl Phrasing {
    /// What it allocates as the system allocator sizes it ([`crate::weight::chunk`]): its text, its
    /// segments and runs, its links' handles (the links are the document's) and its unread mentions
    /// (finding 4391).
    pub fn weight(&self) -> usize {
        use crate::weight::chunk;
        use std::mem::size_of;
        size_of::<Phrasing>()
            + chunk(self.units.capacity() * 2)
            + chunk(self.segments.capacity() * size_of::<Packed>())
            + chunk(self.runs.capacity() * 4)
            + chunk(self.links.capacity() * size_of::<Arc<Link>>())
            + chunk(self.unread.capacity() * size_of::<Unread>())
            + self
                .unread
                .iter()
                .map(|u| {
                    chunk(u.text.capacity() * 2)
                        + u.delimited.as_ref().map_or(0, |d| chunk(d.capacity() * 2))
                })
                .sum::<usize>()
    }

    /// What `walk` read of the tree of `source` (UTF-16), packed.
    fn packed(walk: Walk, source: &[u16]) -> Phrasing {
        let mut p = Phrasing {
            unread: walk.unread,
            ..Phrasing::default()
        };
        let mut links: std::collections::HashMap<usize, u32> = std::collections::HashMap::new();
        for run in walk.runs {
            for g in run {
                let link = g.link.map_or(u32::MAX, |l| {
                    *links.entry(Arc::as_ptr(&l).addr()).or_insert_with(|| {
                        p.links.push(Arc::clone(&l));
                        u32_of(p.links.len() - 1)
                    })
                });
                let in_source =
                    g.start.and_then(|s| source.get(s..s + g.text.len())) == Some(&g.text[..]);
                let at = match (in_source, g.start) {
                    (true, Some(s)) => u32_of(s),
                    _ => {
                        p.units.extend(&g.text);
                        u32_of(p.units.len() - g.text.len())
                    }
                };
                p.segments.push(Packed {
                    at,
                    len: u32_of(g.text.len()),
                    line: g.line,
                    start: g.start.map_or(u32::MAX, u32_of),
                    link,
                    in_code: g.in_code,
                    title: g.title,
                    in_source,
                });
            }
            p.runs.push(u32_of(p.segments.len()));
        }
        p.units.shrink_to_fit();
        p.segments.shrink_to_fit();
        p.runs.shrink_to_fit();
        p
    }

    /// Each run's segments, read over `source`, the text the phrasing was read from.
    fn each_run<'p>(&'p self, source: &'p [u16]) -> impl Iterator<Item = Vec<View<'p>>> {
        let mut begin = 0;
        self.runs.iter().map(move |&end| {
            let end = usize_of(end);
            let run = self.segments.get(begin..end).unwrap_or_default();
            begin = end;
            run.iter()
                .map(|g| {
                    let (at, len) = (usize_of(g.at), usize_of(g.len));
                    let from = if g.in_source { source } else { &self.units };
                    View {
                        text: from.get(at..at + len).unwrap_or_default(),
                        line: g.line,
                        in_code: g.in_code,
                        link: self.links.get(usize_of(g.link)),
                        title: g.title,
                        start: (g.start != u32::MAX).then(|| usize_of(g.start)),
                    }
                })
                .collect()
        })
    }
}

struct Run {
    out: Vec<Segment>,
    titles: Vec<Vec<Segment>>,
    html_link: Option<HtmlLink>,
}

fn points_nowhere(url: &[u16]) -> bool {
    let trimmed = js_trim(url);
    trimmed.is_empty() || trimmed == [u16::from(b'#')]
}

impl Walk {
    fn push(run: &mut Run, segment: Segment) {
        match &mut run.html_link {
            None => run.out.push(segment),
            Some(held) => held.segments.push(segment),
        }
    }
    fn joined(segments: &[Segment]) -> Text {
        segments
            .iter()
            .flat_map(|g| g.text.iter().copied())
            .collect()
    }
    /// `delimitedOf(segments)`
    fn joined_delimited(segments: &[Segment]) -> Text {
        let mut out = Text::new();
        for g in segments {
            if g.in_code {
                out.push(u16::from(b'`'));
            }
            out.extend(&g.text);
            if g.in_code {
                out.push(u16::from(b'`'));
            }
        }
        out
    }
    fn html_unread(segments: &[Segment], line: u32) -> Unread {
        let text = Self::joined(segments);
        let delimited = delimited_of(&text, Self::joined_delimited(segments));
        Unread {
            text,
            delimited,
            line,
            cause: "html-link",
        }
    }
    fn inline<N: MdNode>(&mut self, run: &mut Run, node: &N, link: Option<&Arc<Link>>) {
        let line = line_of(node);
        let plain = |text: Text, in_code: bool, start| Segment {
            text,
            line,
            in_code,
            link: link.cloned(),
            title: false,
            start,
        };
        match node.kind() {
            "text" => {
                let value = text_of(node.value());
                let start = node.at(At::StartOffset).map(usize_of);
                Self::push(run, plain(value, false, start));
            }
            "inlineCode" => Self::push(run, plain(text_of(node.value()), true, None)),
            "break" => Self::push(run, plain(vec![0x0a], false, None)),
            "link" => self.link(run, node, line),
            "linkReference" => self.link_reference(run, node, line),
            "image" | "imageReference" => self.image(node, line),
            "html" => self.inline_html(run, node, link, line),
            _ => {
                for child in node.kids() {
                    self.inline(run, child, link);
                }
            }
        }
    }
    /// A link: its text read as the run's, with the link as its target (none for a link that
    /// points nowhere), and its title as a run of its own.
    fn link<N: MdNode>(&mut self, run: &mut Run, node: &N, line: u32) {
        if let Some(held) = &mut run.html_link {
            held.mixed = true;
        }
        let url = text_of(node.url());
        let target = (!points_nowhere(&url)).then(|| {
            let mut text = Text::new();
            node_text(node, &mut text);
            Arc::new(Link {
                url,
                text: js_trim(&text).to_vec(),
            })
        });
        for child in node.kids() {
            self.inline(run, child, target.as_ref());
        }
        let title = text_of(node.title());
        if !title.is_empty() {
            run.titles.push(vec![Segment {
                text: title,
                line,
                in_code: false,
                link: target,
                title: true,
                start: None,
            }]);
        }
    }
    /// A reference link: its text is unread.
    fn link_reference<N: MdNode>(&mut self, run: &mut Run, node: &N, line: u32) {
        if let Some(held) = &mut run.html_link {
            held.mixed = true;
        }
        let mut text = Text::new();
        let mut delimited = Text::new();
        for child in node.kids() {
            visible_text(child, &mut text);
            visible_text_delimited(child, &mut delimited);
        }
        let delimited = delimited_of(&text, delimited);
        self.unread.push(Unread {
            text,
            delimited,
            line,
            cause: "reference-link",
        });
    }
    /// An image's alt and (an inline image's) title are unread.
    fn image<N: MdNode>(&mut self, node: &N, line: u32) {
        let alt = text_of(node.alt());
        if !alt.is_empty() {
            self.unread.push(Unread {
                text: alt,
                delimited: None,
                line,
                cause: "image-alt",
            });
        }
        let title = text_of(node.title());
        if node.kind() == "image" && !title.is_empty() {
            self.unread.push(Unread {
                text: title,
                delimited: None,
                line,
                cause: "image-title",
            });
        }
    }
    /// Inline HTML: an `<a href>` opens a link the run's text up to its `</a>` sits in; one that
    /// holds another `<a>` or a Markdown link is unread.
    fn inline_html<N: MdNode>(
        &mut self,
        run: &mut Run,
        node: &N,
        link: Option<&Arc<Link>>,
        line: u32,
    ) {
        let read = html::tokenize(&text_of(node.value()));
        let start = read
            .starts
            .iter()
            .find(|t| t.is("a") && t.attribute("href").is_some());
        let opens = read.starts.iter().any(|t| t.is("a"));
        let closes = read.ends.iter().any(|e| *e == [u16::from(b'a')]);
        if link.is_none() && start.is_some() && run.html_link.is_none() {
            let url = start
                .and_then(|t| t.attribute("href"))
                .map(|a| a.value.clone())
                .unwrap_or_default();
            run.html_link = Some(HtmlLink {
                url,
                line,
                segments: Vec::new(),
                mixed: false,
            });
        } else if run.html_link.is_some() && opens {
            if let Some(held) = &mut run.html_link {
                held.mixed = true;
            }
        } else if run.html_link.is_some() && closes {
            let Some(held) = run.html_link.take() else {
                return;
            };
            if held.mixed {
                self.unread
                    .push(Self::html_unread(&held.segments, held.line));
                return;
            }
            let target = (!points_nowhere(&held.url)).then(|| {
                let mut text = Text::new();
                for g in &held.segments {
                    if g.in_code {
                        text.push(u16::from(b'`'));
                    }
                    text.extend(&g.text);
                    if g.in_code {
                        text.push(u16::from(b'`'));
                    }
                }
                Arc::new(Link {
                    url: held.url.clone(),
                    text: js_trim(&text).to_vec(),
                })
            });
            for mut segment in held.segments {
                if target.is_some() {
                    segment.link = target.clone();
                }
                run.out.push(segment);
            }
        }
    }
    fn block<N: MdNode>(&mut self, node: &N) {
        match node.kind() {
            "code" | "yaml" => {}
            "html" => {
                let value = text_of(node.value());
                if !html::is_only_comment(&value) {
                    self.unread.push(Unread {
                        text: value,
                        delimited: None,
                        line: line_of(node),
                        cause: "html-block",
                    });
                }
            }
            "definition" => {
                let title = text_of(node.title());
                if !title.is_empty() {
                    self.unread.push(Unread {
                        text: title,
                        delimited: None,
                        line: line_of(node),
                        cause: "definition-title",
                    });
                }
            }
            "paragraph" | "heading" | "tableCell" => {
                let mut run = Run {
                    out: Vec::new(),
                    titles: Vec::new(),
                    html_link: None,
                };
                for child in node.kids() {
                    self.inline(&mut run, child, None);
                }
                if let Some(held) = run.html_link.take() {
                    self.unread
                        .push(Self::html_unread(&held.segments, held.line));
                }
                self.runs.push(run.out);
                self.runs.extend(run.titles);
            }
            _ => {
                for child in node.kids() {
                    self.block(child);
                }
            }
        }
    }
}

/// The named groups of a match that took part, as the pattern wrote each name, in the pattern's
/// order (a name once, holding the last group of that name that took part), and what each took.
pub type Groups = Box<[(Arc<str>, Box<str>)]>;

/// [`Groups`] as JSON: `m.groups`.
pub fn groups_json(groups: &[(Arc<str>, Box<str>)]) -> Map<String, Value> {
    groups
        .iter()
        .map(|(name, value)| (name.to_string(), Value::from(&**value)))
        .collect()
}

/// One match: where it is, its named groups, and where each named group that took part sits.
pub type MatchRanges = (
    std::ops::Range<usize>,
    Groups,
    Vec<(Arc<str>, std::ops::Range<usize>)>,
);

/// A pattern from a rule file, ready to run on UTF-16 text.
pub struct Pattern {
    regex: regress::Regex,
    /// Each group name as the pattern wrote it, by the name it carries here: JavaScript lets
    /// alternatives share a name, and this engine may not.
    names: Vec<(String, Arc<str>)>,
    /// A lookaround-free form of the pattern on a fast engine: where it finds nothing, the
    /// pattern matches nothing. Used on text that is all ASCII, where the two engines agree.
    fast: Option<regex::bytes::Regex>,
    /// The same for text that is not all ASCII, where the pattern allows it.
    wide: Option<regex::bytes::Regex>,
}

impl Pattern {
    /// A mention pattern this program builds from its own constants (the record and skipped
    /// patterns of `mention.rs`): it compiles, and every gate test runs it.
    pub fn built(source: &str, flags: &str) -> Self {
        #[expect(
            clippy::expect_used,
            reason = "a mention pattern built from this program's constants compiles; every gate test runs it"
        )]
        Self::new(source, flags).expect("a built mention pattern compiles")
    }
    /// A pattern this reader does not compile is an error naming it.
    pub fn new(source: &str, flags: &str) -> Result<Self, String> {
        // Give every `(?<name>` its own name, and remember which name it stood for.
        let mut names = Vec::new();
        let mut renamed = String::new();
        let mut rest = source;
        while let Some(at) = rest.find("(?<") {
            let after = &rest[at + 3..];
            if after.starts_with('=') || after.starts_with('!') {
                renamed.push_str(&rest[..at + 3]);
                rest = after;
                continue;
            }
            let end = after.find('>').unwrap_or(0);
            let name = &after[..end];
            let unique = format!("{name}_{}", names.len());
            renamed.push_str(&rest[..at + 3]);
            renamed.push_str(&unique);
            names.push((unique, Arc::from(name)));
            rest = &after[end..];
        }
        renamed.push_str(rest);
        // A guard that fails fast: the pattern with its lookarounds taken out and its groups made
        // plain can match wherever the pattern can, so asking it first changes no result, and it
        // spares the lookbehinds at the millions of positions where nothing starts.
        let guard = guard(source);
        let fast = guard
            .as_deref()
            .and_then(|g| regex_form(g, flags))
            .and_then(|g| {
                regex::bytes::RegexBuilder::new(&g)
                    .unicode(false)
                    .case_insensitive(flags.contains('i'))
                    .multi_line(flags.contains('m'))
                    .dot_matches_new_line(flags.contains('s'))
                    .build()
                    .ok()
            });
        let build = |g: &str| {
            regex::bytes::RegexBuilder::new(g)
                .unicode(false)
                .case_insensitive(flags.contains('i'))
                .multi_line(flags.contains('m'))
                .dot_matches_new_line(flags.contains('s'))
                .build()
                .ok()
        };
        // With `i` and `u` (or `v`) JavaScript folds `ſ` to `s` and `K` (Kelvin) to `k`, which no
        // ASCII guard takes (finding 4985).
        let folds_beyond_ascii =
            flags.contains('i') && (flags.contains('u') || flags.contains('v'));
        let wide = guard
            .as_deref()
            .filter(|_| !folds_beyond_ascii)
            .and_then(|g| regex_form(g, flags))
            .and_then(|g| wide_form(&g))
            .and_then(|g| build(&g));
        let renamed = match guard {
            Some(guard) => format!("(?={guard})(?:{renamed})"),
            None => renamed,
        };
        let flags: String = flags
            .chars()
            .filter(|c| !matches!(c, 'g' | 'y' | 'd'))
            .collect();
        Ok(Self {
            regex: regress::Regex::with_flags(&renamed, flags.as_str())
                .map_err(|e| format!("pattern /{source}/: {e}"))?,
            names,
            fast,
            wide,
        })
    }
    pub fn matches(&self, original: &[u16]) -> Vec<(std::ops::Range<usize>, Map<String, Value>)> {
        self.matches_ranges(original)
            .into_iter()
            .map(|(r, g, _)| (r, groups_json(&g)))
            .collect()
    }

    /// Each match, its named groups, and where each named group that took part sits (in pattern
    /// order, a name once: `m.indices.groups`).
    pub fn matches_ranges(&self, original: &[u16]) -> Vec<MatchRanges> {
        self.ranges_and_empty(original).0
    }

    /// [`Pattern::matches_ranges`], and where the first empty match starts: the matches are found
    /// in order, an empty one passed over, so the first empty match is the one `matches()` throws
    /// at (`first_empty` of [`scan`]).
    fn ranges_and_empty(&self, original: &[u16]) -> (Vec<MatchRanges>, Option<usize>) {
        let text: &[u16] = original;
        let mut empty = None;
        let groups_of = |m: &regress::Match| {
            let mut groups: Vec<(Arc<str>, Box<str>)> = Vec::new();
            let mut ranges: Vec<(Arc<str>, std::ops::Range<usize>)> = Vec::new();
            for (unique, name) in &self.names {
                if let Some(range) = m.named_group(unique) {
                    let value = string(&original[range.clone()]).into_boxed_str();
                    // As a JSON object takes it: a name met again keeps its place, the new value.
                    match groups.iter_mut().find(|(n, _)| n == name) {
                        Some(held) => held.1 = value,
                        None => groups.push((Arc::clone(name), value)),
                    }
                    if !ranges.iter().any(|(n, _)| n == name) {
                        ranges.push((Arc::clone(name), range));
                    }
                }
            }
            (groups.into_boxed_slice(), ranges)
        };
        let mut out = Vec::new();
        match &self.fast {
            Some(fast) if text.iter().all(|c| *c < 0x80) => {
                // The fast engine names where a match could start; the pattern decides from there.
                let bytes: Vec<u8> = text
                    .iter()
                    .map(|c| u8::try_from(*c).unwrap_or(u8::MAX))
                    .collect();
                let mut from = 0;
                while from <= bytes.len() {
                    let Some(candidate) = fast.find_at(&bytes, from) else {
                        break;
                    };
                    let Some(m) = self.regex.find_from_ucs2(text, candidate.start()).next() else {
                        break;
                    };
                    from = m.end().max(m.start() + 1);
                    if !m.range().is_empty() {
                        let (g, r) = groups_of(&m);
                        out.push((m.range(), g, r));
                    } else if empty.is_none() {
                        empty = Some(m.start());
                    }
                }
            }
            Some(_) if self.wide.is_some() => {
                // The same on UTF-8 bytes, with each position carried back to its UTF-16 unit.
                let Some(wide) = &self.wide else {
                    return (out, empty);
                };
                let mut bytes: Vec<u8> = Vec::with_capacity(text.len() + 8);
                let mut unit_at: Vec<usize> = Vec::with_capacity(text.len() + 8);
                let mut byte_at: Vec<usize> = Vec::with_capacity(text.len() + 1);
                let mut i = 0;
                for decoded in char::decode_utf16(text.iter().copied()) {
                    let c = decoded.as_ref().copied().unwrap_or('\u{fffd}');
                    let units = decoded.map_or(1, char::len_utf16);
                    for _ in 0..units {
                        byte_at.push(bytes.len());
                    }
                    let mut buffer = [0u8; 4];
                    for b in c.encode_utf8(&mut buffer).bytes() {
                        bytes.push(b);
                        unit_at.push(i);
                    }
                    i += units;
                }
                byte_at.push(bytes.len());
                unit_at.push(text.len());
                let mut from = 0;
                while from <= text.len() {
                    let Some(candidate) = wide.find_at(&bytes, byte_at[from]) else {
                        break;
                    };
                    let Some(m) = self
                        .regex
                        .find_from_ucs2(text, unit_at[candidate.start()])
                        .next()
                    else {
                        break;
                    };
                    from = m.end().max(m.start() + 1);
                    if !m.range().is_empty() {
                        let (g, r) = groups_of(&m);
                        out.push((m.range(), g, r));
                    } else if empty.is_none() {
                        empty = Some(m.start());
                    }
                }
            }
            _ => {
                for m in self.regex.find_from_ucs2(text, 0) {
                    if !m.range().is_empty() {
                        let (g, r) = groups_of(&m);
                        out.push((m.range(), g, r));
                    } else if empty.is_none() {
                        empty = Some(m.start());
                    }
                }
            }
        }
        (out, empty)
    }
}

fn newlines(text: &[u16]) -> u32 {
    u32_of(text.iter().filter(|c| **c == 0x0a).count())
}

/// A guard for text beyond ASCII: usable when the pattern is ASCII and holds nothing that could
/// take a character it does not spell out. `\s` is written out as the bytes of JavaScript's
/// white space. A negated class takes every character past ASCII but those it names, each one
/// to four bytes here: it is written as one ASCII byte it does not name, or a run of bytes past
/// ASCII, which takes each such character, and more (finding 5992: the second adopter's pattern of
/// the text that is not a separator, `[^\s,;…]*`, was searched character by character in every
/// document that is not all ASCII).
fn wide_form(guard: &str) -> Option<String> {
    const SPACE: &str = "(?:[\\t\\n\\x0B\\x0C\\r ]|\\xC2\\xA0|\\xE1\\x9A\\x80|\\xE2\\x80[\\x80-\\x8A\\xA8\\xA9\\xAF]|\\xE2\\x81\\x9F|\\xE3\\x80\\x80|\\xEF\\xBB\\xBF)";
    if !guard.is_ascii() {
        return None;
    }
    let chars: Vec<char> = guard.chars().collect();
    let mut out = String::new();
    let (mut i, mut class) = (0, false);
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let next = *chars.get(i + 1)?;
            match next {
                'S' | 'W' | 'D' | 'B' => return None,
                // A code past ASCII is a character of more than one byte in the UTF-8 searched
                // here, where `\xHH` is the one byte HH (finding 4985).
                'x' if !chars.get(i + 2).is_some_and(|d| ('0'..='7').contains(d)) => return None,
                'u' => return None,
                's' if class => return None,
                's' => out.push_str(SPACE),
                _ => {
                    out.push(c);
                    out.push(next);
                }
            }
            i += 2;
            continue;
        }
        if class {
            class = c != ']';
        } else if c == '[' {
            if chars.get(i + 1) == Some(&'^') {
                let (negated, end) = negated_wide(&chars, i + 2)?;
                out.push_str(&negated);
                i = end;
                continue;
            }
            class = true;
        } else if c == '.' {
            return None;
        }
        out.push(c);
        i += 1;
    }
    Some(out)
}

/// The negated class whose items start at `from` (after its `[^`), as [`wide_form`] writes it,
/// and where the guard goes on after its `]`; `None` for an item that could name a character past
/// ASCII (`\S`, `\W`, `\D`, a code past ASCII).
fn negated_wide(chars: &[char], from: usize) -> Option<(String, usize)> {
    let mut items = String::new();
    let mut k = from;
    loop {
        match *chars.get(k)? {
            ']' => break,
            '\\' => {
                let next = *chars.get(k + 1)?;
                match next {
                    'S' | 'W' | 'D' | 'B' | 'u' => return None,
                    'x' if !chars.get(k + 2).is_some_and(|d| ('0'..='7').contains(d)) => {
                        return None;
                    }
                    // JavaScript's ASCII white space; the rest of it is past ASCII, taken below.
                    's' => items.push_str("\\t\\n\\x0B\\x0C\\r "),
                    _ => {
                        items.push('\\');
                        items.push(next);
                    }
                }
                k += 2;
            }
            c => {
                items.push(c);
                k += 1;
            }
        }
    }
    Some((format!("(?:[^{items}\\x80-\\xFF]|[\\x80-\\xFF]+)"), k + 1))
}

/// A guard (JavaScript's syntax) as the `regex` crate must be given it to read it as JavaScript
/// does. Without `u` or `v`, an escape of a letter or sign that is not a class, a control
/// character or a code stands for itself in JavaScript (`\<`, `\A`, `\z` are `<`, `A`, `z`),
/// where the `regex` crate reads `\<`, `\>`, `\A`, `\z` as assertions and `\a` as a bell: each
/// is written plainly, escaped where the `regex` crate needs it (finding 4985). With `u` or `v`,
/// JavaScript refuses such an escape, so the guard is given as it is. `None` for `\c`, which the
/// `regex` crate does not read.
fn regex_form(guard: &str, flags: &str) -> Option<String> {
    if flags.contains('u') || flags.contains('v') {
        return Some(guard.to_string());
    }
    let mut out = String::with_capacity(guard.len());
    let mut chars = guard.chars().peekable();
    let mut class = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => push_escape(&mut out, chars.next()?)?,
            // Inside a class JavaScript reads `[`, `&` and `~` as themselves, where the `regex`
            // crate reads a nested class and its set operations (finding 5992: a class naming `[`
            // was read as another class); `--` is left alone.
            '[' | '&' | '~' if class => {
                out.push('\\');
                out.push(c);
            }
            '-' if class && chars.peek() == Some(&'-') => return None,
            ']' if class => {
                class = false;
                out.push(c);
            }
            '[' => {
                class = true;
                out.push(c);
                if chars.peek() == Some(&'^') {
                    out.push('^');
                    chars.next();
                }
                // JavaScript's empty class (`[]`, `[^]`) is a `]` to the `regex` crate.
                if chars.peek() == Some(&']') {
                    return None;
                }
            }
            _ => out.push(c),
        }
    }
    Some(out)
}

/// One escape `\<next>` of a guard without `u` or `v`, for the `regex` crate ([`regex_form`]).
fn push_escape(out: &mut String, next: char) -> Option<()> {
    match next {
        'd' | 'D' | 'w' | 'W' | 's' | 'S' | 'b' | 'B' | 't' | 'n' | 'r' | 'v' | 'f' | '0' | 'x'
        | 'u' => {
            out.push('\\');
            out.push(next);
        }
        'c' => return None,
        _ => out.push_str(&regex::escape(&next.to_string())),
    }
    Some(())
}

/// The pattern with every lookaround removed and every group non-capturing; `None` when the
/// pattern holds something this does not know how to keep true (a back-reference).
fn guard(source: &str) -> Option<String> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    // The end of the group that opens at `open`, minding escapes and character classes.
    let close_of = |open: usize| -> Option<usize> {
        let (mut depth, mut k, mut class) = (0usize, open, false);
        while k < chars.len() {
            match chars[k] {
                '\\' => k += 1,
                '[' if !class => class = true,
                ']' if class => class = false,
                '(' if !class => depth += 1,
                ')' if !class => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(k);
                    }
                }
                _ => {}
            }
            k += 1;
        }
        None
    };
    let mut class = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let next = *chars.get(i + 1)?;
            if next.is_ascii_digit() && next != '0' || next == 'k' {
                return None;
            }
            out.push(c);
            out.push(next);
            i += 2;
            continue;
        }
        if class {
            class = c != ']';
            out.push(c);
            i += 1;
            continue;
        }
        if c == '[' {
            class = true;
        }
        if c == '(' && chars.get(i + 1) == Some(&'?') {
            let rest: String = chars[i + 2..chars.len().min(i + 5)].iter().collect();
            if rest.starts_with("<!")
                || rest.starts_with("<=")
                || rest.starts_with('!')
                || rest.starts_with('=')
            {
                let close = close_of(i)?;
                // A lookaround that is repeated, or optional, is left to the pattern itself.
                if matches!(chars.get(close + 1), Some('*' | '+' | '?' | '{')) {
                    return None;
                }
                i = close + 1;
                continue;
            }
            if rest.starts_with('<') {
                let end = chars[i..].iter().position(|c| *c == '>')?;
                out.push_str("(?:");
                i += end + 1;
                continue;
            }
        } else if c == '(' {
            out.push_str("(?:");
            i += 1;
            continue;
        }
        out.push(c);
        i += 1;
    }
    Some(out)
}

fn offset_in_link(
    segs: &[View],
    starts: &[usize],
    a: usize,
    b: usize,
    index: usize,
) -> Option<usize> {
    let link = segs[b].link?;
    if segs[b].title {
        return None;
    }
    let same = |s: &View| s.link.is_some_and(|l| Arc::ptr_eq(l, link));
    let mut k = b;
    while k > 0 && same(&segs[k - 1]) {
        k -= 1;
    }
    if a < k {
        return None;
    }
    let mut joined = Text::new();
    let mut at = None;
    for (i, s) in segs.iter().enumerate().skip(k) {
        if !same(s) {
            break;
        }
        let tick = usize::from(s.in_code);
        if i == a {
            // A match may begin on the backtick before a code span: JavaScript's arithmetic, signed.
            at = Some(isize_of(joined.len() + tick) + (isize_of(index) - isize_of(starts[i])));
        }
        if s.in_code {
            joined.push(u16::from(b'`'));
        }
        joined.extend(s.text);
        if s.in_code {
            joined.push(u16::from(b'`'));
        }
    }
    let lead = isize_of(
        joined
            .iter()
            .position(|c| !html::js_space(*c))
            .unwrap_or(joined.len()),
    );
    let at = at?;
    (js_trim(&joined) == link.text.as_slice() && at >= lead).then(|| usize_of(at - lead))
}

/// Everything `findMentions(root, pattern, source)` returns for one document.
pub fn find<N: MdNode>(tree: &N, source: &str, pattern: &Pattern) -> Value {
    find_with(tree, source, pattern, false)
}

/// `findMentions(root, pattern, source, { keepBackticks })`: with `keep`, inline code is read in
/// its backticks and each mention names the groups that sit inside one code span (`codeGroups`).
pub fn find_with<N: MdNode>(tree: &N, source: &str, pattern: &Pattern, keep: bool) -> Value {
    scan(tree, source, pattern, keep).found.json()
}

/// A mention `findMentions` found, as a typed value: the JSON its answer holds is made from it
/// only where an answer or a view needs it ([`Mention::json`]), since a held corpus keeps every
/// scan (finding 6051: as JSON objects, 1.6 KB a mention).
#[derive(Debug, PartialEq)]
pub struct Mention {
    pub line: u32,
    pub text: Box<str>,
    pub groups: Groups,
    pub in_code: bool,
    /// The link it sits in: its `url` and `text`.
    pub link: Option<Box<(Box<str>, Box<str>)>>,
    /// Where it starts in the link's text.
    pub offset: Option<usize>,
    /// Where it sits in the source, when one segment holds it whole.
    pub span: Option<(usize, usize)>,
    /// Under `keepBackticks`: the groups inside one code span.
    pub code_groups: Option<Box<[Arc<str>]>>,
}

impl Mention {
    /// The mention as `findMentions` answers it.
    pub fn json(&self) -> Map<String, Value> {
        let mut mention = Map::new();
        mention.insert("line".into(), self.line.into());
        mention.insert("text".into(), Value::from(&*self.text));
        mention.insert("groups".into(), Value::Object(groups_json(&self.groups)));
        mention.insert("inCode".into(), self.in_code.into());
        if let Some(link) = &self.link {
            mention.insert("link".into(), json!({ "url": &*link.0, "text": &*link.1 }));
        }
        if let Some(offset) = self.offset {
            mention.insert("offset".into(), offset.into());
        }
        if let Some((start, end)) = self.span {
            mention.insert("span".into(), json!({ "start": start, "end": end }));
        }
        if let Some(names) = &self.code_groups {
            let names = names.iter().map(|n| Value::from(&**n)).collect();
            mention.insert("codeGroups".into(), Value::Array(names));
        }
        mention
    }
}

/// A mention in text `findMentions` does not read, and why it does not.
#[derive(Debug, PartialEq)]
pub struct UnreadMention {
    pub line: u32,
    pub text: Box<str>,
    pub groups: Groups,
    pub cause: &'static str,
}

/// What `findMentions` found in one document: its mentions and unread mentions.
#[derive(Debug, Default, PartialEq)]
pub struct Found {
    pub mentions: Vec<Arc<Mention>>,
    pub unread: Vec<UnreadMention>,
}

impl Found {
    /// `findMentions`' answer: `{ "mentions": [...], "unread": [...] }`.
    pub fn json(&self) -> Value {
        let mentions: Vec<Value> = self
            .mentions
            .iter()
            .map(|m| Value::Object(m.json()))
            .collect();
        let unread: Vec<Value> = self
            .unread
            .iter()
            .map(|u| {
                json!({ "line": u.line, "text": &*u.text, "groups": groups_json(&u.groups), "cause": u.cause })
            })
            .collect();
        json!({ "mentions": mentions, "unread": unread })
    }
}

/// What one reading of a document's running text finds for a pattern: [`find_with`]'s mentions and
/// unread mentions, and what a `select()` refuses (finding 4861: one tree read serves both).
#[derive(Debug, PartialEq)]
pub struct Scanned {
    /// `findMentions`' answer, typed ([`Found::json`] is its JSON).
    pub found: Found,
    /// `matches()`' refusal (`model/mentions.ts`): the first match of the pattern that is empty, in
    /// the runs `findMentions` reads and then in its unread text, as `(offset in that text, its
    /// first 40 UTF-16 units)`. `findMentions` throws at it, for `select()` and for the
    /// `mentions()` rule alike (finding 4986).
    pub first_empty: Option<(usize, String)>,
}

/// [`find_with`] and the first empty match, from one walk of the tree.
/// A run's segments joined into one text: where each segment's region begins (its opening
/// backtick included under `keepBackticks`), and where its text starts, which every offset is
/// measured from.
struct Joined {
    text: Text,
    begins: Vec<usize>,
    starts: Vec<usize>,
}

impl Joined {
    fn of(segs: &[View], keep: bool) -> Joined {
        let mut joined = Joined {
            text: Text::new(),
            begins: Vec::with_capacity(segs.len()),
            starts: Vec::with_capacity(segs.len()),
        };
        for s in segs {
            let tick = keep && s.in_code;
            joined.begins.push(joined.text.len());
            joined.starts.push(joined.text.len() + usize::from(tick));
            if tick {
                joined.text.push(u16::from(b'`'));
            }
            joined.text.extend(s.text);
            if tick {
                joined.text.push(u16::from(b'`'));
            }
        }
        joined
    }
    /// The segment an offset of the joined text is in.
    fn at(&self, offset: usize) -> usize {
        let mut i = 0;
        while i + 1 < self.begins.len() && self.begins[i + 1] <= offset {
            i += 1;
        }
        i
    }

    /// One match in the run as `findMentions` reports it: its line, text, groups, whether it is
    /// in code, its link and place in the link, its span in `source` when one segment holds it
    /// whole, and (under `keepBackticks`) the groups inside one code span. `offsets` keeps, per
    /// segment of the run, where each of its units sits in the source, once a match asked.
    fn mention(
        &self,
        segs: &[View],
        (range, groups, ranges): MatchRanges,
        (source, offsets): (&[u16], &mut [Option<Vec<i64>>]),
        keep: bool,
    ) -> Option<Mention> {
        let (a, b) = (self.at(range.start), self.at(range.end - 1));
        let (first, last) = (segs.get(a)?, segs.get(b)?);
        let starts = &self.starts;
        let within = isize_of(range.start) - isize_of(starts[a]);
        let before = &first.text[..usize_of(within.max(0)).min(first.text.len())];
        let matched = &self.text[range.clone()];
        let mut mention = Mention {
            line: first.line + newlines(before),
            text: string(matched).into_boxed_str(),
            groups,
            in_code: segs[a..=b].iter().any(|s| s.in_code),
            link: last.link.map(|link| {
                Box::new((
                    string(&link.url).into_boxed_str(),
                    string(&link.text).into_boxed_str(),
                ))
            }),
            offset: offset_in_link(segs, starts, a, b, range.start),
            span: None,
            code_groups: None,
        };
        // Where the match sits in the source, when one segment holds it whole.
        if a == b
            && !matched.contains(&0x0a)
            && within >= 0
            && let Some(from) = first.start
            && let Some(start) = offsets
                .get_mut(a)?
                .get_or_insert_with(|| source_offsets(first.text, source, from))
                .get(usize_of(within))
                .copied()
                .filter(|s| *s >= 0)
        {
            let (start, end) = (usize_of(start), usize_of(start) + matched.len());
            if source.get(start..end) == Some(matched) {
                mention.span = Some((start, end));
            }
        }
        if keep {
            // `groupsInCode`: the groups inside one code span's text.
            let inside: Box<[Arc<str>]> = ranges
                .iter()
                .filter(|(_, r)| {
                    mutant!(CodeGroupsEvery)
                        || segs.iter().enumerate().any(|(i, seg)| {
                            seg.in_code
                                && r.start >= starts[i]
                                && r.end <= starts[i] + seg.text.len()
                        })
                })
                .map(|(n, _)| Arc::clone(n))
                .collect();
            mention.code_groups = Some(inside);
        }
        Some(mention)
    }
}

pub fn scan<N: MdNode>(tree: &N, source: &str, pattern: &Pattern, keep: bool) -> Scanned {
    scan_phrasing(&phrasing(tree, source), source, pattern, keep)
}

/// The running text of `source`, read from its tree: what every pattern's [`scan_phrasing`] reads.
pub fn phrasing<N: MdNode>(tree: &N, source: &str) -> Phrasing {
    let mut walk = Walk::default();
    walk.block(tree);
    let source: Text = source.encode_utf16().collect();
    Phrasing::packed(walk, &source)
}

/// [`scan`] of the running text `phrasing` read from the tree of `source`.
pub fn scan_phrasing(phrasing: &Phrasing, source: &str, pattern: &Pattern, keep: bool) -> Scanned {
    let keep = keep && !mutant!(KeepBackticksIgnored);
    let source: Text = source.encode_utf16().collect();
    let mut mentions = Vec::new();
    let mut first_empty = None;
    for segs in phrasing.each_run(&source) {
        let segs = &segs[..];
        let joined = Joined::of(segs, keep);
        let (matched_ranges, empty) = pattern.ranges_and_empty(&joined.text);
        if first_empty.is_none()
            && let Some(at) = empty
        {
            first_empty = Some((at, string(&joined.text[..joined.text.len().min(40)])));
        }
        let mut offsets: Vec<Option<Vec<i64>>> = Vec::new();
        if !matched_ranges.is_empty() {
            offsets.resize_with(segs.len(), || None);
        }
        for m in matched_ranges {
            mentions.extend(
                joined
                    .mention(segs, m, (&source, &mut offsets), keep)
                    .map(Arc::new),
            );
        }
    }
    let mut unread = Vec::new();
    for u in &phrasing.unread {
        let text = if keep {
            u.delimited.as_ref().unwrap_or(&u.text)
        } else {
            &u.text
        };
        let (matched_ranges, empty) = pattern.ranges_and_empty(text);
        if first_empty.is_none()
            && let Some(at) = empty
        {
            first_empty = Some((at, string(&text[..text.len().min(40)])));
        }
        for (range, groups, _) in matched_ranges {
            unread.push(UnreadMention {
                line: u.line + newlines(&text[..range.start]),
                text: string(&text[range]).into_boxed_str(),
                groups,
                cause: u.cause,
            });
        }
    }
    mentions.shrink_to_fit();
    unread.shrink_to_fit();
    Scanned {
        found: Found { mentions, unread },
        first_empty,
    }
}

#[cfg(test)]
mod guard_tests {
    use super::Pattern;
    use crate::re::units;

    /// Where each match starts and ends, in UTF-16 units.
    fn found(source: &str, flags: &str, text: &str) -> Vec<(usize, usize)> {
        let p = Pattern::new(source, flags).unwrap();
        p.matches(&units(text))
            .into_iter()
            .map(|(r, _)| (r.start, r.end))
            .collect()
    }

    /// The guard asked before the pattern can match wherever the pattern can: an escape the `regex`
    /// crate reads otherwise than JavaScript (`\<` a word start, `\A` the text's start), or a code
    /// past ASCII searched as one byte of UTF-8, lost every mention it hid (finding 4985).
    #[test]
    fn the_guard_takes_every_match_the_pattern_takes() {
        assert_eq!(found("\\<b\\>", "", "Use <b> here"), [(4, 7)]);
        assert_eq!(found("\\<(?<tag>[a-z]+)\\>", "", "Use <b> here"), [(4, 7)]);
        assert_eq!(found("\\Afoo", "", "see Afoo"), [(4, 8)]);
        assert_eq!(found("x\\zy", "", "a xzy"), [(2, 5)]);
        assert_eq!(found("caf\\xe9", "", "a café"), [(2, 6)]);
        assert_eq!(found("[\\xe0-\\xff]+", "", "å ø"), [(0, 1), (2, 3)]);
        assert_eq!(found("\\u00e9t\\u00e9", "", "un été"), [(3, 6)]);
        assert_eq!(found("ss", "iu", "a ſs"), [(2, 4)]);
        assert_eq!(found("ADR-\\d+", "", "see ADR-12 and é"), [(4, 10)]);
    }

    /// A negated class takes a character past ASCII it does not name, and a class names `[` as
    /// JavaScript reads it (finding 5992): each match found on text that is all ASCII and on text
    /// that is not, as the pattern alone finds it.
    #[test]
    fn a_negated_class_and_a_bracket_in_a_class_keep_every_match() {
        let path =
            "[^\\s,;()[\\]{}<>\"'!?*]*kom\\/[^\\s,;()[\\]{}<>\"'!?*]*[^\\s.,;:()[\\]{}<>\"'!?*]";
        assert_eq!(found(path, "g", "see [x]kom/a.b, then"), [(7, 14)]);
        assert_eq!(
            found(path, "g", "så æøkom/åb. og ﬁkom/x"),
            [(3, 11), (16, 22)]
        );
        assert_eq!(found(path, "g", "nothing\u{a0}kom/x\u{a0}here"), [(8, 13)]);
        assert_eq!(found("[^a]b", "", "ab øb"), [(3, 5)]);
        assert_eq!(found("[^a]{2}c", "", "aøøc"), [(1, 4)]);
        assert_eq!(found("x[[]y", "", "x[y"), [(0, 3)]);
        assert_eq!(found("[a[b]c]", "", "x[c]"), [(1, 4)]);
        assert_eq!(found("[&~]+", "", "a&~b"), [(1, 3)]);
        assert_eq!(found("[^]x", "", "øx"), [(0, 2)]);
    }
}

//! eess-md's `rules/ledger.ts`: the State reader, the done-item test, `ledgerStats` and the three
//! rules of `honestyAtClose`, with `model/label.ts` and the part of `model/fields.ts` they use.
use eess_kernel::words::{Language, Words};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};

use crate::fields::{ANY_WRAPPED, PICTOGRAPH, PREFIX, wrapped};
use crate::handoff::tree::{At, MdNode};
use crate::ledger_findings::{self as kernel, Receipt, Rule, V};
use crate::parse::Tree;
use crate::prose::{self, Shape};
use crate::re::{Re, Text, js_space, string, trim, units};
use crate::tasks::{self, Marks, TaskBox};

const WRAP: &str = r"(?:\*\*|__|\x60|_)?(?:[^\w\s'’-]+\s*)?";
const ELIDE: usize = 32;

/// Task boxes grouped by a pair of names.
type BoxGroup<'a> = ((String, String), Vec<(&'a Doc, &'a TaskBox)>);

fn escape_re(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if r".*+?^${}()|[]\".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}
/// `labelPattern`
fn label_pattern(label: &str) -> String {
    let l = escape_re(label);
    format!(r"{PREFIX}(?:{}|{l}\s*:)\s*", wrapped(&l))
}
/// `stateLabel`
fn state_label(names: &[&str]) -> String {
    format!(
        "(?:{})",
        names
            .iter()
            .map(|l| label_pattern(l))
            .collect::<Vec<_>>()
            .join("|")
    )
}
/// `foldState`, and the `fold` beside it: case and apostrophe glyph folded.
pub fn fold(t: &str) -> String {
    t.to_lowercase().replace('’', "'")
}

/// The patterns that do not depend on a lane.
pub struct Grammar {
    label_heading: Re,
    plain_label: Re,
    wrapped_label: Re,
    clean: [(Re, &'static [usize]); 6],
    spaces: Re,
    leading_pictographs: Re,
    trailing_pictographs: Re,
    disposition: Re,
    deferred_disposition: Re,
    deferred_summary: Re,
    none_word: Re,
}

impl Grammar {
    pub fn new() -> Self {
        Self {
            label_heading: Re::fixed(
                r"^ {0,3}#{2,6}\s+(\p{L}[\p{L}\p{M} ]{0,40}?)\s*:\s*(\S.*?)\s*$",
                "u",
            ),
            plain_label: Re::fixed(
                r"^\s*(?:(?:[-*+]|\d+[.)])\s+)?(\p{L}[\p{L}\p{M} ]{0,40}?)\s*:",
                "u",
            ),
            wrapped_label: Re::built(&format!("{PREFIX}(?:{})", wrapped(ANY_WRAPPED)), ""),
            clean: [
                (Re::fixed(r"\*\*([^*\n]+?)\*\*", ""), &[1]),
                (Re::fixed(r"~~([^~\n]+?)~~", ""), &[1]),
                (Re::fixed(r"`([^`\n]+?)`", ""), &[1]),
                (
                    Re::fixed(r"(^|[^\p{L}\p{N}_])__([^_\n]+?)__(?=[^\p{L}\p{N}_]|$)", "u"),
                    &[1, 2],
                ),
                (
                    Re::fixed(
                        r"(^|[^\p{L}\p{N}_*])\*([^*\n]+?)\*(?=[^\p{L}\p{N}_*]|$)",
                        "u",
                    ),
                    &[1, 2],
                ),
                (
                    Re::fixed(r"(^|[^\p{L}\p{N}_])_([^_\n]+?)_(?=[^\p{L}\p{N}_]|$)", "u"),
                    &[1, 2],
                ),
            ],
            spaces: Re::fixed(r"\s+", ""),
            leading_pictographs: Re::built(&format!(r"^(?:{PICTOGRAPH}\s*)+"), "u"),
            trailing_pictographs: Re::built(&format!(r"(?:\s*{PICTOGRAPH})+$"), "u"),
            disposition: Re::fixed(
                r"(\bdone-otherwise\b|\bdropped-on-purpose\b|\bvalidation-owed\b|deferred\s*(?:→|->|:|\bto\b)\s*(?!none\b)\S)",
                "i",
            ),
            deferred_disposition: Re::fixed(r"deferred\s*(?:→|->|:|\bto\b)\s*(?!none\b)\S", "i"),
            deferred_summary: Re::fixed(
                r"^[^\S\n]*(?:[-*+][^\S\n]+)?(?:\*\*)?deferred:?(?:\*\*)?[^\S\n]*(.+?)[^\S\n]*$",
                "im",
            ),
            none_word: Re::fixed(r"^none\b", "i"),
        }
    }
    /// `cleanValue` (copied from md-model's `fields.rs`).
    fn clean_value(&self, raw: &[u16]) -> Text {
        let mut text = raw.to_vec();
        for ((re, keep), delimiter) in self.clean.iter().zip(*b"*~`_*_") {
            if text.contains(&u16::from(delimiter)) {
                text = re.replace_all(&text, keep, &[]);
            }
        }
        text = self.spaces.replace_all(&text, &[], &[0x20]);
        let text = trim(&text).to_vec();
        if text.iter().all(|c| *c < 0x80) {
            return text;
        }
        let text = self.leading_pictographs.remove_first(&text);
        let text = self.trailing_pictographs.remove_first(&text);
        trim(&text).to_vec()
    }
    /// `comparable`: markup cleaned, cut at the first dash, a trailing period dropped.
    fn comparable(&self, value: &[u16]) -> String {
        let clean = self.clean_value(value);
        let end = clean
            .iter()
            .position(|c| matches!(*c, 0x2014 | 0x2013))
            .unwrap_or(clean.len());
        let cut = trim(&clean[..end]);
        let cut = if cut.last() == Some(&u16::from(b'.')) {
            &cut[..cut.len() - 1]
        } else {
            cut
        };
        string(cut)
    }
    /// `wrappedLabelOf`
    fn wrapped_label_of(&self, line: &[u16]) -> Option<String> {
        let m = self.wrapped_label.exec(line, 0)?;
        m.groups
            .iter()
            .take(3)
            .flatten()
            .next()
            .map(|(s, e)| string(&line[*s..*e]))
    }
    pub fn is_disposed(&self, text: &str) -> bool {
        self.disposition.test(&units(text))
    }
    pub fn is_deferred(&self, text: &str) -> bool {
        self.deferred_disposition.test(&units(text))
    }
}

impl Default for Grammar {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug)]
pub struct StateLine {
    pub state: Option<String>,
    pub raw: String,
    pub line: u64,
}

/// `stateMatcher` and `unreadableRe` over one vocabulary and one label source.
pub struct StateReader {
    known: Option<Re>,
    unreadable: Re,
    vocabulary: Vec<String>,
}

fn state_matcher(vocabulary: &[String], label: &str) -> Option<Re> {
    if vocabulary.is_empty() {
        return None;
    }
    let mut sorted: Vec<&String> = vocabulary.iter().collect();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.encode_utf16().count()));
    let alts: Vec<String> = sorted
        .iter()
        .map(|s| escape_re(s).replace(['\'', '’'], "['’]"))
        .collect();
    Some(Re::built(
        &format!(r"{label}{WRAP}({})(?![\w'’-])", alts.join("|")),
        "i",
    ))
}

fn opens_h2(line: &[u16]) -> bool {
    line.len() >= 3 && line[0] == 0x23 && line[1] == 0x23 && js_space(line[2])
}

impl StateReader {
    pub fn new(vocabulary: &[String], names: &[&str]) -> Self {
        let label = state_label(names);
        Self {
            known: state_matcher(vocabulary, &label),
            unreadable: Re::built(&format!(r"{label}(\S[^—–]*?)\s*(?:[—–].*)?$"), "i"),
            vocabulary: vocabulary.to_vec(),
        }
    }
    fn canonical(&self, m: &str) -> String {
        let folded = fold(m);
        self.vocabulary
            .iter()
            .find(|s| fold(s) == folded)
            .cloned()
            .unwrap_or_else(|| m.to_string())
    }
    fn read_line(&self, line: &[u16], number: u64) -> Option<StateLine> {
        // Every form of the label needs a colon.
        if !line.contains(&0x3a) {
            return None;
        }
        if let Some(Some((s, e))) = self
            .known
            .as_ref()
            .and_then(|k| k.exec(line, 0))
            .map(|m| m.groups.first().copied().flatten())
        {
            let raw = string(&line[s..e]);
            return Some(StateLine {
                state: Some(self.canonical(&raw)),
                raw,
                line: number,
            });
        }
        if let Some(Some((s, e))) = self
            .unreadable
            .exec(line, 0)
            .map(|m| m.groups.first().copied().flatten())
        {
            let raw = &line[s..e];
            let raw = if raw.len() > ELIDE {
                format!("{}…", string(&raw[..ELIDE]))
            } else {
                string(raw)
            };
            return Some(StateLine {
                state: None,
                raw,
                line: number,
            });
        }
        None
    }
    /// The first state line anywhere in `lines`, read as [`Self::states_in`] reads one: for a
    /// document whose header holds none, the line it holds outside the header (eess bug 0120).
    pub fn first_state_anywhere<L: AsRef<[u16]>>(&self, lines: &[L]) -> Option<StateLine> {
        lines.iter().enumerate().find_map(|(i, line)| {
            let line = line.as_ref();
            let number = i as u64 + 1;
            if opens_h2(line) {
                let rest = &line[2..];
                let as_label = &rest[rest
                    .iter()
                    .position(|c| !js_space(*c))
                    .unwrap_or(rest.len())..];
                return self.read_line(as_label, number);
            }
            self.read_line(line, number)
        })
    }
    /// `statesIn`: every state line in the preamble and the first section.
    pub fn states_in<L: AsRef<[u16]>>(&self, g: &Grammar, lines: &[L]) -> Vec<StateLine> {
        let mut out = Vec::new();
        let mut seen_heading = 0;
        for (i, line) in lines.iter().enumerate() {
            let line = line.as_ref();
            let number = i as u64 + 1;
            if opens_h2(line) {
                // `headingAsLabel`: the heading without its `##` marker.
                let rest = &line[2..];
                let as_label = &rest[rest
                    .iter()
                    .position(|c| !js_space(*c))
                    .unwrap_or(rest.len())..];
                if let Some(found) = self.read_line(as_label, number) {
                    out.push(found);
                    continue;
                }
                if seen_heading == 0 && g.label_heading.test(line) {
                    continue;
                }
                seen_heading += 1;
                if seen_heading > 1 {
                    break;
                }
                continue;
            }
            if let Some(found) = self.read_line(line, number) {
                out.push(found);
            }
        }
        out
    }
}

pub struct Doc {
    pub rel: String,
    pub file: String,
    pub text: String,
    pub source: Text,
    /// Each line of `source`, where it is (finding 4547: each line was its own copy).
    lines: Vec<std::ops::Range<usize>>,
    /// Which lines the prose reading blanks (code and HTML blocks; `prose::prose_lines`).
    blank: Vec<bool>,
    /// What the lanes read of the document's tree: the tree, or what was read of it at load.
    tree: TreeReads,
    pub facts: prose::Facts,
}

/// A lane's declared marks, and the boxes a document holds as that lane reads them.
type BoxesByMarks = Vec<(Vec<(String, String)>, Vec<TaskBox>)>;

/// What a lane reads of a document's tree (finding 4547: a tree is about 60 times its text, and the
/// ledger command held every record's for the whole run).
enum TreeReads {
    /// The tree itself, read again by each lane (a held corpus's documents, whose lanes come later).
    Kept(Tree),
    /// What the lanes known at load read of it: the boxes by each lane's marks, and the lines of
    /// list items' paragraphs after their first (`continuesListItem`).
    Read {
        boxes: BoxesByMarks,
        continuations: HashSet<u64>,
    },
}

impl Doc {
    /// The document with its tree, for lanes not yet known.
    pub fn load(root_dir: &str, rel: String, text: String) -> Self {
        Self::load_with(root_dir, rel, text, None)
    }

    /// The document with what lanes with these marks read of its tree, and not the tree: a lane
    /// with other marks reads the text again (`boxes`).
    pub fn load_for(
        root_dir: &str,
        rel: String,
        text: String,
        marks: &[&[(String, String)]],
    ) -> Self {
        Self::load_with(root_dir, rel, text, Some(marks))
    }

    fn load_with(
        root_dir: &str,
        rel: String,
        text: String,
        marks: Option<&[&[(String, String)]]>,
    ) -> Self {
        let root = crate::parse::tree(&text);
        let source = units(&text);
        let copies: Vec<Text> = source.split(|c| *c == 0x0a).map(<[u16]>::to_vec).collect();
        let facts = match &root {
            Tree::Typed(node) => prose::facts(node, &copies),
            Tree::Value(value) => prose::facts(value, &copies),
        };
        let blank = prose::blanked(copies.len(), &facts, true);
        drop(copies);
        let mut lines = Vec::with_capacity(blank.len());
        let mut at = 0;
        for line in source.split(|c| *c == 0x0a) {
            lines.push(at..at + line.len());
            at += line.len() + 1;
        }
        let tree = match marks {
            None => TreeReads::Kept(root),
            Some(marks) => {
                let mut boxes: BoxesByMarks = Vec::new();
                for declared in marks {
                    if !boxes.iter().any(|(m, _)| m.as_slice() == *declared) {
                        let read = tree_boxes(&root, &source, &Marks::of(declared));
                        boxes.push((declared.to_vec(), read));
                    }
                }
                TreeReads::Read {
                    boxes,
                    continuations: tree_continuations(&root),
                }
            }
        };
        Self {
            file: format!("{root_dir}/{rel}"),
            rel,
            text,
            source,
            lines,
            blank,
            tree,
            facts,
        }
    }

    /// The document's lines, split at each `\n` (UTF-16).
    pub fn lines(&self) -> Vec<&[u16]> {
        self.lines.iter().map(|r| &self.source[r.clone()]).collect()
    }

    /// The prose reading's lines: a line of a code or HTML block is empty.
    pub fn prose(&self) -> Vec<&[u16]> {
        self.lines
            .iter()
            .zip(&self.blank)
            .map(|(r, blank)| {
                if *blank {
                    &[][..]
                } else {
                    &self.source[r.clone()]
                }
            })
            .collect()
    }

    /// The document's boxes as a lane with these marks reads them (`collectTaskItems`).
    pub fn boxes(&self, declared: &[(String, String)], marks: &Marks) -> Vec<TaskBox> {
        match &self.tree {
            TreeReads::Kept(root) => tree_boxes(root, &self.source, marks),
            TreeReads::Read { boxes, .. } => match boxes.iter().find(|(m, _)| m == declared) {
                Some((_, read)) => read.clone(),
                // Marks no lane known at load declared: the tree read again from the text.
                None => tree_boxes(&crate::parse::tree(&self.text), &self.source, marks),
            },
        }
    }

    pub fn base(&self) -> &str {
        self.rel.rsplit('/').next().unwrap_or(&self.rel)
    }
    /// `unterminatedFence`
    pub fn unterminated_fence(&self) -> Option<u64> {
        let end = self
            .source
            .iter()
            .rposition(|c| !js_space(*c))
            .map_or(0, |i| i + 1);
        let last_content_line = self.source[..end].iter().filter(|c| **c == 0x0a).count() + 1;
        self.facts
            .blocks
            .iter()
            .find(|(_, last, shape)| *shape == Shape::Unclosed && *last >= last_content_line)
            .map(|(first, _, _)| *first as u64)
    }
    /// `continuesListItem`: the lines after the first of each paragraph inside a list item.
    fn item_continuations(&self) -> HashSet<u64> {
        match &self.tree {
            TreeReads::Kept(root) => tree_continuations(root),
            TreeReads::Read { continuations, .. } => continuations.clone(),
        }
    }
}

/// `collectTaskItems` over a document's tree.
fn tree_boxes(root: &Tree, source: &[u16], marks: &Marks) -> Vec<TaskBox> {
    match root {
        Tree::Typed(node) => tasks::collect(node, source, marks),
        Tree::Value(value) => tasks::collect(value, source, marks),
    }
}

/// `continuesListItem`, read off a document's tree.
fn tree_continuations(root: &Tree) -> HashSet<u64> {
    match root {
        Tree::Typed(node) => item_continuations(node),
        Tree::Value(value) => item_continuations(value),
    }
}

/// `continuesListItem`, read off a tree.
fn item_continuations<N: MdNode>(root: &N) -> HashSet<u64> {
    fn visit<N: MdNode>(node: &N, in_item: bool, out: &mut HashSet<u64>) {
        if in_item && node.kind() == "paragraph" && node.has_position() {
            let start = node.at(At::StartLine).unwrap_or(0);
            let end = node.at(At::EndLine).unwrap_or(0);
            out.extend(start + 1..=end);
        }
        let inside = in_item || node.kind() == "listItem";
        for child in node.kids() {
            visit(child, inside, out);
        }
    }
    let mut out = HashSet::new();
    for child in root.kids() {
        visit(child, false, &mut out);
    }
    out
}

/// One lane's options, as `check-ledger.mjs` passes them to the preset.
#[derive(Clone)]
pub struct Lane {
    pub name: String,
    /// The lane's one root is `<dir>/**`.
    pub dir: String,
    pub done_folders: Vec<String>,
    pub board_files: Vec<String>,
    pub marks: Vec<(String, String)>,
    pub states: Vec<String>,
    pub terminal: Vec<String>,
    /// `labelNames`: the label a record's state is written under, then its aliases, trimmed
    /// (eess's gate: `["State"]`).
    pub labels: Vec<String>,
    /// `closeInPlace`: a terminal state outside a done-folder is no orphaned close.
    pub close_in_place: bool,
    /// `expectEmptyHeaders`: the header rule may examine no record.
    pub expect_empty_headers: bool,
    /// The words of the host that wrote the lane's options, which its findings are said in.
    pub words: Words,
}

/// The label eess's own lanes read, and every caller that names none.
pub fn default_labels() -> Vec<String> {
    vec!["State".to_string()]
}

impl Lane {
    /// `[...new Set([...states, ...terminalStates])]`
    pub fn known(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in self.states.iter().chain(&self.terminal) {
            if !out.contains(s) {
                out.push(s.clone());
            }
        }
        out
    }
    pub fn root(&self) -> String {
        format!("{}/**", self.dir)
    }
}

struct OtherLabel {
    label: String,
    line: u64,
    state: Option<String>,
    whole: Option<String>,
    continues_item: bool,
}

/// A header label's patterns: `stateMatcher(vocabulary, stateLabel([label]))`, `labelPattern(label)`.
type OtherPatterns = (Option<Re>, Re);

/// One pool thread's label patterns, compiled by that thread and on cache lines of its own (finding
/// 4621: patterns shared by every thread, compiled by one of them, sat among the memory that
/// thread kept allocating and freeing, and every other thread's reads of them waited on its
/// writes; made per rayon split instead, they were compiled again for most documents).
#[repr(align(128))]
struct ThreadPatterns(Mutex<HashMap<String, OtherPatterns>>);

/// What reading one lane's documents needs: made once a lane, before the threads read, and shared
/// by them (finding 4621: made per rayon split, it was made again for most documents).
pub struct Ctx<'a> {
    pub g: Grammar,
    pub lane: &'a Lane,
    pub known: Vec<String>,
    pub reader: StateReader,
    pub marks: Marks,
    /// `names`, and `labelsNamed(names)`: `` `State:` ``, or `` `State:` or `Status:` ``.
    names: Vec<String>,
    labels_named: String,
    /// Per label found in a header, the label's patterns, for each pool thread (by
    /// `rayon::current_thread_index`).
    other: Vec<ThreadPatterns>,
}

/// `labelsNamed`
pub fn labels_named(names: &[String]) -> String {
    names
        .iter()
        .map(|l| format!("`{l}:`"))
        .collect::<Vec<_>>()
        .join(" or ")
}

/// `listed`
fn listed(xs: &[String]) -> String {
    if xs.len() < 3 {
        xs.join(", and ")
    } else {
        format!(
            "{}, and {}",
            xs[..xs.len() - 1].join(", "),
            xs[xs.len() - 1]
        )
    }
}

/// What one document is, read under one lane.
pub struct DocLane {
    pub board: bool,
    pub all: Vec<StateLine>,
    pub terminal: bool,
    pub done: bool,
    pub boxes: Vec<TaskBox>,
    /// The header condition's findings for this document, and whether it carries a state line.
    pub header: Vec<V>,
    pub any_state_line: bool,
    /// Whether an open box of it is disposed as `deferred→<home>`.
    pub has_deferred_box: bool,
    pub deferred_lie: Option<V>,
}

/// What a state line says, folded: its state word, else the text after the label.
fn said(t: &StateLine) -> String {
    fold(t.state.as_deref().unwrap_or(&t.raw))
}

impl<'a> Ctx<'a> {
    pub fn new(lane: &'a Lane) -> Self {
        let known = lane.known();
        let names: Vec<&str> = lane.labels.iter().map(String::as_str).collect();
        Self {
            g: Grammar::new(),
            reader: StateReader::new(&known, &names),
            marks: Marks::of(&lane.marks),
            known,
            labels_named: labels_named(&lane.labels),
            names: lane.labels.clone(),
            lane,
            other: (0..eess_kernel::pool::threads().max(1))
                .map(|_| ThreadPatterns(Mutex::new(HashMap::new())))
                .collect(),
        }
    }

    /// This thread's label patterns: a thread outside the pool, or of another pool, shares a
    /// slot, which its lock keeps correct.
    fn thread_patterns(&self) -> &Mutex<HashMap<String, OtherPatterns>> {
        let at = rayon::current_thread_index().unwrap_or(0) % self.other.len().max(1);
        &self.other[at].0
    }

    /// Whether a label is one of the labels in force (`read.has(label.toLowerCase())`).
    fn reads(&self, label: &str) -> bool {
        let lower = label.to_lowercase();
        self.names.iter().any(|n| n.to_lowercase() == lower)
    }

    fn whole_of(&self, value: &str) -> Option<String> {
        let folded = fold(value);
        self.known.iter().find(|v| fold(v) == folded).cloned()
    }

    /// `statesUnderAnotherLabel`
    fn states_under_another_label(&self, doc: &Doc) -> Vec<OtherLabel> {
        let mut out = Vec::new();
        let mut continuations: Option<HashSet<u64>> = None;
        let mut seen_heading = 0;
        for (i, line) in doc.prose().into_iter().enumerate() {
            let number = i as u64 + 1;
            if opens_h2(line) {
                let field = if seen_heading == 0 {
                    self.g.label_heading.exec(line, 0)
                } else {
                    None
                };
                if let Some(m) = field {
                    let group = |k: usize| {
                        m.groups
                            .get(k)
                            .copied()
                            .flatten()
                            .map_or(String::new(), |(s, e)| string(&line[s..e]))
                    };
                    let (label, value) = (group(0), group(1));
                    let label = crate::re::trim_str(&label).to_string();
                    let state = self.whole_of(&value);
                    let whole = self.whole_of(&self.g.comparable(&units(&value)));
                    if !self.reads(&label) && (state.is_some() || whole.is_some()) {
                        out.push(OtherLabel {
                            label,
                            state,
                            whole,
                            line: number,
                            continues_item: false,
                        });
                    }
                    continue;
                }
                seen_heading += 1;
                if seen_heading > 1 {
                    break;
                }
                continue;
            }
            if !line.contains(&0x3a) {
                continue;
            }
            let wrapped = self.g.wrapped_label_of(line);
            let found = match &wrapped {
                Some(w) => Some(w.clone()),
                None => self
                    .g
                    .plain_label
                    .exec(line, 0)
                    .and_then(|m| m.groups.first().copied().flatten())
                    .map(|(s, e)| string(&line[s..e])),
            };
            let Some(found) = found else { continue };
            let found = crate::re::trim_str(&found).to_string();
            if found.is_empty() || self.reads(&found) {
                continue;
            }
            let mut mine = self
                .thread_patterns()
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let (matcher, opens) = mine.entry(found.clone()).or_insert_with(|| {
                (
                    state_matcher(&self.known, &state_label(&[found.as_str()])),
                    Re::built(&label_pattern(&found), "i"),
                )
            });
            let Some(Some((s, e))) = matcher
                .as_ref()
                .and_then(|m| m.exec(line, 0))
                .map(|m| m.groups.first().copied().flatten())
            else {
                continue;
            };
            let opened = opens.exec(line, 0).map_or(line.len(), |m| m.end - m.start);
            let value = self.g.comparable(&line[opened.min(line.len())..]);
            let continues_item = wrapped.is_none()
                && continuations
                    .get_or_insert_with(|| doc.item_continuations())
                    .contains(&number);
            out.push(OtherLabel {
                label: found,
                state: Some(string(&line[s..e])),
                whole: self.whole_of(&value),
                line: number,
                continues_item,
            });
        }
        out
    }

    /// The state lines of the header disagree: the line that differs from the first, with a
    /// remedy that names a line that may be prose opening with the label.
    fn states_disagree(&self, doc: &Doc, all: &[StateLine], differs: &StateLine) -> V {
        let times = if all.len() == 2 {
            "twice".to_string()
        } else {
            format!("{} times", all.len())
        };
        let given: Vec<String> = all
            .iter()
            .map(|t| format!("line {} '{}'", t.line, t.raw))
            .collect();
        // A line whose value is no state word may be prose that opens with the label.
        let prose: Vec<&StateLine> = all.iter().filter(|t| t.state.is_none()).collect();
        let one = prose.len() == 1;
        let suggestion = if prose.is_empty() {
            "Keep the one state the record means, and delete or correct the others.".to_string()
        } else {
            format!(
                "If {} {} not this record's state, reword {} so {} not open with {}; otherwise keep the one state the record means.",
                prose
                    .iter()
                    .map(|t| format!("line {}", t.line))
                    .collect::<Vec<_>>()
                    .join(" and "),
                if one { "is" } else { "are" },
                if one { "it" } else { "them" },
                if one { "it does" } else { "they do" },
                self.labels_named
            )
        };
        V::plain(
            crate::rule_ids::ledger::STATES_DISAGREE,
            &doc.rel,
            &doc.file,
            differs.line,
            format!(
                "{} is given {times} ({}); keep one. A record whose state disagrees with itself cannot be placed.",
                self.names.join(" or "),
                given.join(", ")
            ),
        )
        .why(
            Some("a record read by its first state passes whatever its second one says"),
            Some(suggestion),
        )
    }

    /// `statesUnderAnotherLabel`: a label of the header that is not the state's holds a state
    /// word other than the record's (`found`).
    fn another_label_disagrees(&self, doc: &Doc, found: &StateLine) -> Option<V> {
        let others: Vec<OtherLabel> = self
            .states_under_another_label(doc)
            .into_iter()
            .filter(|o| {
                !o.continues_item && o.whole.as_deref().is_some_and(|w| fold(w) != said(found))
            })
            .collect();
        let other = others.first()?;
        let held = listed(
            &others
                .iter()
                .map(|o| {
                    format!(
                        "`{}:` holds '{}' (line {})",
                        o.label,
                        o.whole.as_deref().unwrap_or_default(),
                        o.line
                    )
                })
                .collect::<Vec<_>>(),
        );
        let suggestion = if others.len() == 1 {
            format!(
                "If `{}:` is this record's state, keep one of the two lines (pass aliases: ['{}'] to read it); if it is not, reword line {} so its value is not a state word.",
                other.label, other.label, other.line
            )
        } else {
            format!(
                "If one of these labels is this record's state, keep one state line (pass that label in aliases to read it); reword {} where a value is not this record's state.",
                listed(
                    &others
                        .iter()
                        .map(|o| format!("line {}", o.line))
                        .collect::<Vec<_>>()
                )
            )
        };
        Some(
            V::plain(
                crate::rule_ids::ledger::STATES_DISAGREE,
                &doc.rel,
                &doc.file,
                other.line,
                format!(
                    "{} is '{}' (line {}), but the header's {held}, {} from the vocabulary. A record whose state disagrees with itself cannot be placed.",
                    self.names.join(" or "),
                    found.raw,
                    found.line,
                    if others.len() == 1 {
                        "a state"
                    } else {
                        "states"
                    }
                ),
            )
            .why(
                Some("a record read by one label passes whatever another label in its header says"),
                Some(suggestion),
            ),
        )
    }

    /// `headerStateViolation`
    fn header_state_violation(
        &self,
        doc: &Doc,
        all: &[StateLine],
        in_done_folder: bool,
        terminal: bool,
    ) -> Option<V> {
        let found = all.first()?;
        let v = |rule: &str,
                 line: u64,
                 message: String,
                 because: &str,
                 suggestion: Option<String>| {
            Some(V::plain(rule, &doc.rel, &doc.file, line, message).why(Some(because), suggestion))
        };
        if let Some(differs) = all.iter().find(|t| said(t) != said(found)) {
            return Some(self.states_disagree(doc, all, differs));
        }
        let Some(state) = &found.state else {
            return v(
                crate::rule_ids::ledger::UNKNOWN_STATE,
                found.line,
                format!(
                    "State: {} is not a state this corpus declares — expected one of {}. An unreadable state cannot be checked against its folder, so it is reported rather than skipped.",
                    found.raw,
                    self.known.join(", ")
                ),
                "a state nobody can read is a check that silently stops running",
                None,
            );
        };
        if let Some(finding) = self.another_label_disagrees(doc, found) {
            return Some(finding);
        }
        if in_done_folder && !terminal {
            return v(
                crate::rule_ids::ledger::STATE_FOLDER_MISMATCH,
                found.line,
                format!(
                    "State: {state} but filed in a done-folder — move it back to the active lane or close it out."
                ),
                "a done-folder item marked as not-done is a silent placement corruption",
                None,
            );
        }
        if !in_done_folder && terminal && !self.lane.close_in_place {
            return v(
                crate::rule_ids::ledger::STATE_FOLDER_MISMATCH,
                found.line,
                format!(
                    "State: {state} but not in a done-folder — the move-to-done was never made (orphaned close)."
                ),
                "a done item left in an active lane is an orphaned post-merge move",
                None,
            );
        }
        None
    }

    /// `deferredNoneLieViolation`
    fn deferred_none_lie(&self, doc: &Doc) -> Option<V> {
        for (i, raw) in doc.prose().into_iter().enumerate() {
            if raw.iter().find(|c| !js_space(**c)) == Some(&0x3e) {
                continue;
            }
            let Some(m) = self.g.deferred_summary.exec(raw, 0) else {
                continue;
            };
            let Some((s, e)) = m.groups.first().copied().flatten() else {
                continue;
            };
            if self.g.none_word.test(trim(&raw[s..e])) {
                return Some(V::plain(crate::rule_ids::ledger::DEFERRED_NONE_LIE, &doc.rel, &doc.file, i as u64 + 1, "'deferred: none' contradicts a box disposed as deferred→<home>".to_string()).why(Some("the out-loud summary must reconcile with the box states, not override them"), None));
            }
        }
        None
    }

    /// A record whose header (the preamble and its first section) holds no state line, and which
    /// holds one further down: a finding that names where (eess bug 0120, the owner's decision in
    /// finding 6076; stock 8595143 read no state and said nothing, so its folder went unchecked).
    fn state_outside_header(&self, doc: &Doc) -> Option<V> {
        let found = self.reader.first_state_anywhere(&doc.prose())?;
        let named = &self.labels_named;
        Some(V::plain(
            crate::rule_ids::ledger::STATE_OUTSIDE_HEADER,
            &doc.rel,
            &doc.file,
            found.line,
            format!(
                "this document's header (the preamble and the first section, where the state is read) has no {named} line, and line {} has one — so no state is read and its folder is not checked",
                found.line
            ),
        ).why(
            Some("a record whose state is never read passes the state/folder check with nothing checked"),
            Some(format!("If line {} is this record's state, move it into the header, above the second `##` heading; if it is not (an option's or an example's), add the record's own {named} line to the header. If this document is not a record, list it in boardFiles.", found.line)),
        ))
    }

    /// What the header of a record (not a board) says of its state: the findings, and whether
    /// it holds a state line anywhere, read or not (under another label, after a fence that
    /// never closes, or inside code).
    fn header_findings(
        &self,
        doc: &Doc,
        all: &[StateLine],
        in_done_folder: bool,
        terminal: bool,
    ) -> (Vec<V>, bool) {
        let mut header = Vec::new();
        let read = !all.is_empty();
        let mut any_state_line = read;
        if !read
            && let Some(o) = self
                .states_under_another_label(doc)
                .into_iter()
                .find(|o| o.state.is_some())
        {
            any_state_line = true;
            header.push(V::plain(
                    crate::rule_ids::ledger::STATE_UNDER_ANOTHER_LABEL,
                    &doc.rel,
                    &doc.file,
                    o.line,
                    format!(
                        "this record has no {} line, and its header's `{}:` holds {}, a state from the vocabulary — so no state is read and its folder is not checked",
                        self.labels_named,
                        o.label,
                        o.state.clone().unwrap_or_default()
                    ),
                ).why(
                    Some("a record whose state is never read passes the state/folder check with nothing checked"),
                    Some(format!("If `{}:` is this record's state, pass aliases: ['{}'] (or label: '{}'). If it is not, add a {} line, or list this document in boardFiles if it is not a record.", o.label, o.label, o.label, self.labels_named)),
                ));
        }
        if let Some(line) = doc.unterminated_fence() {
            if !self.reader.states_in(&self.g, &doc.lines()).is_empty() {
                any_state_line = true;
            }
            header.push(V::plain(
                crate::rule_ids::ledger::UNTERMINATED_FENCE,
                &doc.rel,
                &doc.file,
                line,
                "a fenced code block opened here never closes, so by CommonMark everything after it is code — no State: line or task box below it can be read".to_string(),
            ).why(
                Some("a record the gate cannot read would pass with nothing checked"),
                Some("close the fence where the example ends — above the State: line — with a line of at least as many backticks or tildes as opened it".to_string()),
            ));
        } else if !read {
            // `stateInCodeViolation`: a `##` line inside code is not a heading.
            let raw: Vec<&[u16]> = doc
                .lines()
                .into_iter()
                .zip(doc.prose())
                .map(|(line, prose)| {
                    if opens_h2(line) && prose != line {
                        &[][..]
                    } else {
                        line
                    }
                })
                .collect();
            if let Some(hidden) = self.reader.states_in(&self.g, &raw).first() {
                any_state_line = true;
                header.push(V::plain(
                    crate::rule_ids::ledger::STATE_IN_CODE,
                    &doc.rel,
                    &doc.file,
                    hidden.line,
                    "the header has a State: line only inside a code block, and this is the first — read as code it states nothing, so its boxes are not checked".to_string(),
                ).why(
                    Some("a record the gate cannot read would pass with nothing checked"),
                    Some("write the record's own State: line as prose in the header — if this is it, remove its indent or move it out of the fence; if it is an example, keep it and add the real line; if this document is not a record, list it in boardFiles".to_string()),
                ));
            } else if !any_state_line && let Some(outside) = self.state_outside_header(doc) {
                any_state_line = true;
                header.push(outside);
            }
        }
        header.extend(self.header_state_violation(doc, all, in_done_folder, terminal));
        (header, any_state_line)
    }

    /// Everything the preset reads off one document.
    pub fn analyse(&self, doc: &Doc) -> DocLane {
        let lane = self.lane;
        let all = self.reader.states_in(&self.g, &doc.prose());
        let terminal = all
            .first()
            .and_then(|f| f.state.as_deref())
            .is_some_and(|s| lane.terminal.iter().any(|t| fold(t) == fold(s)));
        let slashed = format!("/{}", doc.rel);
        let in_done_folder = lane
            .done_folders
            .iter()
            .any(|seg| slashed.contains(seg.as_str()));
        let done = in_done_folder || terminal;
        let boxes = doc.boxes(&lane.marks, &self.marks);
        let board = lane.board_files.iter().any(|b| b == doc.base());

        let (header, any_state_line) = if board {
            (Vec::new(), false)
        } else {
            self.header_findings(doc, &all, in_done_folder, terminal)
        };

        let has_deferred_box = boxes
            .iter()
            .any(|b| b.state == "open" && self.g.is_deferred(&b.text));
        let deferred_lie = if done && has_deferred_box {
            self.deferred_none_lie(doc)
        } else {
            None
        };
        DocLane {
            board,
            all,
            terminal,
            done,
            boxes,
            header,
            any_state_line,
            has_deferred_box,
            deferred_lie,
        }
    }
}

/// `ledgerStats`
#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub scanned: u64,
    pub with_readable_state: u64,
    pub unreadable_state: u64,
    pub done_items: u64,
}

pub fn stats(read: &[DocLane]) -> Stats {
    let mut s = Stats::default();
    for d in read.iter().filter(|d| !d.board) {
        s.scanned += 1;
        match d.all.first() {
            Some(f) if f.state.is_some() => s.with_readable_state += 1,
            Some(_) => s.unreadable_state += 1,
            None => {}
        }
        if d.done {
            s.done_items += 1;
        }
    }
    s
}

pub(crate) const NOT_A_BOX: &str =
    "If it is not a box, write the bracket escaped (`\\[`) or in inline code.";

fn list_lines(lines: &[u64]) -> String {
    let s: Vec<String> = lines.iter().map(u64::to_string).collect();
    if s.len() <= 1 {
        s.first().cloned().unwrap_or_default()
    } else {
        format!("{} and {}", s[..s.len() - 1].join(", "), s[s.len() - 1])
    }
}

/// `unreadFindings` (builders/box-mark-findings.ts)
fn unread_findings(boxes: &[(&Doc, &TaskBox)], examined_nothing: bool, words: &Words) -> Vec<V> {
    let why = if examined_nothing {
        " They are why this rule examined nothing."
    } else {
        ""
    };
    let mut out = Vec::new();
    let mut groups: Vec<BoxGroup> = Vec::new();
    for (doc, b) in boxes {
        if b.state == "malformed" {
            out.push(V {
                rule: "md/malformed-box".to_string(),
                rule_id: Some("md/malformed-box".to_string()),
                element: format!("{}:{}", doc.rel, b.line),
                file: doc.file.clone(),
                line: b.line,
                message: format!("this box reads like a box (mark `{}`), but GFM does not read it as one, so it is neither open nor done.{why}", b.mark),
                suggestion: Some(format!(
                    "Write the mark you meant as `[{}]` followed by a space and the item's text{}. Write `[x]` only if the work is done. {NOT_A_BOX} A template's blank box (an issue or PR checklist) is given text, or left out of the rule's selection by its own predicates.",
                    b.mark,
                    if matches!(b.mark.as_str(), " " | "x" | "X") { "" } else { ", and declare it if it is not GFM's" }
                )),
                bypass: true,
                ..V::default()
            });
            continue;
        }
        let key = (doc.rel.clone(), b.mark.clone());
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, g)) => g.push((doc, b)),
            None => groups.push((key, vec![(doc, b)])),
        }
    }
    for (_, group) in groups {
        let (doc, first) = group[0];
        let lines: Vec<u64> = group.iter().map(|(_, b)| b.line).collect();
        let one = group.len() == 1;
        let count = if one {
            "1 box, line".to_string()
        } else {
            format!("{} boxes, lines", group.len())
        };
        out.push(V {
            rule: "md/undeclared-box-mark".to_string(),
            rule_id: Some("md/undeclared-box-mark".to_string()),
            element: format!("{} [{}]", doc.rel, first.mark),
            file: doc.file.clone(),
            line: first.line,
            message: format!(
                "`[{}]` is not a box mark this rule was told about ({count} {}), so {} neither open nor done and no rule can judge {}.{why}",
                first.mark,
                list_lines(&lines),
                if one { "it is" } else { "they are" },
                if one { "it" } else { "them" }
            ),
            suggestion: Some(undeclared_mark_remedy(&first.mark, words)),
            bypass: true,
            ..V::default()
        });
    }
    out
}

/// What to do about boxes marked `mark`, which no rule was told of.
pub(crate) fn undeclared_mark_remedy(mark: &str, words: &Words) -> String {
    format!(
        "Declare the state it means in the rule's `marks`, passed to {}() or {}(): {} if the work is not finished (in a closed record an open box then needs a disposition), {} only if it is, or {} only if it never blocks a close in any record: it then leaves every close rule for good, so never for unfinished work. Or rewrite each box as `[ ]`, or `[x]` if done. {NOT_A_BOX}",
        words.step("taskItems"),
        words.step("honestyAtClose"),
        words.entry(mark, "open"),
        words.text("done"),
        words.text("unjudged")
    )
}

pub const HEADER_RULE: &str =
    "that is not a board file should have a readable State: line that matches its folder";
pub const SILENT_RULE: &str = "that are open and belongs to a done item should carry a disposition token (done-otherwise / deferred→<home> / dropped-on-purpose / validation-owed)";
pub const DEFERRED_RULE: &str = "that is a done item and carries a box disposed as deferred→<home> should not summarize deferrals as 'none' while a box is deferred→<home>";
/// Each of them in words, and by the id of its findings: what its entry in a run's report names it by.
const HEADER: (&str, &str) = (HEADER_RULE, crate::rule_ids::ledger::NO_READABLE_STATE);
const SILENT: (&str, &str) = (SILENT_RULE, crate::rule_ids::ledger::SILENT_OPEN_BOX);
const DEFERRED: (&str, &str) = (DEFERRED_RULE, crate::rule_ids::ledger::DEFERRED_NONE_LIE);

/// `honestyAtClose(corpus, { …lane, report: 'return' })`
pub fn honesty_at_close(
    g: &Grammar,
    lane: &Lane,
    docs: &[&Doc],
    read: &[DocLane],
    texts: &dyn Fn(&str) -> Option<String>,
    stderr: &mut crate::ledger_findings::Writes,
) -> Receipt {
    kernel::evidence_gate(honesty_at_close_receipt(g, lane, docs, read, texts, stderr)).0
}

/// What `honestyAtClose` hands `finishPreset`: the merged receipt of its three rules, ungated (or
/// the header rule's alone, for a corpus that loaded no document).
pub fn honesty_at_close_receipt(
    g: &Grammar,
    lane: &Lane,
    docs: &[&Doc],
    read: &[DocLane],
    texts: &dyn Fn(&str) -> Option<String>,
    stderr: &mut crate::ledger_findings::Writes,
) -> Receipt {
    let named = labels_named(&lane.labels);
    // The three rules are the preset's, so no author gives one an id. In TypeScript the published sentence stands (bug 0955).
    let words = match lane.words.language() {
        Language::TypeScript => lane.words.clone(),
        Language::Python => lane.words.clone().of_preset("honestyAtClose"),
    };
    let free = |description: &'static str, expect_empty: bool| Rule {
        words: &words,
        description,
        id: None,
        expect_empty,
        asserts_cardinality: false,
        because: None,
        suggestion: None,
    };

    // The header rule: every document that is not a board file.
    let records: Vec<usize> = (0..docs.len()).filter(|i| !read[*i].board).collect();
    let mut found: Vec<V> = records
        .iter()
        .flat_map(|i| read[*i].header.iter().cloned())
        .collect();
    if let Some(first) = records.first()
        && !records.iter().any(|i| read[*i].any_state_line)
    {
        found.push(V::plain(
                crate::rule_ids::ledger::NO_READABLE_STATE,
                &docs[*first].rel,
                &docs[*first].file,
                1,
                format!("none of the {} documents this call examined has a {named} line in its header, so no state was read and the state/folder check ran on none of them", records.len()),
            ).why(
                Some("a call whose state is never read passes the placement check with nothing checked"),
                Some(format!("If these documents are not records (drafts, extractions), narrow the corpus passed to this call to the folders that hold records, or pass `ignore`. If they are records, pass the label they write their state under (labels read now: {named}). A heading such as `## Status: Done` is read under the labels in force; if your records use one, pass that label.")),
            ));
    }
    let collected = Receipt {
        source_empty: records.is_empty() && docs.is_empty(),
        ..Receipt::of_rule(found, HEADER, (records.len(), docs.len()), "documents")
    };
    let header = kernel::violations(
        &free(HEADER_RULE, lane.expect_empty_headers),
        collected,
        texts,
        stderr,
    );
    if docs.is_empty() {
        return header;
    }

    // The silent-open-box rule: open boxes of done items, and the unread boxes in its reach.
    let mut silent: Vec<V> = Vec::new();
    let mut examined = 0;
    let boxes = read.iter().map(|d| d.boxes.len()).sum();
    let mut reached: Vec<(&Doc, &TaskBox)> = Vec::new();
    for (doc, d) in docs.iter().zip(read) {
        if !d.done {
            continue;
        }
        for b in &d.boxes {
            match b.state.as_str() {
                "open" => {
                    examined += 1;
                    if !g.is_disposed(&b.text) {
                        silent.push(V::plain(
                            crate::rule_ids::ledger::SILENT_OPEN_BOX,
                            &doc.rel,
                            &doc.file,
                            b.line,
                            "unchecked box with no disposition (done-otherwise / deferred→<home> / dropped-on-purpose / validation-owed)".to_string(),
                        ).why(Some("silence is not 'nothing deferred' — a done-item with a silently-open box has lost scope"), None));
                    }
                }
                "undeclared" | "malformed" => reached.push((doc, b)),
                _ => {}
            }
        }
    }
    silent.extend(unread_findings(&reached, examined == 0, &lane.words));
    let silent = kernel::violations(
        &free(SILENT_RULE, examined == 0),
        Receipt::of_rule(silent, SILENT, (examined, boxes), "task items"),
        texts,
        stderr,
    );

    // The deferred-none rule: done items carrying a box disposed as deferred.
    let selected: Vec<&DocLane> = read
        .iter()
        .filter(|d| d.done && d.has_deferred_box)
        .collect();
    let lies: Vec<V> = selected
        .iter()
        .filter_map(|d| d.deferred_lie.clone())
        .collect();
    let deferred = kernel::violations(
        &free(DEFERRED_RULE, selected.is_empty()),
        Receipt::of_rule(lies, DEFERRED, (selected.len(), docs.len()), "documents"),
        texts,
        stderr,
    );

    kernel::merge(vec![header, silent, deferred], &lane.words).0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(marks: &[(&str, &str)]) -> Lane {
        Lane {
            name: "plans".into(),
            dir: "work/plans".into(),
            done_folders: vec!["/completed/".into()],
            board_files: Vec::new(),
            marks: marks
                .iter()
                .map(|(m, s)| ((*m).to_string(), (*s).to_string()))
                .collect(),
            states: vec!["open".into(), "done".into()],
            terminal: vec!["done".into()],
            labels: vec!["State".into()],
            close_in_place: false,
            expect_empty_headers: false,
            words: Words::default(),
        }
    }

    /// A document loaded for its lanes (no tree kept, lines as ranges) reads as the one that keeps
    /// its tree: the same lines, prose, boxes and findings, and a lane with marks it was not loaded
    /// for reads the text again (finding 4547).
    #[test]
    fn a_document_loaded_for_its_lanes_reads_as_one_that_keeps_its_tree() {
        let text = "# Plan\n\n**State:** open\n\n## Tasks\n\n- [x] done\n- [ ] open\n- [~] waiting\n  more of it\n\n```\n**State:** done\n- [ ] in code\n```\n\n<div>\nState: open\n</div>\n\n> - [ ] quoted\n\n- a\n  continued\n";
        let declared = [("~", "open")];
        let (with, other) = (lane(&declared), lane(&[]));
        let kept = Doc::load("/r", "work/plans/p.md".into(), text.into());
        let marks: [&[(String, String)]; 1] = [&with.marks];
        let read = Doc::load_for("/r", "work/plans/p.md".into(), text.into(), &marks);
        let copies: Vec<Text> = units(text)
            .split(|c| *c == 0x0a)
            .map(<[u16]>::to_vec)
            .collect();
        let facts = prose::facts(&crate::parse::parse(text), &copies);
        let prose = prose::prose_lines(&copies, &facts, true);
        for doc in [&kept, &read] {
            assert_eq!(
                doc.lines(),
                copies.iter().map(Vec::as_slice).collect::<Vec<_>>()
            );
            assert_eq!(
                doc.prose(),
                prose.iter().map(Vec::as_slice).collect::<Vec<_>>()
            );
        }
        assert_eq!(kept.item_continuations(), read.item_continuations());
        assert!(!read.item_continuations().is_empty());
        for lane in [&with, &other] {
            let ctx = Ctx::new(lane);
            let (a, b) = (ctx.analyse(&kept), ctx.analyse(&read));
            assert_eq!(format!("{:?}", a.boxes), format!("{:?}", b.boxes));
            assert_eq!(format!("{:?}", a.all), format!("{:?}", b.all));
            assert_eq!(format!("{:?}", a.header), format!("{:?}", b.header));
            assert!(!a.boxes.is_empty());
        }
        let boxes = |l: &Lane| Ctx::new(l).analyse(&read).boxes;
        assert_ne!(
            format!("{:?}", boxes(&with)),
            format!("{:?}", boxes(&other)),
            "the marks change what is read"
        );
    }

    /// eess bug 0120 (the owner's decision in finding 6076, finding 6089): a record whose header
    /// (the preamble and its first section) holds no state line, and which holds one further down,
    /// is a finding that names where; a document with no state line anywhere is still silent.
    /// Stock 8595143 read no state and said nothing.
    #[test]
    fn a_state_line_outside_the_header_is_a_finding_that_names_it() {
        let lane = Lane {
            states: vec!["Draft".into(), "Done".into()],
            terminal: vec!["Done".into()],
            ..lane(&[])
        };
        let ctx = Ctx::new(&lane);
        let outside = "# T\n\n## Problem\n\nsomething\n\n## Status\n\n- **State:** Done\n\n## Verify\n\n- [ ] undisposed\n";
        let doc = Doc::load("/r", "work/plans/completed/t.md".into(), outside.into());
        let read = ctx.analyse(&doc);
        assert!(read.all.is_empty());
        assert!(read.any_state_line);
        let found: Vec<(&str, u64, &str)> = read
            .header
            .iter()
            .map(|v| (v.rule.as_str(), v.line, v.message.as_str()))
            .collect();
        assert_eq!(
            found,
            [(
                crate::rule_ids::ledger::STATE_OUTSIDE_HEADER,
                9,
                "this document's header (the preamble and the first section, where the state is read) has no `State:` line, and line 9 has one — so no state is read and its folder is not checked"
            )]
        );
        // A README with no state line anywhere, and a record whose state is in its header.
        for text in [
            "# Notes\n\n## About\n\nplain prose\n\n## More\n\nState of the art.\n",
            "# T\n\n**State:** Done\n\n## Notes\n\n## Later\n\n- **State:** Draft\n",
        ] {
            let doc = Doc::load("/r", "work/plans/completed/n.md".into(), text.into());
            let header = ctx.analyse(&doc).header;
            assert!(
                header
                    .iter()
                    .all(|v| v.rule != crate::rule_ids::ledger::STATE_OUTSIDE_HEADER),
                "{text}"
            );
        }
    }
}

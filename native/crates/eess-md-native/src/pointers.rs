//! The pointer rule (`pointers(c).that().areLive().should().resolve()`), copied from the
//! md-pointers crate: `extractPointers` and `pointerResolves`. Here it reads the documents the gate
//! already parsed, and its findings pass `applyFilters` (the `eess-exclude` waivers).
use std::collections::{HashMap, HashSet};

use markdown::mdast::Node;
use serde_json::{Value, json};

use crate::World;
use crate::findings::Ctx;

const CODE_EXT: &str =
    "ts|tsx|js|mjs|cjs|vue|json|sql|sh|ya?ml|groovy|java|kt|kts|cs|py|rb|go|rs|php";

// ---------- extraction (`extractPointers`) ----------

#[derive(Clone)]
pub struct Pointer {
    pub path: String,
    pub start_line: f64,
    pub end_line: f64,
    pub raw: String,
    pub line: usize,
    pub path_start: usize,
    pub path_end: usize,
}

/// [`extract_pointers`] of a document: its tree is read only when a line may hold a pointer.
pub fn pointers_of(doc: &crate::links::Doc) -> Vec<Pointer> {
    if !doc.text.split('\n').any(|l| may_hold_pointer(l.as_bytes())) {
        return Vec::new();
    }
    extract_pointers(&doc.text, &doc.root())
}

/// `extractPointers(text, root)`: every pointer outside a code block, in order.
pub fn extract_pointers(text: &str, root: &Node) -> Vec<Pointer> {
    if !text.split('\n').any(|l| may_hold_pointer(l.as_bytes())) {
        return Vec::new();
    }
    static RE: std::sync::OnceLock<regress::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        let pattern = format!(r"([A-Za-z0-9_./\[\]-]+\.(?:{CODE_EXT})):(\d+)(?:-(\d+))?");
        #[expect(
            clippy::expect_used,
            reason = "built from the constant CODE_EXT: it compiles"
        )]
        regress::Regex::new(&pattern).expect("pointer pattern")
    });
    let mut ranges = Vec::new();
    code_ranges(root, &mut ranges);
    extract(text, &ranges, re)
}

/// `[start.line, end.line]` of every `code` node, at any depth.
fn code_ranges(node: &Node, out: &mut Vec<(usize, usize)>) {
    if let Node::Code(code) = node
        && let Some(p) = &code.position
    {
        out.push((p.start.line, p.end.line));
    }
    if let Some(children) = node.children() {
        for child in children {
            code_ranges(child, out);
        }
    }
}

fn utf16_len(s: &str) -> usize {
    if s.is_ascii() {
        s.len()
    } else {
        s.encode_utf16().count()
    }
}

/// A pointer holds a lower-case letter (its extension's last), a colon, a digit, in a row.
fn may_hold_pointer(line: &[u8]) -> bool {
    line.windows(3)
        .any(|w| w[1] == b':' && w[0].is_ascii_lowercase() && w[2].is_ascii_digit())
}

fn extract(text: &str, ranges: &[(usize, usize)], re: &regress::Regex) -> Vec<Pointer> {
    let mut out = Vec::new();
    let mut line_start = 0usize; // in UTF-16 units, as a JavaScript string counts
    for (i, line_text) in text.split('\n').enumerate() {
        let line_no = i + 1;
        let units = utf16_len(line_text);
        // A pointer needs a colon; most lines have none.
        if may_hold_pointer(line_text.as_bytes())
            && !ranges.iter().any(|(s, e)| line_no >= *s && line_no <= *e)
        {
            for m in re.find_iter(line_text) {
                let (Some(path), Some(start)) = (m.group(1), m.group(2)) else {
                    continue;
                };
                let path_text = &line_text[path];
                let start_line: f64 = line_text[start].parse().unwrap_or(f64::NAN);
                let end_line = m
                    .group(3)
                    .map_or(start_line, |r| line_text[r].parse().unwrap_or(f64::NAN));
                let path_start = line_start + utf16_len(&line_text[..m.start()]);
                out.push(Pointer {
                    path: path_text.to_string(),
                    start_line,
                    end_line,
                    raw: line_text[m.range()].to_string(),
                    line: line_no,
                    path_start,
                    path_end: path_start + path_text.len(),
                });
            }
        }
        line_start += units + 1;
    }
    out
}

// ---------- judging (`pointerResolves`, `citedPaths`, `pathSuffixIndex`) ----------

enum Match<'a> {
    Exact(&'a str),
    Unique(&'a str),
    Ambiguous(Vec<&'a str>),
    None,
}

struct SuffixIndex<'a> {
    all: HashSet<&'a str>,
    by_last: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> SuffixIndex<'a> {
    fn new(paths: &'a [String]) -> Self {
        let mut all = HashSet::with_capacity(paths.len());
        let mut by_last: HashMap<&str, Vec<&str>> = HashMap::new();
        for rel in paths {
            if all.insert(rel.as_str()) {
                let seg = rel.rsplit('/').next().unwrap_or(rel);
                by_last.entry(seg).or_default().push(rel);
            }
        }
        Self { all, by_last }
    }
    fn resolve(&self, wanted: &str) -> Match<'a> {
        if let Some(found) = self.all.get(wanted) {
            return Match::Exact(found);
        }
        let seg = wanted.rsplit('/').next().unwrap_or(wanted);
        let tail = format!("/{wanted}");
        let matches: Vec<&str> = self
            .by_last
            .get(seg)
            .map(|l| l.iter().copied().filter(|f| f.ends_with(&tail)).collect())
            .unwrap_or_default();
        match matches.len() {
            0 => Match::None,
            1 => Match::Unique(matches[0]),
            _ => Match::Ambiguous(matches),
        }
    }
}

/// `citedPaths(corpus, 'suffix').classify(path)`: a repository path a reference cites.
pub enum Cited {
    Resolved(String),
    Ambiguous(Vec<String>),
    Broken,
}

/// `pathSuffixIndex(corpus.fileIndex)`, for the builder layer.
pub struct PathIndex<'a>(SuffixIndex<'a>);

impl<'a> PathIndex<'a> {
    pub fn new(files: &'a [String]) -> Self {
        PathIndex(SuffixIndex::new(files))
    }
    /// `pathSuffixIndex(…).resolve(wanted)`: `Ok(file)` for the exact path, `Err(files)` for every
    /// file whose path ends with `/wanted` (one: the unique suffix match; none, or several).
    pub fn find(&self, wanted: &str) -> Result<String, Vec<String>> {
        match self.0.resolve(wanted) {
            Match::Exact(f) => Ok(f.to_string()),
            Match::Unique(f) => Err(vec![f.to_string()]),
            Match::Ambiguous(files) => {
                Err(files.iter().map(std::string::ToString::to_string).collect())
            }
            Match::None => Err(Vec::new()),
        }
    }
    /// In `suffix` mode: an exact or unique suffix resolves.
    pub fn classify(&self, path: &str) -> Cited {
        let wanted = path
            .strip_prefix("./")
            .or_else(|| path.strip_prefix('/'))
            .unwrap_or(path);
        match self.0.resolve(wanted) {
            Match::Exact(f) | Match::Unique(f) => Cited::Resolved(f.to_string()),
            Match::Ambiguous(files) => {
                Cited::Ambiguous(files.iter().map(std::string::ToString::to_string).collect())
            }
            Match::None => Cited::Broken,
        }
    }
}

/// eess-md's `lineCount`, over the file's bytes: lines end at LF only, a final LF starts no line.
fn line_count(bytes: &[u8]) -> usize {
    if bytes.is_empty() {
        return 0;
    }
    let newlines = bytes.iter().filter(|b| **b == b'\n').count();
    if bytes.ends_with(b"\n") {
        newlines
    } else {
        newlines + 1
    }
}

/// JSON has no Infinity: it travels as the string, which the comparison turns back.
fn number(n: f64) -> Value {
    if n.is_finite() {
        json!(n)
    } else {
        json!("Infinity")
    }
}

/// A number as JavaScript's template literal writes it.
fn js_number(n: f64) -> String {
    if n.is_infinite() {
        return "Infinity".into();
    }
    if n.abs() < 1e21 {
        return format!("{n}");
    }
    format!("{n:e}").replace('e', "e+")
}

/// Node's `path.join(root, wanted)` on POSIX: joined with `/`, then normalised by text.
pub(crate) fn join_normal(root: &str, wanted: &str) -> String {
    let joined = format!("{root}/{wanted}");
    let absolute = joined.starts_with('/');
    let mut out: Vec<&str> = Vec::new();
    for seg in joined.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if out.last().is_some_and(|l| *l != "..") {
                    out.pop();
                } else if !absolute {
                    out.push("..");
                }
            }
            s => out.push(s),
        }
    }
    let body = out.join("/");
    if absolute {
        format!("/{body}")
    } else if body.is_empty() {
        ".".into()
    } else {
        body
    }
}

struct Finding {
    message: String,
    fix: Option<Value>,
}

struct Judge<'a> {
    root: &'a str,
    index: SuffixIndex<'a>,
    exact: bool,
    external: &'a [String],
    present: Vec<&'a str>,
    lines: std::sync::Mutex<HashMap<&'a str, usize>>,
    /// `readCorpusFile`, where a corpus holds its own texts; the disk under `root` otherwise.
    read: Option<&'a crate::ReadFile<'a>>,
}

/// `presentExternalRoots(roots)`: the roots that are directories.
pub fn present_external_roots(roots: &[String]) -> Vec<&str> {
    roots
        .iter()
        .filter(|r| std::fs::metadata(r.as_str()).is_ok_and(|m| m.is_dir()))
        .map(String::as_str)
        .collect()
}

/// `pointerResolves(corpus, options)` for the builder layer: the judge over a corpus's file index,
/// reading a file's lines as the corpus reads it.
pub struct PointerJudge<'a>(Judge<'a>);

impl<'a> PointerJudge<'a> {
    pub fn new(
        root: &'a str,
        files: &'a [String],
        exact: bool,
        external: &'a [String],
        read: &'a crate::ReadFile<'a>,
    ) -> Self {
        let present = present_external_roots(external);
        PointerJudge(Judge {
            root,
            index: SuffixIndex::new(files),
            exact,
            external,
            present,
            lines: std::sync::Mutex::new(HashMap::new()),
            read: Some(read),
        })
    }
    /// The finding's message and fix, or `None` when the pointer resolves (or is skipped).
    pub fn judge(&self, p: &Pointer, doc_file: &str) -> Option<(String, Option<Value>)> {
        self.0.judge(p, doc_file).map(|f| (f.message, f.fix))
    }
}

impl<'a> Judge<'a> {
    fn lines_of(&self, rel: &'a str) -> usize {
        if let Some(n) = self
            .lines
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(rel)
        {
            return *n;
        }
        let n = match self.read {
            Some(read) => read(rel).map_or(0, |t| line_count(t.as_bytes())),
            None => std::fs::read(format!("{}/{rel}", self.root))
                .map(|b| line_count(&b))
                .unwrap_or(0),
        };
        self.lines
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(rel, n);
        n
    }

    /// A pointer the repository does not resolve, with external roots: judged in the first root
    /// that holds the file; else ambiguous in the repository, or broken.
    fn judge_external(
        &self,
        p: &Pointer,
        wanted: &str,
        last: f64,
        ambiguous: &[&str],
    ) -> Option<Finding> {
        if self.present.is_empty() {
            return if ambiguous.is_empty() {
                None
            } else {
                Some(ambiguous_finding(p, ambiguous, &[]))
            };
        }
        for root_dir in &self.present {
            // `readFileSync` of a missing file or a directory throws: try the next root.
            let Ok(bytes) = std::fs::read(join_normal(root_dir, wanted)) else {
                continue;
            };
            let external = line_count(&bytes);
            if last > external as f64 {
                return Some(Finding {
                    message: format!(
                        "stale code pointer: {root_dir}/{wanted} has {external} lines; \"{}\" references line {}",
                        p.raw,
                        js_number(last)
                    ),
                    fix: None,
                });
            }
            return None;
        }
        if !ambiguous.is_empty() {
            return Some(ambiguous_finding(p, ambiguous, &self.present));
        }
        Some(Finding {
            message: format!(
                "broken code pointer: \"{}\" — not in the repo, and not under external root(s) {}",
                p.raw,
                self.present.join(", ")
            ),
            fix: None,
        })
    }

    fn judge(&self, p: &Pointer, doc_file: &str) -> Option<Finding> {
        // `wantedPath`: one leading `./` or `/` is not part of the path.
        let wanted = p
            .path
            .strip_prefix("./")
            .or_else(|| p.path.strip_prefix('/'))
            .unwrap_or(&p.path);
        let found = self.index.resolve(wanted);
        let mut target: Option<&'a str> = None;
        let mut ambiguous: Vec<&str> = Vec::new();
        let mut unique: Option<&str> = None;
        match found {
            Match::Exact(f) => target = Some(f),
            Match::Unique(f) => {
                if self.exact {
                    unique = Some(f)
                } else {
                    target = Some(f)
                }
            }
            // In `exact` mode an ambiguous suffix is `broken`, with nothing to rewrite to.
            Match::Ambiguous(files) => {
                if !self.exact {
                    ambiguous = files
                }
            }
            Match::None => {}
        }
        let last = if p.start_line > p.end_line {
            p.start_line
        } else {
            p.end_line
        };
        if target.is_none() && !self.external.is_empty() {
            return self.judge_external(p, wanted, last, &ambiguous);
        }
        if target.is_none() && !ambiguous.is_empty() {
            return Some(ambiguous_finding(p, &ambiguous, &[]));
        }
        let Some(target) = target else {
            let fix = unique.filter(|u| *u != wanted).map(|u| {
                json!({
                    "file": doc_file,
                    "start": p.path_start,
                    "end": p.path_end,
                    "replacement": u,
                    "describe": format!("rewrite pointer \"{}\" → \"{u}\"", p.path),
                })
            });
            return Some(Finding {
                message: format!(
                    "broken code pointer: \"{}\" — no such file in the repo",
                    p.raw
                ),
                fix,
            });
        };
        let lines = self.lines_of(target);
        if last > lines as f64 {
            return Some(Finding {
                message: format!(
                    "stale code pointer: {target} has {lines} lines; \"{}\" references line {}",
                    p.raw,
                    js_number(last)
                ),
                fix: None,
            });
        }
        None
    }
}

/// A pointer whose suffix names several files (and, when external roots were searched, none of
/// theirs).
fn ambiguous_finding(p: &Pointer, ambiguous: &[&str], searched: &[&str]) -> Finding {
    let mut message = format!(
        "ambiguous code pointer: \"{}\" matches {} files ({}) — cite a longer suffix so it names one",
        p.raw,
        ambiguous.len(),
        ambiguous.join(", ")
    );
    if !searched.is_empty() {
        message.push_str(&format!(
            "; also not under external root(s) {}",
            searched.join(", ")
        ));
    }
    Finding { message, fix: None }
}

/// The gate's pointer rule: the live pointers, and what `.violations()` returns.
pub fn run(w: &World) -> (Vec<Value>, usize) {
    let pattern = format!(r"([A-Za-z0-9_./\[\]-]+\.(?:{CODE_EXT})):(\d+)(?:-(\d+))?");
    #[expect(
        clippy::expect_used,
        reason = "built from the constant CODE_EXT: it compiles"
    )]
    let re = regress::Regex::new(&pattern).expect("pointer pattern");
    let pairs: Vec<_> = w.docs.iter().zip(w.ds.iter()).collect();
    let lists: Vec<Vec<Pointer>> = eess_kernel::pool::map_owned(pairs, |(doc, d)| {
        if d.frozen || !doc.text.split('\n').any(|l| may_hold_pointer(l.as_bytes())) {
            return Vec::new();
        }
        let mut ranges = Vec::new();
        code_ranges(&doc.root(), &mut ranges);
        extract(&doc.text, &ranges, &re)
    });
    let judge = Judge {
        root: w.root,
        index: SuffixIndex::new(w.files),
        exact: false,
        external: &[],
        present: Vec::new(),
        lines: std::sync::Mutex::new(HashMap::new()),
        read: None,
    };
    let ctx = Ctx {
        rule: "that are live (not in a frozen folder) should resolve to a real file and line"
            .to_string(),
        id: crate::rule_ids::corpus::POINTERS_RESOLVE.to_string(),
        because: None,
        suggestion: None,
    };
    let mut base = Vec::new();
    let mut live = 0usize;
    for (doc, pointers) in w.docs.iter().zip(&lists) {
        live += pointers.len();
        let file = format!("{}/{}", w.root, doc.rel);
        for p in pointers {
            if let Some(f) = judge.judge(p, &file) {
                base.push(json!({
                    "rule": ctx.rule, "ruleId": ctx.id, "element": format!("{} → {}", doc.rel, p.raw), "file": file, "line": p.line, "message": f.message,
                    "codeFrame": crate::mention::code_frame(&doc.text, p.line),
                }));
            }
        }
    }
    if live == 0 {
        base.push(if w.docs.is_empty() {
            crate::findings::zero_loaded_source(&ctx)
        } else {
            crate::findings::zero_examined(&ctx)
        });
    }
    (w.filters(base, &ctx), live)
}

/// `pointerSummary(messages)` (`scripts/lib/pointer-classes.mjs`)
pub fn summary(messages: &[&str]) -> String {
    if messages.is_empty() {
        return "✓ all ground in code".to_string();
    }
    let mut parts = Vec::new();
    let mut classified = 0;
    for (label, prefix, gloss) in [
        ("broken", "broken code pointer", "no such file"),
        ("stale", "stale code pointer", "line past end"),
        (
            "ambiguous",
            "ambiguous code pointer",
            "matches several files",
        ),
    ] {
        let n = messages.iter().filter(|m| m.starts_with(prefix)).count();
        classified += n;
        if n > 0 {
            parts.push(format!("{n} {label} ({gloss})"));
        }
    }
    let rest = messages.len() - classified;
    if rest > 0 {
        parts.push(format!("{rest} unclassified — add its class to POINTER_CLASSES in scripts/lib/pointer-classes.mjs"));
    }
    format!("✗ {}", parts.join(" · "))
}

/// The standalone program over this rule: every item it reads and judges, for the comparison.
pub mod cli;

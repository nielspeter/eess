//! `src/parser/diagram-kind.ts` and `src/parser/mermaid-line-map.ts`.
use serde_json::{Value, json};
use std::sync::OnceLock;

pub fn is_js_space(c: char) -> bool {
    matches!(u32::from(c), 9..=13 | 32 | 0xa0 | 0x1680 | 0x2000..=0x200a | 0x2028 | 0x2029 | 0x202f | 0x205f | 0x3000 | 0xfeff)
}
fn trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// `text.split(/\r?\n/)`
fn lines(text: &str) -> Vec<&str> {
    text.split('\n').collect()
}

struct Declared {
    line: String,
    at: Option<usize>,
    in_directive: bool,
}

fn declared_line(text: &str) -> Declared {
    // A line ends at `\n`; a `\r` before it belongs to the terminator.
    let raw: Vec<&str> = lines(text);
    let n = raw.len();
    let all: Vec<&str> = raw
        .iter()
        .enumerate()
        .map(|(i, l)| {
            if i + 1 < n {
                l.strip_suffix('\r').unwrap_or(l)
            } else {
                *l
            }
        })
        .collect();
    let mut i = 0;
    if all.first().map(|l| trim(l)) == Some("---") {
        i = 1;
        while i < all.len() && trim(all[i]) != "---" {
            i += 1;
        }
        i += 1;
    }
    let mut in_directive = false;
    while i < all.len() {
        let mut line = trim(all[i]);
        if in_directive {
            match line.find("}%%") {
                None => {
                    i += 1;
                    continue;
                }
                Some(close) => {
                    in_directive = false;
                    line = trim(&line[close + 3..]);
                }
            }
        }
        while line.starts_with("%%{") {
            match line.find("}%%") {
                None => {
                    in_directive = true;
                    break;
                }
                Some(close) => line = trim(&line[close + 3..]),
            }
        }
        if in_directive || line.is_empty() || line.starts_with("%%") {
            i += 1;
            continue;
        }
        return Declared {
            line: line.to_string(),
            at: Some(i + 1),
            in_directive: false,
        };
    }
    Declared {
        line: String::new(),
        at: None,
        in_directive,
    }
}

/// `(line.split(/[\s{]/)[0] ?? '').trim()`
fn kind_of(line: &str) -> String {
    let end = line
        .find(|c: char| is_js_space(c) || c == '{')
        .unwrap_or(line.len());
    trim(&line[..end]).to_string()
}

pub fn diagram_kind(text: &str) -> String {
    kind_of(&declared_line(text).line)
}

pub fn diagram_preamble(text: &str) -> Value {
    let walked = declared_line(text);
    let kind = kind_of(&walked.line);
    let at = walked.at;
    let reason = if preprocessed(text)
        .text_string()
        .to_lowercase()
        .starts_with("---")
    {
        return json!({ "kind": kind, "kindLine": at, "reason": "unclosed-frontmatter" });
    } else if !kind.is_empty() {
        return json!({ "kind": kind, "kindLine": at, "reason": "declared" });
    } else if walked.in_directive {
        "unclosed-directive"
    } else if trim(text).is_empty() {
        "empty"
    } else {
        "no-kind-after-preamble"
    };
    json!({ "kind": kind, "kindLine": Value::Null, "reason": reason })
}

// --- mermaid-line-map.ts ---

pub struct Traced {
    pub text: Vec<u16>,
    pub origin: Vec<u32>,
}

impl Traced {
    pub fn text_string(&self) -> String {
        String::from_utf16_lossy(&self.text)
    }
}

fn re(
    cell: &'static OnceLock<regress::Regex>,
    source: &str,
    flags: &str,
) -> &'static regress::Regex {
    #[expect(
        clippy::expect_used,
        reason = "every caller passes a constant pattern that compiles"
    )]
    cell.get_or_init(|| regress::Regex::with_flags(source, flags).expect("pattern"))
}
fn frontmatter() -> &'static regress::Regex {
    static R: OnceLock<regress::Regex> = OnceLock::new();
    re(
        &R,
        r"^([^\S\n\r]*)-{3}\s*[\n\r](.*?)[\n\r]\1-{3}\s*[\n\r]+",
        "s",
    )
}
fn directive() -> &'static regress::Regex {
    static R: OnceLock<regress::Regex> = OnceLock::new();
    re(
        &R,
        r"%{2}\{\s*(?:(\w+)\s*:|(\w+))\s*(?:(\w+)|((?:(?!\}%{2}).|\r?\n)*))?\s*(?:\}%{2})?",
        "i",
    )
}
fn comment() -> &'static regress::Regex {
    // Under its mutant, `/^[^\S\n]*%%…`: a comment's leading blank lines are kept (`mutants.rs`).
    if mutant!(CommentLeadingBlanks) {
        static M: OnceLock<regress::Regex> = OnceLock::new();
        return re(&M, r"^[^\S\n]*%%(?!\{)[^\n]+\n?", "m");
    }
    static R: OnceLock<regress::Regex> = OnceLock::new();
    re(&R, r"^\s*%%(?!\{)[^\n]+\n?", "m")
}
fn trailing() -> &'static regress::Regex {
    static R: OnceLock<regress::Regex> = OnceLock::new();
    re(&R, r"^[^\S\n]*(?!%%)\S[^\n]*%%", "m")
}

fn cut(traced: &Traced, pattern: &regress::Regex, global: bool) -> Traced {
    let s = String::from_utf16_lossy(&traced.text);
    let hay = s.clone();
    // byte offset -> UTF-16 offset
    let mut unit_at = vec![0usize; s.len() + 1];
    let mut u = 0;
    for (b, c) in s.char_indices() {
        unit_at[b] = u;
        u += c.len_utf16();
    }
    unit_at[s.len()] = u;
    let mut text = Vec::new();
    let mut origin = Vec::new();
    let mut last = 0usize;
    let mut from = 0usize;
    while from <= hay.len() {
        let Some(m) = pattern.find_from(&hay, from).next() else {
            break;
        };
        let (a, b) = (unit_at[m.start()], unit_at[m.end()]);
        text.extend_from_slice(&traced.text[last..a]);
        origin.extend_from_slice(
            &traced.origin[last.min(traced.origin.len())..a.min(traced.origin.len())],
        );
        last = b;
        if !global {
            break;
        }
        from = if m.end() == m.start() {
            m.end()
                + hay[m.end()..]
                    .chars()
                    .next()
                    .map(char::len_utf8)
                    .unwrap_or(1)
        } else {
            m.end()
        };
    }
    text.extend_from_slice(&traced.text[last..]);
    origin.extend_from_slice(&traced.origin[last.min(traced.origin.len())..]);
    Traced { text, origin }
}

fn trace(text: &str) -> Traced {
    let mut out: Vec<u16> = Vec::new();
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut i = 0;
    while i < units.len() {
        if units[i] == 13 {
            out.push(10);
            if units.get(i + 1) == Some(&10) {
                i += 1;
            }
        } else {
            out.push(units[i]);
        }
        i += 1;
    }
    let mut origin = Vec::with_capacity(out.len());
    let mut line = 1;
    for &c in &out {
        origin.push(line);
        if c == 10 {
            line += 1;
        }
    }
    Traced { text: out, origin }
}

fn without_preamble(text: &str) -> Traced {
    let traced = cut(&trace(text), frontmatter(), false);
    // Under its mutant, the directive is not collapsed (`mutants.rs`).
    if mutant!(DirectiveCollapse) {
        return traced;
    }
    cut(&traced, directive(), true)
}

pub fn preprocessed(text: &str) -> Traced {
    // Under their mutants, the comments are not removed, and the leading blanks are kept
    // (`mutants.rs`).
    let t = if mutant!(CommentRemoval) {
        without_preamble(text)
    } else {
        cut(&without_preamble(text), comment(), true)
    };
    let lead = if mutant!(TrimStart) {
        0
    } else {
        t.text
            .iter()
            .take_while(|&&c| char::from_u32(u32::from(c)).is_some_and(is_js_space))
            .count()
    };
    Traced {
        text: t.text[lead..].to_vec(),
        origin: t.origin[lead..].to_vec(),
    }
}

/// `mermaidLineMap(text)`'s table: the block's line of each of Mermaid's lines, in order.
pub fn line_starts(p: &Traced) -> Vec<u32> {
    let mut starts: Vec<u32> = p.origin.first().copied().into_iter().collect();
    for i in 0..p.text.len().saturating_sub(1) {
        if p.text[i] == 10 {
            starts.push(p.origin[i + 1]);
        }
    }
    starts
}

pub fn line_map_dump(text: &str) -> Value {
    let p = preprocessed(text);
    let starts = line_starts(&p);
    let s = p.text_string();
    let n = s.split('\n').count();
    let lines: Vec<Value> = (0..n + 2)
        .map(|i| starts.get(i).map(|&x| json!(x)).unwrap_or(Value::Null))
        .collect();
    json!({ "text": s, "origin": p.origin, "lines": lines, "trailing": has_trailing_comment(text), "yaml": frontmatter_yaml(text) })
}

/// `frontmatterYaml(text)`: the frontmatter's body, its indent taken off every line, or `None`.
pub fn frontmatter_yaml(text: &str) -> Option<String> {
    let traced = String::from_utf16_lossy(&trace(text).text);
    frontmatter().find(&traced).map(|m| {
        let g = |i: usize| m.group(i).map(|r| &traced[r]).unwrap_or("");
        let (indent, body) = (g(1), g(2));
        if indent.is_empty() {
            body.to_string()
        } else {
            body.split('\n')
                .map(|l| l.strip_prefix(indent).unwrap_or(l))
                .collect::<Vec<_>>()
                .join("\n")
        }
    })
}

/// `hasTrailingComment(text)`: a line that holds code and then `%%`, after the preamble steps.
pub fn has_trailing_comment(text: &str) -> bool {
    trailing()
        .find(&without_preamble(text).text_string())
        .is_some()
}

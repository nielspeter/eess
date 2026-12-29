//! `mask-non-comment.ts` (ADR-012): blank what is not a comment before reading waiver directives,
//! keeping every line break, so a directive quoted in a string or a code span is not a directive.
//! One blank per UTF-16 unit, as JavaScript writes them.
use crate::js;

fn blank(text: &str, out: &mut String) {
    for c in text.chars() {
        if c == '\n' {
            out.push('\n');
        } else {
            for _ in 0..c.len_utf16() {
                out.push(' ');
            }
        }
    }
}

/// Whether a `/` at `at` can open a regular expression: nothing before it that ends an operand.
fn opens_regex(bytes: &[u8], at: usize) -> bool {
    let mut i = at;
    while i > 0 {
        i -= 1;
        let c = bytes[i];
        if matches!(c, b' ' | b'\t' | b'\r' | b'\n') {
            continue;
        }
        return !(c.is_ascii_alphanumeric() || matches!(c, b'_' | b'$' | b')' | b']'));
    }
    true
}

/// Whether the `/` at `at` is a tag's: `</i>`, or `/>` behind a value in quotes, or in braces (`value`: the last `}` closed
/// one), where an expression that begins with `>` cannot stand. Behind a name nothing opens one ([`opens_regex`]).
fn of_a_tag(bytes: &[u8], at: usize, value: bool) -> bool {
    let ends = bytes.get(at + 1) == Some(&b'>');
    bytes[..at].ends_with(b"<")
        || match bytes[..at].trim_ascii_end().last() {
            Some(b'}') => ends && value,
            Some(b'"' | b'\'') => ends,
            _ => false,
        }
}

/// Just past the regular expression that begins with the `/` at `at`: `None` if its line ends first, for it was none.
fn regex_ends(bytes: &[u8], at: usize) -> Option<usize> {
    let mut in_class = false;
    let mut j = at + 1;
    while let Some(&d) = bytes.get(j).filter(|d| **d != b'\n') {
        match d {
            b'\\' => j += 1,
            b'[' => in_class = true,
            b']' => in_class = false,
            b'/' if !in_class => return Some(j + 1),
            _ => {}
        }
        j += 1;
    }
    None
}

/// A waiver between two JSX tags, `{/* eess-exclude … */}` (bug 1171).
#[derive(Debug, PartialEq, Eq)]
pub struct JsxWaiver {
    /// The line its braces close on: the next is the one it is written over.
    pub line: u32,
    /// Its words, those of a comment over several lines on one.
    pub text: String,
}

/// Where the braces close whose one content is the block comment at `open..close`, a waiver: JSX's own comment, beginning
/// with a directive. `None` of any other block comment, which may speak of a waiver and is none (bug 0154).
pub fn jsx_waiver_ends(bytes: &[u8], open: usize, close: usize) -> Option<usize> {
    let after = bytes[close..].trim_ascii_start();
    let words = bytes[open..close]
        .strip_prefix(b"/*")?
        .strip_suffix(b"*/")?
        .trim_ascii_start();
    (bytes[..open].trim_ascii_end().ends_with(b"{")
        && after.starts_with(b"}")
        && words.starts_with(b"eess-exclude"))
    .then(|| bytes.len() - after.len())
}

/// `maskNonCommentSpans`: for a code-like file, blank block comments, strings, templates and
/// regular expressions; a `//` comment is kept to its line's end.
pub fn mask_non_comment_spans(source: &str) -> String {
    mask_code(source, None)
}

/// [`mask_non_comment_spans`] of a file that may hold JSX, and the waivers it holds in braces, in the file's order.
pub fn mask_jsx(source: &str) -> (String, Vec<JsxWaiver>) {
    let mut waivers = Vec::new();
    let masked = mask_code(source, Some(&mut waivers));
    (masked, waivers)
}

fn mask_code(source: &str, mut jsx: Option<&mut Vec<JsxWaiver>>) -> String {
    let bytes = source.as_bytes();
    let n = bytes.len();
    let mut out = String::with_capacity(n);
    let mut i = 0;
    // The start of what is copied as it is: flushed when a blanked span begins.
    let mut plain = 0;
    // Of each `{` still open, whether it holds an attribute's value or a spread, and whether the last one closed did.
    let (mut braces, mut value) = (Vec::new(), false);
    let find = |needle: &[u8], from: usize| -> Option<usize> {
        bytes[from.min(n)..]
            .windows(needle.len())
            .position(|w| w == needle)
            .map(|p| p + from)
    };
    while i < n {
        let c = bytes[i];
        let next = bytes.get(i + 1).copied();
        if c == b'/' && next == Some(b'/') {
            i = find(b"\n", i).unwrap_or(n);
            continue;
        }
        let stop = if c == b'/' && next == Some(b'*') {
            let close = find(b"*/", i + 2).map_or(n, |close| close + 2);
            if let Some(waivers) = &mut jsx
                && let Some(ends) = jsx_waiver_ends(bytes, i, close)
            {
                let words = source[i + 2..close - 2].lines().map(str::trim);
                let above = bytes[..ends].iter().filter(|b| **b == b'\n').count();
                waivers.push(JsxWaiver {
                    line: u32::try_from(above + 1).unwrap_or(u32::MAX),
                    text: words
                        .filter(|w| !w.is_empty())
                        .collect::<Vec<_>>()
                        .join(" "),
                });
            }
            Some(close)
        } else if matches!(c, b'"' | b'\'' | b'`') {
            let mut j = i + 1;
            while j < n {
                let d = bytes[j];
                if d == b'\\' {
                    j += 2;
                    continue;
                }
                if d == c {
                    j += 1;
                    break;
                }
                if d == b'\n' && c != b'`' {
                    break;
                }
                j += 1;
            }
            Some(j.min(n))
        } else if c == b'/'
            && opens_regex(bytes, i)
            && !(jsx.is_some() && of_a_tag(bytes, i, value))
        {
            regex_ends(bytes, i)
        } else {
            if c == b'{' {
                let spread = bytes[i + 1..].trim_ascii_start().starts_with(b"...");
                braces.push(spread || bytes[..i].trim_ascii_end().ends_with(b"="));
            } else if c == b'}' {
                value = braces.pop() == Some(true);
            }
            None
        };
        match stop {
            Some(stop) => {
                // A span starts and ends on a character boundary: it opens on an ASCII `/` or quote
                // and ends at the text's end, at a `\n`, or just past an ASCII `'`, `"`, `` ` `` or
                // `/`. A backslash's `+ 2` can land inside a character, but no continuation byte is
                // a delimiter, so the scan runs on to one of those.
                out.push_str(&source[plain..i]);
                blank(&source[i..stop], &mut out);
                i = stop;
                plain = stop;
            }
            None => i += 1,
        }
    }
    out.push_str(&source[plain..]);
    out
}

/// A fence opener or closer at a line's start: its character and its length.
fn fence_marker(line: &str) -> Option<(char, usize)> {
    let rest = line.trim_start_matches(js::is_space);
    let ch = rest.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = rest.chars().take_while(|c| *c == ch).count();
    (len >= 3).then_some((ch, len))
}

fn blank_inline_code_spans(line: &str) -> String {
    let b = line.as_bytes();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'`' {
            i += 1;
            continue;
        }
        let start = i;
        while i < b.len() && b[i] == b'`' {
            i += 1;
        }
        runs.push((start, i - start));
    }
    if runs.len() < 2 {
        return line.to_string();
    }
    let mut out = String::with_capacity(line.len());
    let (mut at, mut open) = (0, 0);
    while open < runs.len() {
        match (open + 1..runs.len()).find(|&j| runs[j].1 == runs[open].1) {
            None => open += 1,
            Some(close) => {
                let (from, to) = (runs[open].0, runs[close].0 + runs[close].1);
                out.push_str(&line[at..from]);
                blank(&line[from..to], &mut out);
                at = to;
                open = close + 1;
            }
        }
    }
    out.push_str(&line[at..]);
    out
}

/// `maskMarkdownCodeSpans`: for a Markdown file, blank fenced and indented code and inline code spans.
pub fn mask_markdown_code_spans(source: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let blank_line = |line: &str| " ".repeat(js::length(line));
    for line in source.split('\n') {
        let marker = fence_marker(line);
        if let Some((ch, len)) = fence {
            out.push(blank_line(line));
            if marker.is_some_and(|(c, l)| c == ch && l >= len) {
                fence = None;
            }
            continue;
        }
        if marker.is_some() {
            fence = marker;
            out.push(blank_line(line));
            continue;
        }
        if line.starts_with("    ") || line.starts_with('\t') {
            out.push(blank_line(line));
            continue;
        }
        out.push(blank_inline_code_spans(line));
    }
    out.join("\n")
}

/// `maskEverything`: a file of a kind the kernel has no lexer for carries no directive.
pub fn mask_everything(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    blank(source, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::{
        jsx_waiver_ends, mask_everything, mask_markdown_code_spans, mask_non_comment_spans,
    };

    /// Bug 1171: a comment in braces that speaks of a waiver, and begins with something else, is an ordinary one.
    #[test]
    fn the_braces_end_a_waiver_only_where_their_comment_begins_with_one() {
        let ends = |text: &str| {
            let close = text.find("*/").unwrap() + 2;
            jsx_waiver_ends(text.as_bytes(), 1, close)
        };
        assert_eq!(ends("{/* eess-exclude r: why */ }x"), Some(27));
        assert_eq!(ends("{/* see eess-exclude r: why */ }x"), None);
    }

    /// eess's answers (`tests/mask_pool/record.mjs`, from eess-main's packages/core) for the shapes
    /// the mutation run found unpinned (finding 4803): each text, masked as eess masks it.
    #[test]
    fn texts_are_masked_as_eess_masks_them() {
        let doc: serde_json::Value =
            serde_json::from_str(include_str!("../tests/mask_pool/answers.json")).unwrap();
        assert_eq!(doc["schema"], "eess-mask-answers/1");
        let mut wrong = Vec::new();
        let mut judged = 0;
        for (name, mask) in [
            (
                "maskNonCommentSpans",
                mask_non_comment_spans as fn(&str) -> String,
            ),
            ("maskMarkdownCodeSpans", mask_markdown_code_spans),
            ("maskEverything", mask_everything),
        ] {
            for case in doc[name].as_array().unwrap() {
                let (text, masked) = (
                    case["text"].as_str().unwrap(),
                    case["masked"].as_str().unwrap(),
                );
                judged += 1;
                if mask(text) != masked {
                    wrong.push(format!(
                        "{name}({text:?}): eess {masked:?}, native {:?}",
                        mask(text)
                    ));
                }
            }
        }
        assert!(judged >= 50, "{judged} texts judged");
        assert!(
            wrong.is_empty(),
            "{} differ from eess:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }
}

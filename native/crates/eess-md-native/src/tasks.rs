//! eess-md's `model/task-items.ts`: `collectTaskItems`.
use crate::num::usize_of;
use unicode_segmentation::UnicodeSegmentation;

use crate::handoff::tree::{At, MdNode};
use crate::re::{Re, collapse, trim_str};

#[derive(Clone, Debug)]
pub struct TaskBox {
    pub mark: String,
    pub state: String,
    pub text: String,
    pub line: u64,
}

pub struct Marks {
    pub declared: Vec<(String, String)>,
    pub letter_or_digit: Re,
}
impl Marks {
    pub fn of(declared: &[(String, String)]) -> Self {
        Self {
            declared: declared.to_vec(),
            letter_or_digit: Re::fixed(r"^[\p{L}\p{N}]$", "u"),
        }
    }
    fn state(&self, mark: &str) -> Option<&str> {
        self.declared
            .iter()
            .find(|(k, _)| k == mark)
            .map(|(_, v)| v.as_str())
    }
}

/// `textOf`
fn text_of<N: MdNode>(node: &N, out: &mut String) {
    if let Some(value) = node.value() {
        out.push_str(value);
    } else {
        for child in node.kids() {
            text_of(child, out);
        }
    }
}
fn text<N: MdNode>(node: &N) -> String {
    let mut out = String::new();
    text_of(node, &mut out);
    out
}
fn first_paragraph<N: MdNode>(item: &N) -> Option<&N> {
    item.kids().first().filter(|c| c.kind() == "paragraph")
}
fn is_gfm(mark: &str) -> bool {
    matches!(mark, " " | "x" | "X")
}

struct Box_ {
    mark: String,
    state: String,
    text: String,
}

struct Reader<'a> {
    source: &'a [u16],
    marks: &'a Marks,
}

impl Reader<'_> {
    /// `restOfItem`
    fn rest_of_item<N: MdNode>(&self, item: &N) -> String {
        let mut parts: Vec<String> = Vec::new();
        for (i, child) in item.kids().iter().enumerate() {
            let k = child.kind();
            if (i == 0 && k == "paragraph") || k == "code" || k == "html" {
                continue;
            }
            if k != "list" {
                parts.push(text(child));
                continue;
            }
            for sub in child.kids() {
                if self.read(sub).is_some() {
                    continue;
                }
                parts.push(first_paragraph(sub).map_or(String::new(), text));
                parts.push(self.rest_of_item(sub));
            }
        }
        collapse(&parts.join(" "))
    }
    fn own_text<N: MdNode>(&self, first: &str, item: &N) -> String {
        collapse(&format!("{first} {}", self.rest_of_item(item)))
    }
    /// `readBoxMark`
    fn read<N: MdNode>(&self, item: &N) -> Option<Box_> {
        let paragraph = first_paragraph(item);
        let offset = |node: &N, at: At| node.at(at).map(usize_of);
        if let Some(checked) = item.checked() {
            // The first `[ ]`, `[x]` or `[X]` in the item's own source.
            let written = offset(item, At::StartOffset).and_then(|at| {
                let end = offset(item, At::EndOffset)
                    .unwrap_or(self.source.len())
                    .min(self.source.len());
                let slice = self.source.get(at.min(end)..end)?;
                slice
                    .windows(3)
                    .find(|w| {
                        w[0] == u16::from(b'[')
                            && w[2] == u16::from(b']')
                            && matches!(w[1], 0x20 | 0x78 | 0x58)
                    })
                    .map(|w| w[1])
            });
            let mark = written.map_or(if checked { "x" } else { " " }.to_string(), |c| {
                String::from_utf16_lossy(&[c])
            });
            let text = match paragraph {
                Some(p) => self.own_text(&text(p), item),
                None => collapse(&text(item)),
            };
            return Some(Box_ {
                mark,
                state: if checked { "done" } else { "open" }.to_string(),
                text,
            });
        }
        let paragraph = paragraph?;
        let first = paragraph.kids().first().filter(|c| c.kind() == "text")?;
        let value = first.value().filter(|v| v.starts_with('['))?;
        if let Some(start) = offset(paragraph, At::StartOffset)
            && self.source.get(start) == Some(&u16::from(b'\\'))
        {
            return None;
        }
        let close = value.find(']')?;
        let inner = &value[1..close];
        let full = text(paragraph);
        let after = &full[full.find(']').map_or(0, |i| i + 1)..];
        let text = self.own_text(after, item);
        let trimmed = trim_str(inner);
        // `inner.slice(0, 1)`: all of `inner` is white space here, so its first unit is a character.
        let read: &str = if trimmed.is_empty() {
            inner
                .char_indices()
                .nth(1)
                .map_or(inner, |(i, _)| &inner[..i])
        } else {
            trimmed
        };
        let mut glyphs = read.graphemes(true);
        let mark = glyphs.next()?;
        if glyphs.next().is_some() {
            return None;
        }
        let declared = self.marks.state(mark);
        if !(is_gfm(mark) || declared.is_some()) && self.marks.letter_or_digit.test_str(mark) {
            return None;
        }
        let exact = inner == mark && after.starts_with([' ', '\t', '\r', '\n']) && !text.is_empty();
        let state = if exact && !is_gfm(mark) {
            declared.unwrap_or("undeclared")
        } else {
            "malformed"
        };
        Some(Box_ {
            mark: mark.to_string(),
            state: state.to_string(),
            text,
        })
    }
    fn visit<N: MdNode>(&self, node: &N, in_blockquote: bool, out: &mut Vec<TaskBox>) {
        let k = node.kind();
        if k == "blockquote" {
            for child in node.kids() {
                self.visit(child, true, out);
            }
            return;
        }
        if k == "listItem"
            && !in_blockquote
            && let Some(b) = self.read(node)
        {
            out.push(TaskBox {
                mark: b.mark,
                state: b.state,
                text: b.text,
                line: node.line(),
            });
        }
        for child in node.kids() {
            self.visit(child, in_blockquote, out);
        }
    }
}

pub fn collect<N: MdNode>(root: &N, source: &[u16], marks: &Marks) -> Vec<TaskBox> {
    let mut out = Vec::new();
    Reader { source, marks }.visit(root, false, &mut out);
    out
}

#[cfg(test)]
mod tests {
    /// In a document that opens with a byte order mark, an escaped `\[x]` is text, not a box: the
    /// paragraph's offset names its backslash in the text (finding 6096; stock 8595143 reads the
    /// character before it, eess bug 0669, and reports a box).
    #[test]
    fn an_escaped_box_after_a_byte_order_mark_is_no_box() {
        for text in [
            "- \\[x] not a box\n- [ ] a box\n",
            "\u{feff}- \\[x] not a box\n- [ ] a box\n",
        ] {
            let boxes = crate::queries::collect_task_items(text, &[]);
            let texts: Vec<&str> = boxes
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|b| b["text"].as_str())
                .collect();
            assert_eq!(texts, ["a box"], "{text:?}");
        }
    }
}

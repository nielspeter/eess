//! eess-md's `proseText`: the document's lines with the code a reader sets aside blanked.
//! The same walk gives the parser hand-off its prose facts (`facts_json`).
use crate::num::usize_of;
use serde_json::Value;

use crate::handoff::tree::{At, MdNode};
use crate::re::js_space;

fn number<N: MdNode>(node: &N, at: At) -> usize {
    usize_of(node.at(at).unwrap_or(0))
}
fn last_line<N: MdNode>(node: &N) -> usize {
    let (start, end) = (number(node, At::StartLine), number(node, At::EndLine));
    if number(node, At::EndColumn) == 1 && end > start {
        end - 1
    } else {
        end
    }
}
fn fence_run(line: &[u16]) -> Option<(u16, usize)> {
    let first = *line.first()?;
    if first != u16::from(b'`') && first != u16::from(b'~') {
        return None;
    }
    let length = line.iter().take_while(|c| **c == first).count();
    (length >= 3).then_some((first, length))
}

#[derive(Clone, Copy, PartialEq)]
pub enum Shape {
    Indented,
    Closed,
    Unclosed,
}

struct Walk<'t> {
    lines: &'t [Vec<u16>],
    blocks: Vec<(usize, usize, Shape)>,
    html: Vec<(usize, usize)>,
}

impl Walk<'_> {
    fn line(&self, n: usize, column: usize) -> &[u16] {
        self.lines
            .get(n.wrapping_sub(1))
            .map_or(&[], |l| &l[column.min(l.len())..])
    }
    fn visit<N: MdNode>(&mut self, node: &N) {
        let kind = node.kind();
        if node.has_position() && kind == "code" {
            let first = number(node, At::StartLine);
            let last = last_line(node);
            let opener = self.line(first, number(node, At::StartColumn).saturating_sub(1));
            let value = node.value().unwrap_or_default();
            let content = if value.is_empty() {
                0
            } else {
                value.split('\n').count()
            };
            let shape = if fence_run(opener).is_none() {
                Shape::Indented
            } else if last + 1 >= first + content + 2 {
                Shape::Closed
            } else {
                Shape::Unclosed
            };
            self.blocks.push((first, last, shape));
        }
        if node.has_position() && kind == "html" {
            let column = number(node, At::StartColumn).saturating_sub(1);
            let mut open: Option<(u16, usize, usize)> = None;
            for n in number(node, At::StartLine)..=last_line(node) {
                let line = self.line(n, column);
                let indent = line
                    .iter()
                    .take_while(|c| **c == 0x20 || **c == 0x09)
                    .count();
                let Some((run, length)) = fence_run(&line[indent..]) else {
                    continue;
                };
                let rest = &line[indent + length..];
                if rest.iter().any(|c| matches!(*c, 0x0d | 0x2028 | 0x2029)) {
                    continue;
                }
                match open {
                    None => {
                        if !(run == u16::from(b'`') && rest.contains(&u16::from(b'`'))) {
                            open = Some((run, length, n));
                        }
                    }
                    Some((character, minimum, line_opened)) => {
                        if run == character
                            && length >= minimum
                            && rest.iter().all(|c| js_space(*c))
                        {
                            self.html.push((line_opened, n));
                            open = None;
                        }
                    }
                }
            }
        }
        for child in node.kids() {
            self.visit(child);
        }
    }
}

#[derive(Clone)]
pub struct Facts {
    pub blocks: Vec<(usize, usize, Shape)>,
    pub html: Vec<(usize, usize)>,
}

pub fn facts<N: MdNode>(tree: &N, lines: &[Vec<u16>]) -> Facts {
    let mut walk = Walk {
        lines,
        blocks: Vec::new(),
        html: Vec::new(),
    };
    walk.visit(tree);
    Facts {
        blocks: walk.blocks,
        html: walk.html,
    }
}

/// `proseText(text, setAside, root).split('\n')`
pub fn prose_lines(lines: &[Vec<u16>], facts: &Facts, code_blocks: bool) -> Vec<Vec<u16>> {
    let blank = blanked(lines.len(), facts, code_blocks);
    lines
        .iter()
        .zip(blank)
        .map(|(line, blank)| if blank { Vec::new() } else { line.clone() })
        .collect()
}

/// Which of a document's `count` lines [`prose_lines`] blanks (the 1-based lines of its code and
/// HTML blocks), by 0-based index.
pub fn blanked(count: usize, facts: &Facts, code_blocks: bool) -> Vec<bool> {
    let mut out = vec![false; count];
    let mut blank = |first: usize, last: usize| {
        let mut line = first.max(1);
        while line <= last && line <= out.len() {
            out[line - 1] = true;
            line += 1;
        }
    };
    for (first, last, shape) in &facts.blocks {
        if code_blocks || *shape == Shape::Closed {
            blank(*first, *last);
        }
    }
    for (first, last) in &facts.html {
        blank(*first, *last);
    }
    out
}

/// The same facts as the parser hand-off writes them: `{ blocks: [{first,last,shape}], html: [{first,last}] }`.
pub fn facts_json(tree: &Value, text: &str) -> Value {
    let lines: Vec<Vec<u16>> = text
        .split('\n')
        .map(|l| l.encode_utf16().collect())
        .collect();
    let facts = facts(tree, &lines);
    let shape = |s: &Shape| match s {
        Shape::Indented => "indented",
        Shape::Closed => "closed-fence",
        Shape::Unclosed => "unclosed-fence",
    };
    serde_json::json!({
        "blocks": facts.blocks.iter().map(|(first, last, s)| serde_json::json!({ "first": first, "last": last, "shape": shape(s) })).collect::<Vec<_>>(),
        "html": facts.html.iter().map(|(first, last)| serde_json::json!({ "first": first, "last": last })).collect::<Vec<_>>(),
    })
}

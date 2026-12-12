//! eess-md's `model/document.ts`, `model/sections.ts` and `model/rows.ts`.
use crate::num::usize_of;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::handoff::tree::{At, MdNode};
use crate::piece::{Piece, strs};
use crate::re::{Name, Re, collapse, trim_str};

/// `nodeText`: inline code keeps its backticks.
fn node_text<N: MdNode>(node: &N, out: &mut String) {
    let value = node.value();
    if node.kind() == "inlineCode" && value.is_some() {
        out.push('`');
        out.push_str(value.unwrap_or_default());
        out.push('`');
    } else if let Some(value) = value {
        out.push_str(value);
    } else {
        for child in node.kids() {
            node_text(child, out);
        }
    }
}
pub fn heading_name<N: MdNode>(node: &N) -> String {
    let mut out = String::new();
    node_text(node, &mut out);
    trim_str(&out).to_string()
}

/// A heading's text as a reader sees it, the reading the link fragments take (`headingText`,
/// spike 0574): text and inline code by their values, raw HTML, images, breaks and footnote
/// references left out.
fn seen_text<N: MdNode>(node: &N, out: &mut String) {
    match node.kind() {
        "html" | "image" | "imageReference" | "break" | "footnoteReference" => {}
        "text" | "inlineCode" => out.push_str(node.value().unwrap_or_default()),
        _ => {
            for child in node.kids() {
                seen_text(child, out);
            }
        }
    }
}

/// Heading `node`'s name as a reader sees it, trimmed as [`heading_name`] trims, where it differs
/// from the name as written (`` ## `Context` ``, `## <a id="c"></a>Context`, `## Context <!-- x -->`
/// are each seen as `Context`): eess bug 0681, finding 6118.
fn seen_name<N: MdNode>(node: &N, written: &str) -> Option<String> {
    let mut out = String::new();
    seen_text(node, &mut out);
    let seen = trim_str(&out);
    (seen != written).then(|| seen.to_string())
}

/// A section's path, or a table's: the names of the headings it is under, outermost first. Shared
/// by every section and table under the same headings (finding 4312).
pub type Path = Arc<[Piece]>;

#[derive(Clone)]
pub struct Section {
    pub name: Piece,
    pub depth: u64,
    pub line: u64,
    pub section_path: Path,
    pub end_line: u64,
}
#[derive(Clone)]
pub struct Table {
    pub header: Vec<Piece>,
    pub rows: Vec<Vec<Piece>>,
    pub row_lines: Vec<u64>,
    pub line: u64,
    pub section_path: Path,
}
#[derive(Clone)]
pub struct Code {
    pub lang: Option<Piece>,
    pub value: Piece,
    pub line: u64,
}
#[derive(Clone)]
pub struct Contained {
    pub name: Piece,
    pub depth: u64,
    pub line: u64,
    pub container: &'static str,
}
#[derive(Clone)]
pub struct Document {
    pub sections: Vec<Section>,
    pub tables: Vec<Table>,
    pub code_blocks: Vec<Code>,
    pub contained: Vec<Contained>,
    /// Each heading name as written, beside the name a reader sees, where the two differ
    /// ([`seen_name`]); most documents hold none.
    pub seen: Vec<(Piece, Box<str>)>,
}

/// `lineCount`
pub fn line_count(text: &str) -> u64 {
    if text.is_empty() {
        return 0;
    }
    text.strip_suffix('\n').unwrap_or(text).split('\n').count() as u64
}

/// What the model's strings are read against: the text, and where each of its lines starts (a
/// node's position is its lines; its offsets are UTF-16 units).
struct Source<'t> {
    text: &'t Arc<str>,
    starts: Vec<usize>,
}

impl<'t> Source<'t> {
    fn of(text: &'t Arc<str>) -> Source<'t> {
        let mut starts = vec![0];
        starts.extend(memchr::memchr_iter(b'\n', text.as_bytes()).map(|i| i + 1));
        Source { text, starts }
    }

    /// The bytes of the lines `node` was written on.
    fn lines_of<N: MdNode>(&self, node: &N) -> std::ops::Range<usize> {
        let line = |at: At| node.at(at).and_then(|l| usize::try_from(l).ok());
        let (Some(first), Some(last)) = (line(At::StartLine), line(At::EndLine)) else {
            return 0..0;
        };
        let start = self.starts.get(first.saturating_sub(1)).copied();
        let end = self.starts.get(last).copied().unwrap_or(self.text.len());
        start.map_or(0..0, |start| start..end.max(start))
    }

    /// `value`, read from `node`: a piece of the text where `node`'s lines hold it as written.
    fn piece<N: MdNode>(&self, node: &N, value: &str) -> Piece {
        Piece::found(self.text, self.lines_of(node), value)
    }
}

fn collect_code<N: MdNode>(src: &Source<'_>, node: &N, into: &mut Vec<Code>) {
    if node.kind() == "code" {
        into.push(Code {
            lang: node.lang().map(|l| src.piece(node, l)),
            value: src.piece(node, node.value().unwrap_or_default()),
            line: node.line(),
        });
        return;
    }
    for child in node.kids() {
        collect_code(src, child, into);
    }
}

fn container_of<N: MdNode>(node: &N) -> Option<&'static str> {
    match node.kind() {
        "listItem" => Some("list item"),
        "blockquote" => Some("blockquote"),
        "footnoteDefinition" => Some("footnote definition"),
        _ => None,
    }
}
fn walk_contained<N: MdNode>(
    src: &Source<'_>,
    node: &N,
    container: Option<&'static str>,
    out: &mut Vec<Contained>,
    seen: &mut Vec<(Piece, Box<str>)>,
) {
    if let (true, Some(container)) = (node.kind() == "heading", container) {
        let name = src.piece(node, &heading_name(node));
        note_seen(seen, node, &name);
        out.push(Contained {
            name,
            depth: node.depth().unwrap_or(0),
            line: node.line(),
            container,
        });
    }
    for child in node.kids() {
        walk_contained(src, child, container_of(child).or(container), out, seen);
    }
}

/// A table node as the model holds it: its header, its rows, each row's line, its own line.
fn table_of<N: MdNode>(src: &Source<'_>, node: &N, section_path: Path) -> Table {
    let mut rows: Vec<Vec<Piece>> = node
        .kids()
        .iter()
        .map(|row| {
            row.kids()
                .iter()
                .map(|cell| {
                    let mut out = String::new();
                    node_text(cell, &mut out);
                    src.piece(cell, trim_str(&out))
                })
                .collect()
        })
        .collect();
    let header = if rows.is_empty() {
        Vec::new()
    } else {
        rows.remove(0)
    };
    Table {
        header,
        rows,
        row_lines: node.kids().iter().skip(1).map(MdNode::line).collect(),
        line: node.line(),
        section_path,
    }
}

/// Whether a table can sit inside `node`: a list, a list item, a blockquote or a footnote
/// definition (a table is a block; a paragraph or a heading holds none).
fn holds_blocks<N: MdNode>(node: &N) -> bool {
    matches!(
        node.kind(),
        "list" | "listItem" | "blockquote" | "footnoteDefinition"
    )
}

/// The tables inside a container at the top level (a list, a blockquote, a footnote definition),
/// at any depth, in document order.
fn collect_nested_tables<'n, N: MdNode>(node: &'n N, out: &mut Vec<&'n N>) {
    if !holds_blocks(node) {
        return;
    }
    for child in node.kids() {
        if child.kind() == "table" {
            out.push(child);
        } else {
            collect_nested_tables(child, out);
        }
    }
}

/// The path of the names `names` lists, the one made last when it is the same: consecutive
/// sections and tables under the same headings share one.
fn path_of(last: &mut Option<(Vec<usize>, Path)>, at: Vec<usize>, names: &[Piece]) -> Path {
    if let Some((was, path)) = last
        && *was == at
    {
        return Arc::clone(path);
    }
    let path: Path = at.iter().filter_map(|i| names.get(*i).cloned()).collect();
    *last = Some((at, Arc::clone(&path)));
    path
}

/// `buildDocument`, `sectionsOf` and the contained headings, in one pass over the top level. The
/// strings are pieces of `text` where it holds them as written.
pub fn build<N: MdNode>(root: &N, text: &Arc<str>) -> Document {
    let src = Source::of(text);
    let mut sections: Vec<Section> = Vec::new();
    let mut tables = Vec::new();
    // The open headings by depth, as indexes of `sections`.
    let mut stack: Vec<Option<usize>> = Vec::new();
    let mut names: Vec<Piece> = Vec::new();
    let mut last_table_path = None;
    let mut nested = Vec::new();
    let mut seen: Vec<(Piece, Box<str>)> = Vec::new();
    let no_path: Path = Arc::from([]);
    for node in root.kids() {
        match node.kind() {
            "heading" => {
                let name = src.piece(node, &heading_name(node));
                note_seen(&mut seen, node, &name);
                let depth = node.depth().unwrap_or(0);
                stack.resize(usize_of(depth.saturating_sub(1)), None);
                stack.push(Some(sections.len()));
                names.push(name.clone());
                sections.push(Section {
                    name,
                    depth,
                    line: node.line(),
                    section_path: Arc::clone(&no_path),
                    end_line: 0,
                });
            }
            "table" => {
                let at: Vec<usize> = stack.iter().flatten().copied().collect();
                let section_path = path_of(&mut last_table_path, at, &names);
                tables.push(table_of(&src, node, section_path));
            }
            _ => {
                // A table in a list item or a blockquote is one of the document's tables too, under
                // the headings open where its container is (eess bug 0292, finding 6089: stock
                // 8595143 read the top level only). It comes after every top-level table, so a
                // consumer that takes the first matching table takes a top-level one when there is.
                let mut found = Vec::new();
                collect_nested_tables(node, &mut found);
                if !found.is_empty() {
                    let at: Vec<usize> = stack.iter().flatten().copied().collect();
                    let path: Path = at.iter().filter_map(|i| names.get(*i).cloned()).collect();
                    nested.extend(
                        found
                            .into_iter()
                            .map(|t| table_of(&src, t, Arc::clone(&path))),
                    );
                }
            }
        }
    }
    tables.extend(nested);
    // `sectionsOf`: a heading closes every open section at its depth or deeper.
    let end = line_count(text);
    let mut open: Vec<usize> = Vec::new();
    let mut last_path = None;
    for i in 0..sections.len() {
        while open
            .last()
            .is_some_and(|o| sections[*o].depth >= sections[i].depth)
        {
            let closed = open.pop().unwrap_or(0);
            // JavaScript's `line - 1` on a number: a heading at line 0 gives -1; lines here start at 1.
            sections[closed].end_line = sections[i].line.saturating_sub(1);
        }
        sections[i].section_path = path_of(&mut last_path, open.clone(), &names);
        sections[i].end_line = end;
        open.push(i);
    }
    let mut code_blocks = Vec::new();
    collect_code(&src, root, &mut code_blocks);
    let mut contained = Vec::new();
    walk_contained(&src, root, None, &mut contained, &mut seen);
    Document {
        sections,
        tables,
        code_blocks,
        contained,
        seen,
    }
}

/// Keeps heading `node`'s name as a reader sees it beside `name`, where the two differ and no
/// heading written the same way has given it already.
fn note_seen<N: MdNode>(seen: &mut Vec<(Piece, Box<str>)>, node: &N, name: &Piece) {
    if let Some(s) = seen_name(node, name.as_str())
        && !seen
            .iter()
            .any(|(w, x)| w.as_str() == name.as_str() && **x == *s)
    {
        seen.push((name.clone(), s.into()));
    }
}

/// [`build`] for a text no document holds: the model reads a copy of it.
pub fn build_of<N: MdNode>(root: &N, text: &str) -> Document {
    build(root, &Arc::from(text))
}

impl Table {
    /// The table as `documents` and `buildDocument` send it.
    pub fn json(&self) -> Value {
        json!({ "header": strs(&self.header), "rows": self.rows.iter().map(|r| strs(r)).collect::<Vec<_>>(), "rowLines": self.row_lines, "line": self.line, "sectionPath": strs(&self.section_path) })
    }
}

impl Document {
    /// Whether a heading named `written` answers `test`: by its name as written, or by the name a
    /// reader sees (eess bug 0681, finding 6118: `haveSection`, `areNamed`, `areInSection` and
    /// every reading of a section by name take both, so markup around a heading's text never hides
    /// it from a rule that names it).
    pub fn answers(&self, written: &str, test: impl Fn(&str) -> bool) -> bool {
        test(written)
            || self
                .seen
                .iter()
                .any(|(w, s)| w.as_str() == written && test(s))
    }
    pub fn document_json(&self) -> Value {
        json!({
            "sections": self.sections.iter().map(|s| json!({ "name": s.name.as_str(), "depth": s.depth, "line": s.line })).collect::<Vec<_>>(),
            "tables": self.tables.iter().map(Table::json).collect::<Vec<_>>(),
            "codeBlocks": self.code_blocks.iter().map(|c| json!({ "lang": c.lang.as_deref(), "value": c.value.as_str(), "line": c.line })).collect::<Vec<_>>(),
        })
    }
    pub fn sections_json(&self) -> Value {
        self.sections
            .iter()
            .map(|s| json!({ "name": s.name.as_str(), "depth": s.depth, "line": s.line, "sectionPath": strs(&s.section_path), "endLine": s.end_line }))
            .collect()
    }
    /// `sectionPathAt` for every line from 1 to `lines`.
    pub fn section_paths(&self, lines: u64) -> Value {
        (1..=lines)
            .map(|line| {
                self.sections
                    .iter()
                    .filter(|s| s.line <= line && line <= s.end_line)
                    .map(|s| s.name.as_str())
                    .collect::<Vec<&str>>()
            })
            .collect()
    }
    pub fn sections_matching<'a>(
        &'a self,
        name: &'a Name,
        depth: Option<u64>,
    ) -> impl Iterator<Item = &'a Section> {
        self.sections.iter().filter(move |s| {
            depth.is_none_or(|d| s.depth == d) && self.answers(&s.name, |n| name.matches(n))
        })
    }
    pub fn title(&self) -> Option<&str> {
        self.sections
            .first()
            .filter(|s| s.depth == 1)
            .map(|s| s.name.as_str())
    }
}

pub struct NotesQuery {
    pub name: Name,
    pub depth: Option<u64>,
    pub from: Option<u64>,
    pub to: Option<u64>,
}

fn is_near_miss(found: &str, declared: &str) -> bool {
    found != declared && collapse(found).to_lowercase() == collapse(declared).to_lowercase()
}

/// `headingNotes`
pub fn heading_notes(doc: &Document, q: &NotesQuery) -> Value {
    let within = |line: u64| q.from.unwrap_or(1) <= line && q.to.is_none_or(|to| line <= to);
    let mut notes: Vec<(u64, Value)> = Vec::new();
    let mut push = |line: u64, heading: &str, kind: &str, depth: u64, note: String| {
        notes.push((
            line,
            json!({ "line": line, "heading": heading, "kind": kind, "depth": depth, "note": note }),
        ));
    };
    if let Some(depth) = q.depth {
        for s in &doc.sections {
            if !within(s.line) || s.depth == depth || !doc.answers(&s.name, |n| q.name.matches(n)) {
                continue;
            }
            push(
                s.line,
                &s.name,
                "depth",
                s.depth,
                format!("\"{}\" at line {} is at depth {}", s.name, s.line, s.depth),
            );
        }
    }
    if let Name::Exact(name) = &q.name {
        for s in &doc.sections {
            if !within(s.line) || !is_near_miss(&s.name, name) {
                continue;
            }
            push(
                s.line,
                &s.name,
                "near miss",
                s.depth,
                format!(
                    "the heading \"{}\" at line {} differs from \"{}\" only by case or spacing",
                    s.name, s.line, name
                ),
            );
        }
    }
    for h in &doc.contained {
        if !within(h.line) || !doc.answers(&h.name, |n| q.name.matches(n)) {
            continue;
        }
        push(
            h.line,
            &h.name,
            h.container,
            h.depth,
            format!(
                "the heading \"{}\" at line {} is inside a {}, which does not start a section",
                h.name, h.line, h.container
            ),
        );
    }
    notes.sort_by_key(|n| n.0);
    notes.into_iter().map(|n| n.1).collect()
}

/// Why a line-1 `---` block was read as Markdown, and the block's last line.
pub struct NotRead {
    pub because: String,
    pub last_line: u64,
}

/// `titleFault`
pub fn title_fault(
    doc: &Document,
    name: Option<&Name>,
    not_read: Option<&NotRead>,
) -> Option<String> {
    let first = doc.sections.first();
    let meant = doc
        .contained
        .iter()
        .find(|h| h.depth == 1 && first.is_none_or(|f| h.line < f.line));
    let note = meant.map_or(String::new(), |m| {
        format!(
            "; the heading \"{}\" at line {} is inside a {}, which does not start a section",
            m.name, m.line, m.container
        )
    });
    let Some(first) = first else {
        return Some(format!("no title: the document has no heading{note}"));
    };
    let not_read_note = match not_read {
        Some(n) if first.line <= n.last_line => format!(
            "; it is in the line-1 `---` block, read as Markdown, not as front matter, because {}",
            n.because
        ),
        _ => String::new(),
    };
    let Some(title) = doc.title() else {
        return Some(format!(
            "no title: the first heading, \"{}\" at line {}, is at depth {}{}{}",
            first.name, first.line, first.depth, note, not_read_note
        ));
    };
    match name {
        Some(name) if !name.matches(title) => Some(format!(
            "the title \"{}\" (line {}) is not \"{}\"{}",
            title,
            first.line,
            name.written(),
            not_read_note
        )),
        _ => None,
    }
}

pub struct RowsQuery {
    pub section: Option<Name>,
    pub columns: Vec<(String, Re)>,
    pub first: bool,
}

/// `matchTableRows`: each row with its cells, its line, its table's index, and `get` for every role.
pub fn table_rows(doc: &Document, q: &RowsQuery) -> Value {
    let mut out = Vec::new();
    let matching = doc.tables.iter().enumerate().filter(|(_, t)| {
        q.section.as_ref().is_none_or(|s| {
            t.section_path
                .iter()
                .any(|h| doc.answers(h, |n| s.matches(n)))
        }) && q
            .columns
            .iter()
            .all(|(_, re)| t.header.iter().any(|h| re.test_str(h)))
    });
    for (index, table) in matching.take(if q.first { 1 } else { usize::MAX }) {
        let located: Vec<(&str, Option<usize>)> = q
            .columns
            .iter()
            .map(|(role, re)| {
                (
                    role.as_str(),
                    table.header.iter().position(|h| re.test_str(h)),
                )
            })
            .collect();
        for (row_index, cells) in table.rows.iter().enumerate() {
            let get: serde_json::Map<String, Value> = located
                .iter()
                .map(|(role, at)| {
                    (
                        (*role).to_string(),
                        Value::from(at.and_then(|i| cells.get(i)).map_or("", Piece::as_str)),
                    )
                })
                .collect();
            out.push(json!({ "cells": strs(cells), "rowIndex": row_index, "line": table.row_lines.get(row_index).copied().unwrap_or(table.line), "table": index, "get": get }));
        }
    }
    Value::Array(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> Document {
        let parsed = crate::parse::parse_full(text);
        build_of(&parsed.root, text)
    }

    /// eess bug 0292 (finding 6089): a table in a blockquote or a list item reaches the model, under
    /// the headings open where its container is, after every top-level table; so `matchTableRows`'
    /// first mode takes a top-level table when one matches, and a nested one when only it does.
    /// Stock 8595143 read the top level only.
    #[test]
    fn a_table_in_a_list_item_or_a_blockquote_is_one_of_the_documents_tables() {
        let top = "# Top\n\n| Name | Value |\n| ---- | ----- |\n| a    | 1     |\n";
        let quote = "# Quote\n\n> | Name | Value |\n> | ---- | ----- |\n> | b    | 2     |\n";
        let list =
            "# List\n\n- item:\n\n  | Name | Value |\n  | ---- | ----- |\n  | c    | 3     |\n";
        for (text, cell, line) in [(top, "a", 5), (quote, "b", 5), (list, "c", 7)] {
            let d = doc(text);
            assert_eq!(d.tables.len(), 1, "{text}");
            let t = &d.tables[0];
            assert_eq!(t.rows[0][0].as_str(), cell);
            assert_eq!(t.row_lines, [line]);
            assert_eq!(
                t.section_path.iter().map(Piece::as_str).collect::<Vec<_>>(),
                [text.lines().next().unwrap_or("").trim_start_matches("# ")]
            );
        }
        // A nested example before the real top-level table: first mode takes the top-level one.
        let both = "# ADR\n\n## Enforcement\n\n> | Tier | Mechanism |\n> | --- | --- |\n> | 9 | example |\n\n| Tier | Mechanism |\n| --- | --- |\n| 1 | real |\n";
        let d = doc(both);
        assert_eq!(d.tables.len(), 2);
        let q = RowsQuery {
            section: None,
            columns: vec![("tier".into(), Re::fixed("tier", "i"))],
            first: true,
        };
        let rows = table_rows(&d, &q);
        assert_eq!(rows[0]["cells"][1], "real");
        assert_eq!(rows.as_array().map(Vec::len), Some(1));
        let all = table_rows(&d, &RowsQuery { first: false, ..q });
        assert_eq!(all.as_array().map(Vec::len), Some(2));
    }
}

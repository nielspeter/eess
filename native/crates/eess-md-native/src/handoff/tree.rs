//! A document's tree as the JSON text eess-md's parser gives, written from this parser's own tree
//! (finding 4543): [`adapt`](super::adapt::adapt)'s steps on the typed nodes, then the nodes written
//! as `serde_json` writes the adapted value (`node_json`, `adapt`, `to_string`), key for key and
//! byte for byte, without building a JSON value. A tree read through the seam (`read`, `fm` and
//! `plain`) is a parse and this: 1.7 to 1.9 times faster than a parse and the value, one thread.
//!
//! The steps are the adapter's, in its order, on the same byte positions; where the typed tree
//! cannot say what the value would (a position moved below zero, a node kind the parser options
//! never make, a mark left on a node that does not take it), the text is the value's, made the old
//! way: the same text, by the same code.
use crate::num::i64_of;
use std::collections::HashMap;

use markdown::mdast::{AlignKind, Node, ReferenceKind};
use markdown::unist::{Point, Position};
use serde_json::Value;

use super::adapt::{Container, Units, item_width, prefix};

/// Why the typed steps leave a tree to the value's.
struct Unsupported;

type Steps<T> = Result<T, Unsupported>;

/// The tree of `text` as JSON text: what `crate::cmd::documents::raw(text, front_matter)` gives,
/// written (`null` where the parser refuses the text).
pub fn tree_text(text: &str, front_matter: bool) -> String {
    typed(text, front_matter)
        .unwrap_or_else(|Unsupported| crate::cmd::documents::tree_value_text(text, front_matter))
}

/// A tree [`adapted`] as JSON text, as the value's `to_string` writes it; `None` only where
/// [`adapted`] would have refused it.
pub fn node_bytes(node: &Node) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    write(node, &mut out).ok()?;
    Some(out)
}

/// The typed steps' text, or `None` where they leave it to the value's (for the proofs: how many
/// trees the typed steps write).
pub fn typed_text(text: &str, front_matter: bool) -> Option<String> {
    typed(text, front_matter).ok()
}

/// The typed steps' text, or why they leave it to the value's.
fn typed(text: &str, front_matter: bool) -> Steps<String> {
    let options = crate::front_matter::options(text, front_matter);
    let Ok(mut node) = markdown::to_mdast(text, &options) else {
        return Ok(Value::Null.to_string());
    };
    adapt(&mut node, text)?;
    let mut out = Vec::with_capacity(text.len() * 8);
    write(&node, &mut out)?;
    String::from_utf8(out).map_err(|_| Unsupported)
}

/// `adapt`'s steps on `tree`, the parse of `text`, where they say what the value would and the
/// tree holds only nodes the value's readers know: `false` leaves the tree to the value's way (the
/// tree may then be partly adapted, and is not to be read).
pub fn adapted(tree: &mut Node, text: &str) -> bool {
    adapt(tree, text).is_ok() && written(tree)
}

/// Whether every node of the tree is one [`write_node`] writes (and [`MdNode`] reads).
fn written(node: &Node) -> bool {
    kind_of(node).is_some() && node.children().is_none_or(|c| c.iter().all(written))
}

/// The `type` the value gives a node [`write_node`] writes.
fn kind_of(node: &Node) -> Option<&'static str> {
    Some(match node {
        Node::Root(_) => "root",
        Node::Paragraph(_) => "paragraph",
        Node::Blockquote(_) => "blockquote",
        Node::Emphasis(_) => "emphasis",
        Node::Strong(_) => "strong",
        Node::Delete(_) => "delete",
        Node::TableRow(_) => "tableRow",
        Node::TableCell(_) => "tableCell",
        Node::Text(_) => "text",
        Node::InlineCode(_) => "inlineCode",
        Node::Html(_) => "html",
        Node::Yaml(_) => "yaml",
        Node::Toml(_) => "toml",
        Node::Break(_) => "break",
        Node::ThematicBreak(_) => "thematicBreak",
        Node::Heading(_) => "heading",
        Node::List(_) => "list",
        Node::ListItem(_) => "listItem",
        Node::Code(_) => "code",
        Node::Definition(_) => "definition",
        Node::Link(_) => "link",
        Node::Image(_) => "image",
        Node::LinkReference(_) => "linkReference",
        Node::ImageReference(_) => "imageReference",
        Node::FootnoteDefinition(_) => "footnoteDefinition",
        Node::FootnoteReference(_) => "footnoteReference",
        Node::Table(_) => "table",
        _ => return None,
    })
}

/// A point of a node's `position`.
#[derive(Clone, Copy)]
pub enum At {
    StartLine,
    StartColumn,
    StartOffset,
    EndLine,
    EndColumn,
    EndOffset,
}

/// A document's tree as eess-md's parser gives it, read field by field: the adapted JSON value, or
/// the parser's typed tree after [`adapted`] (finding 4620: the same fields, without building the
/// value). A reader written over this reads both alike, and the value is what a tree the typed
/// steps leave to it is read as.
pub trait MdNode: Sized {
    /// `type`
    fn kind(&self) -> &str;
    /// `children`, or none
    fn kids(&self) -> &[Self];
    /// `value` (text, inline code, HTML, YAML, TOML, code)
    fn value(&self) -> Option<&str>;
    /// `checked` (a list item's)
    fn checked(&self) -> Option<bool>;
    /// `lang` (a code block's)
    fn lang(&self) -> Option<&str>;
    /// `depth` (a heading's)
    fn depth(&self) -> Option<u64>;
    /// `url` (a link's, an image's, a definition's)
    fn url(&self) -> Option<&str>;
    /// `title` (a link's, an image's, a definition's), where it is text
    fn title(&self) -> Option<&str>;
    /// `alt` (an image's, an image reference's)
    fn alt(&self) -> Option<&str>;
    /// `identifier` (a definition's, a reference's, a footnote's)
    fn identifier(&self) -> Option<&str>;
    /// Whether it has `children` (a parent, even of none).
    fn has_kids(&self) -> bool;
    /// Whether it has a `position`.
    fn has_position(&self) -> bool;
    /// A number of its `position`, where it is a whole number (`pointer(…).as_u64()`).
    fn at(&self, at: At) -> Option<u64>;
    /// `position.start.line`, or 0 (`line_of`).
    fn line(&self) -> u64 {
        self.at(At::StartLine).unwrap_or(0)
    }
}

impl MdNode for Value {
    fn kind(&self) -> &str {
        self.get("type").and_then(Value::as_str).unwrap_or_default()
    }
    fn kids(&self) -> &[Self] {
        self.get("children")
            .and_then(Value::as_array)
            .map_or(&[], Vec::as_slice)
    }
    fn value(&self) -> Option<&str> {
        self.get("value").and_then(Value::as_str)
    }
    fn checked(&self) -> Option<bool> {
        self.get("checked").and_then(Value::as_bool)
    }
    fn lang(&self) -> Option<&str> {
        self.get("lang").and_then(Value::as_str)
    }
    fn depth(&self) -> Option<u64> {
        self.get("depth").and_then(Value::as_u64)
    }
    fn url(&self) -> Option<&str> {
        self.get("url").and_then(Value::as_str)
    }
    fn title(&self) -> Option<&str> {
        self.get("title").and_then(Value::as_str)
    }
    fn alt(&self) -> Option<&str> {
        self.get("alt").and_then(Value::as_str)
    }
    fn identifier(&self) -> Option<&str> {
        self.get("identifier").and_then(Value::as_str)
    }
    fn has_kids(&self) -> bool {
        self.get("children").is_some()
    }
    fn has_position(&self) -> bool {
        self.get("position").is_some()
    }
    fn at(&self, at: At) -> Option<u64> {
        self.pointer(match at {
            At::StartLine => "/position/start/line",
            At::StartColumn => "/position/start/column",
            At::StartOffset => "/position/start/offset",
            At::EndLine => "/position/end/line",
            At::EndColumn => "/position/end/column",
            At::EndOffset => "/position/end/offset",
        })
        .and_then(Value::as_u64)
    }
}

impl MdNode for Node {
    fn kind(&self) -> &str {
        kind_of(self).unwrap_or_default()
    }
    fn kids(&self) -> &[Self] {
        self.children().map_or(&[], Vec::as_slice)
    }
    fn value(&self) -> Option<&str> {
        match self {
            Node::Text(x) => Some(&x.value),
            Node::InlineCode(x) => Some(&x.value),
            Node::Html(x) => Some(&x.value),
            Node::Yaml(x) => Some(&x.value),
            Node::Toml(x) => Some(&x.value),
            Node::Code(x) => Some(&x.value),
            _ => None,
        }
    }
    fn checked(&self) -> Option<bool> {
        match self {
            Node::ListItem(x) => x.checked,
            _ => None,
        }
    }
    fn lang(&self) -> Option<&str> {
        match self {
            Node::Code(x) => x.lang.as_deref(),
            _ => None,
        }
    }
    fn depth(&self) -> Option<u64> {
        match self {
            Node::Heading(x) => Some(u64::from(x.depth)),
            _ => None,
        }
    }
    fn url(&self) -> Option<&str> {
        match self {
            Node::Link(x) => Some(&x.url),
            Node::Image(x) => Some(&x.url),
            Node::Definition(x) => Some(&x.url),
            _ => None,
        }
    }
    fn title(&self) -> Option<&str> {
        match self {
            Node::Link(x) => x.title.as_deref(),
            Node::Image(x) => x.title.as_deref(),
            Node::Definition(x) => x.title.as_deref(),
            _ => None,
        }
    }
    fn alt(&self) -> Option<&str> {
        match self {
            Node::Image(x) => Some(&x.alt),
            Node::ImageReference(x) => Some(&x.alt),
            _ => None,
        }
    }
    fn identifier(&self) -> Option<&str> {
        match self {
            Node::Definition(x) => Some(&x.identifier),
            Node::LinkReference(x) => Some(&x.identifier),
            Node::ImageReference(x) => Some(&x.identifier),
            Node::FootnoteDefinition(x) => Some(&x.identifier),
            Node::FootnoteReference(x) => Some(&x.identifier),
            _ => None,
        }
    }
    fn has_kids(&self) -> bool {
        self.children().is_some()
    }
    fn has_position(&self) -> bool {
        self.position().is_some()
    }
    fn at(&self, at: At) -> Option<u64> {
        let p = self.position()?;
        Some(match at {
            At::StartLine => p.start.line,
            At::StartColumn => p.start.column,
            At::StartOffset => p.start.offset,
            At::EndLine => p.end.line,
            At::EndColumn => p.end.column,
            At::EndOffset => p.end.offset,
        } as u64)
    }
}

/// `adapt`, on the typed tree.
fn adapt(tree: &mut Node, text: &str) -> Steps<()> {
    if text.contains('\t') {
        let mut line_starts = vec![0];
        line_starts.extend(
            text.bytes()
                .enumerate()
                .filter(|(_, b)| *b == b'\n')
                .map(|(i, _)| i + 1),
        );
        columns_from_offsets(tree, &line_starts);
    }
    let mut marks = HashMap::new();
    on_bytes(tree, text.as_bytes(), &mut Vec::new(), false, &mut marks)?;
    let units = Units::of(text);
    visit(tree, units.as_ref(), false, &mut marks)?;
    if !marks.is_empty() {
        // A mark on a node `visit` does not read: the value would write it.
        return Err(Unsupported);
    }
    if text.starts_with('\u{feff}') {
        uncount_mark(tree);
    }
    Ok(())
}

/// Where a list item ends when the next item's marker ends it (`ends_after_next_marker`), by the
/// item's place in memory: nothing moves a list item between `on_bytes` and `visit`.
type Marks = HashMap<usize, Point>;

fn key(node: &Node) -> usize {
    std::ptr::from_ref(node) as usize
}

fn start(node: &Node) -> Option<&Point> {
    node.position().map(|p| &p.start)
}

fn end(node: &Node) -> Option<&Point> {
    node.position().map(|p| &p.end)
}

/// `number(node, "/position/<end>/offset")` and the like: 0 where there is no position.
fn start_offset(node: &Node) -> usize {
    start(node).map_or(0, |p| p.offset)
}

fn end_offset(node: &Node) -> usize {
    end(node).map_or(0, |p| p.offset)
}

/// `move_point`: a point's column and offset moved by `by`; below zero is the value's.
fn move_point(point: &mut Point, by: i64) -> Steps<()> {
    let moved = |n: usize| {
        i64::try_from(n)
            .ok()
            .and_then(|n| n.checked_add(by))
            .and_then(|n| usize::try_from(n).ok())
            .ok_or(Unsupported)
    };
    point.column = moved(point.column)?;
    point.offset = moved(point.offset)?;
    Ok(())
}

/// A byte order mark is no column: every column on line 1 is one less than this parser's. Every
/// offset counts it (finding 6096, eess bug 0669: see `adapt::uncount_mark`).
fn uncount_mark(node: &mut Node) {
    if let Some(position) = node.position_mut() {
        for point in [&mut position.start, &mut position.end] {
            if point.offset > 0 && point.line == 1 {
                point.column = point.column.saturating_sub(1).max(1);
            }
        }
    }
    if let Some(children) = node.children_mut() {
        for child in children {
            uncount_mark(child);
        }
    }
}

fn columns_from_offsets(node: &mut Node, line_starts: &[usize]) {
    if let Some(position) = node.position_mut() {
        for point in [&mut position.start, &mut position.end] {
            if let Some(start) = line_starts
                .get(point.line.saturating_sub(1))
                .filter(|start| **start <= point.offset)
            {
                point.column = point.offset - start + 1;
            }
        }
    }
    if let Some(children) = node.children_mut() {
        for child in children {
            columns_from_offsets(child, line_starts);
        }
    }
}

/// `STARTS_AFTER_INDENT`
fn starts_after_indent(node: &Node) -> bool {
    matches!(
        node,
        Node::Paragraph(_)
            | Node::Blockquote(_)
            | Node::Heading(_)
            | Node::List(_)
            | Node::ListItem(_)
            | Node::ThematicBreak(_)
            | Node::Table(_)
            | Node::TableRow(_)
            | Node::TableCell(_)
            | Node::Definition(_)
            | Node::FootnoteDefinition(_)
    )
}

fn checked(node: &Node) -> Option<bool> {
    match node {
        Node::ListItem(item) => item.checked,
        _ => None,
    }
}

fn line_ends_after_unclosed_code(
    node: &mut Node,
    text: &[u8],
    containers: &[Container],
    unclosed: &mut bool,
) -> Steps<()> {
    let Some(children) = node.children_mut() else {
        return Ok(());
    };
    let count = children.len();
    for (index, child) in children.iter_mut().enumerate() {
        let (start, end_at) = (start_offset(child), end_offset(child));
        if matches!(child, Node::Text(_))
            && let Some(slice) = text.get(start..end_at)
        {
            let mut escaped = false;
            for byte in slice {
                if *byte == b'`' && !escaped {
                    *unclosed = true;
                }
                escaped = *byte == b'\\' && !escaped;
            }
        }
        if matches!(child, Node::Text(_) | Node::Break(_))
            && *unclosed
            && index + 1 < count
            && end(child).map_or(0, |p| p.column) == 1
        {
            let line = &text[end_at.min(text.len())..];
            let line = &line[..line.iter().position(|b| *b == b'\n').unwrap_or(line.len())];
            if let Some(taken) = prefix(line, containers).filter(|taken| *taken > 0)
                && let Some(position) = child.position_mut()
            {
                move_point(&mut position.end, i64_of(taken))?;
            }
        }
        line_ends_after_unclosed_code(child, text, containers, unclosed)?;
    }
    Ok(())
}

/// A text value's continuation lines without their indentation.
fn unindented(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut after_break = false;
    for c in value.chars() {
        if after_break && matches!(c, ' ' | '\t') {
            continue;
        }
        after_break = c == '\n';
        out.push(c);
    }
    out
}

/// The differences that are read off the source, on this parser's own byte positions (as
/// `adapt.rs`'s `on_bytes` on the JSON tree).
fn on_bytes(
    node: &mut Node,
    text: &[u8],
    containers: &mut Vec<Container>,
    after_task_box: bool,
    marks: &mut Marks,
) -> Steps<()> {
    if let Node::List(list) = node {
        flatten_nested_lists(list);
    }
    if starts_after_indent(node) && !after_task_box {
        start_after_indent(node, text)?;
    }
    if matches!(node, Node::Paragraph(_)) && !containers.is_empty() {
        line_ends_after_unclosed_code(node, text, containers, &mut false)?;
    }
    let own_start = start_offset(node);
    let container = match node {
        Node::Blockquote(_) => Some(Container::Quote),
        Node::ListItem(_) => Some(item_width(text, own_start)),
        Node::FootnoteDefinition(_) => Some(Container::Other),
        _ => None,
    };
    let task = checked(node).is_some();
    let is_list = matches!(node, Node::List(_));
    let Some(children) = node.children_mut() else {
        return Ok(());
    };
    if let Some(container) = container {
        containers.push(container);
    }
    let first_paragraph = children
        .iter()
        .position(|c| matches!(c, Node::Paragraph(_)));
    for index in 0..children.len() {
        if let Node::Text(t) = &mut children[index]
            && (t.value.contains("\n\t") || t.value.contains("\n "))
        {
            t.value = unindented(&t.value);
        }
        start_at_escape(children, index, own_start, text)?;
        on_bytes(
            &mut children[index],
            text,
            containers,
            task && first_paragraph == Some(index),
            marks,
        )?;
        heading_after_definitions(children, index, text);
    }
    if containers.iter().any(|c| matches!(c, Container::Quote)) {
        quotes_end_on_next_line(children, text, containers);
    }
    if container.is_some() {
        containers.pop();
    }
    if is_list {
        items_end_after_next_marker(children, text, marks);
    }
    Ok(())
}

/// A list that holds a list: the inner list's items are the outer list's next items.
fn flatten_nested_lists(list: &mut markdown::mdast::List) {
    while list.children.iter().any(|c| matches!(c, Node::List(_))) {
        let mut items = Vec::with_capacity(list.children.len() + 1);
        for child in list.children.drain(..) {
            match child {
                Node::List(inner) => items.extend(inner.children),
                other => items.push(other),
            }
        }
        list.children = items;
    }
}

/// A block that starts after spaces or tabs: the other parser starts it where its content does.
fn start_after_indent(node: &mut Node, text: &[u8]) -> Steps<()> {
    let (start, end_at) = (start_offset(node), end_offset(node));
    if let Some(position) = node.position_mut() {
        let indent = text.get(start..end_at).map_or(0, |rest| {
            rest.iter()
                .take_while(|b| matches!(**b, b' ' | b'\t'))
                .count()
        });
        if indent > 0 && start + indent < end_at {
            move_point(&mut position.start, i64_of(indent))?;
        }
    }
    Ok(())
}

/// Text that opens with a character escape: the other parser starts it at the backslash.
fn start_at_escape(
    children: &mut [Node],
    index: usize,
    own_start: usize,
    text: &[u8],
) -> Steps<()> {
    if !matches!(children[index], Node::Text(_)) || children[index].position().is_none() {
        return Ok(());
    }
    let start = start_offset(&children[index]);
    let before = if index == 0 {
        own_start
    } else {
        end_offset(&children[index - 1])
    };
    if start > before
        && text.get(start - 1) == Some(&b'\\')
        && let Some(position) = children[index].position_mut()
    {
        move_point(&mut position.start, -1)?;
    }
    Ok(())
}

/// A heading with an underline, straight after definitions: the other parser starts the heading
/// where that block starts.
fn heading_after_definitions(children: &mut [Node], index: usize, text: &[u8]) {
    if !matches!(children[index], Node::Heading(_))
        || text.get(start_offset(&children[index])) == Some(&b'#')
    {
        return;
    }
    let mut first = index;
    while first > 0
        && matches!(children[first - 1], Node::Definition(_))
        && end(&children[first - 1]).map_or(0, |p| p.line) + 1
            == start(&children[first]).map_or(0, |p| p.line)
    {
        first -= 1;
    }
    if first < index
        && let Some(start) = start(&children[first]).cloned()
        && let Some(position) = children[index].position_mut()
    {
        position.start = start;
    }
}

/// Inside a block quote, a quote or list that the next line closes by opening another container
/// ends, for the other parser, on that next line, after the markers of the containers that go on.
fn quotes_end_on_next_line(children: &mut [Node], text: &[u8], containers: &[Container]) {
    for index in 0..children.len().saturating_sub(1) {
        if !matches!(children[index], Node::Blockquote(_) | Node::List(_))
            || !matches!(
                children[index + 1],
                Node::Blockquote(_) | Node::List(_) | Node::FootnoteDefinition(_)
            )
        {
            continue;
        }
        let (next_line, next_column, next_offset) =
            start(&children[index + 1]).map_or((0, 0, 0), |p| (p.line, p.column, p.offset));
        if next_line != end(&children[index]).map_or(0, |p| p.line) + 1
            || next_column == 0
            || next_offset + 1 < next_column
        {
            continue;
        }
        let line_start = next_offset + 1 - next_column;
        let line = &text[line_start.min(text.len())..];
        let line = &line[..line.iter().position(|b| *b == b'\n').unwrap_or(line.len())];
        if let (Some(taken), Some(position)) =
            (prefix(line, containers), children[index].position_mut())
        {
            position.end = Point::new(next_line, taken + 1, line_start + taken);
        }
    }
}

/// An item whose last block runs to the start of the next item's line (a code fence that never
/// closes): the other parser ends that item after the next item's marker (kept in `marks`).
fn items_end_after_next_marker(children: &[Node], text: &[u8], marks: &mut Marks) {
    for index in 0..children.len().saturating_sub(1) {
        let next_start = start_offset(&children[index + 1]);
        let last_end = children[index]
            .children()
            .and_then(|c| c.last())
            .map(end_offset);
        if last_end != Some(next_start) {
            continue;
        }
        if let Container::Item(width) = item_width(text, next_start) {
            let Some(mut at) = start(&children[index + 1]).cloned() else {
                continue;
            };
            at.column += width;
            at.offset += width;
            marks.insert(key(&children[index]), at);
        }
    }
}

fn visit(node: &mut Node, units: Option<&Units>, in_quote: bool, marks: &mut Marks) -> Steps<()> {
    let mark = if marks.is_empty() {
        None
    } else {
        marks.remove(&key(node))
    };
    if let (Some(units), Some(position)) = (units, node.position_mut()) {
        units.typed_point(&mut position.start);
        units.typed_point(&mut position.end);
    }
    let quote = in_quote || matches!(node, Node::Blockquote(_));
    if let Some(children) = node.children_mut() {
        for child in children {
            visit(child, units, quote, marks)?;
        }
    }
    if let Node::ListItem(item) = node
        && item.checked.is_some()
        && let Some(Node::Paragraph(paragraph)) = item.children.first_mut()
        && !matches!(paragraph.children.first(), Some(Node::Text(_)))
        && let Some(position) = paragraph.position.as_mut()
    {
        move_point(&mut position.start, -4)?;
    }
    if let Node::Link(link) = node
        && link.children.iter().any(|c| matches!(c, Node::Link(_)))
    {
        let mut flat = Vec::with_capacity(link.children.len());
        for child in link.children.drain(..) {
            match child {
                Node::Link(inner) => flat.extend(inner.children),
                other => flat.push(other),
            }
        }
        link.children = flat;
    }
    if let Node::List(list) = node {
        for item in &mut list.children {
            let Node::ListItem(item) = item else {
                continue;
            };
            if !item.spread {
                continue;
            }
            let inner = item.children.windows(2).any(|pair| {
                start(&pair[1]).map_or(0, |p| p.line) > end(&pair[0]).map_or(0, |p| p.line) + 1
            });
            if !inner {
                item.spread = false;
            }
        }
    }
    let (children, position, spread) = match node {
        Node::List(x) => (&x.children, &mut x.position, Some(&mut x.spread)),
        Node::ListItem(x) => (&x.children, &mut x.position, None),
        Node::FootnoteDefinition(x) => (&x.children, &mut x.position, None),
        _ => {
            return if mark.is_some() {
                Err(Unsupported)
            } else {
                Ok(())
            };
        }
    };
    let last_end = children.last().and_then(end).cloned();
    match spread {
        Some(spread) if in_quote => {
            if let (Some(last), Some(own)) = (last_end.as_ref(), position.as_ref())
                && own.end.line >= last.line + 2
            {
                *spread = true;
            }
        }
        _ => {
            if let (Some(last), Some(position)) = (last_end, position.as_mut()) {
                position.end = last;
            }
        }
    }
    if let Some(mut at) = mark {
        if let Some(units) = units {
            units.typed_point(&mut at);
        }
        if let Some(position) = position.as_mut() {
            position.end = at;
        }
    }
    Ok(())
}

/// Writes JSON as `serde_json` writes a value.
struct Out<'a>(&'a mut Vec<u8>);

impl Out<'_> {
    fn raw(&mut self, s: &str) {
        self.0.extend_from_slice(s.as_bytes());
    }
    fn number(&mut self, n: usize) {
        let mut digits = [0u8; 20];
        let mut i = digits.len();
        let mut n = n;
        loop {
            i -= 1;
            digits[i] = b'0' + u8::try_from(n % 10).unwrap_or(0);
            n /= 10;
            if n == 0 {
                break;
            }
        }
        self.0.extend_from_slice(&digits[i..]);
    }
    fn string(&mut self, s: &str) -> Steps<()> {
        serde_json::to_writer(&mut *self.0, s).map_err(|_| Unsupported)
    }
    /// `,"key":`
    fn key(&mut self, key: &str) {
        self.raw(",\"");
        self.raw(key);
        self.raw("\":");
    }
    fn point(&mut self, p: &Point) {
        self.raw("{\"line\":");
        self.number(p.line);
        self.raw(",\"column\":");
        self.number(p.column);
        self.raw(",\"offset\":");
        self.number(p.offset);
        self.raw("}");
    }
    fn position(&mut self, position: Option<&Position>) {
        if let Some(p) = position {
            self.raw(",\"position\":{\"start\":");
            self.point(&p.start);
            self.raw(",\"end\":");
            self.point(&p.end);
            self.raw("}");
        }
    }
    fn children(&mut self, children: &[Node]) -> Steps<()> {
        self.raw(",\"children\":[");
        for (i, child) in children.iter().enumerate() {
            if i > 0 {
                self.raw(",");
            }
            write_node(child, self)?;
        }
        self.raw("]");
        Ok(())
    }
    fn text_field(&mut self, key: &str, value: &str) -> Steps<()> {
        self.key(key);
        self.string(value)
    }
    /// An optional member: written where the parser's tree has it.
    fn optional(&mut self, key: &str, value: Option<&String>) -> Steps<()> {
        match value {
            Some(v) => self.text_field(key, v),
            None => Ok(()),
        }
    }
    /// A member the adapter adds as `null` at the end when the parser's tree leaves it out.
    fn null_if_none<T>(&mut self, key: &str, value: Option<&T>) {
        if value.is_none() {
            self.key(key);
            self.raw("null");
        }
    }
    fn bool(&mut self, key: &str, value: bool) {
        self.key(key);
        self.raw(if value { "true" } else { "false" });
    }
    fn open(&mut self, kind: &str) {
        self.raw("{\"type\":\"");
        self.raw(kind);
        self.raw("\"");
    }
    fn reference(&mut self, kind: ReferenceKind) {
        self.key("referenceType");
        self.raw(match kind {
            ReferenceKind::Shortcut => "\"shortcut\"",
            ReferenceKind::Collapsed => "\"collapsed\"",
            ReferenceKind::Full => "\"full\"",
        });
    }
}

fn write(node: &Node, out: &mut Vec<u8>) -> Steps<()> {
    write_node(node, &mut Out(out))
}

/// One node as the derived `Serialize` writes it (`type` first, the members in their order, an
/// absent optional member left out), and the adapter's `null` members after them.
fn write_node(node: &Node, out: &mut Out) -> Steps<()> {
    match node {
        Node::Root(x) => parent(out, "root", &x.children, x.position.as_ref()),
        Node::Paragraph(x) => parent(out, "paragraph", &x.children, x.position.as_ref()),
        Node::Blockquote(x) => parent(out, "blockquote", &x.children, x.position.as_ref()),
        Node::Emphasis(x) => parent(out, "emphasis", &x.children, x.position.as_ref()),
        Node::Strong(x) => parent(out, "strong", &x.children, x.position.as_ref()),
        Node::Delete(x) => parent(out, "delete", &x.children, x.position.as_ref()),
        Node::TableRow(x) => parent(out, "tableRow", &x.children, x.position.as_ref()),
        Node::TableCell(x) => parent(out, "tableCell", &x.children, x.position.as_ref()),
        Node::Text(x) => literal(out, "text", &x.value, x.position.as_ref()),
        Node::InlineCode(x) => literal(out, "inlineCode", &x.value, x.position.as_ref()),
        Node::Html(x) => literal(out, "html", &x.value, x.position.as_ref()),
        Node::Yaml(x) => literal(out, "yaml", &x.value, x.position.as_ref()),
        Node::Toml(x) => literal(out, "toml", &x.value, x.position.as_ref()),
        Node::Break(x) => void(out, "break", x.position.as_ref()),
        Node::ThematicBreak(x) => void(out, "thematicBreak", x.position.as_ref()),
        Node::Heading(_) | Node::List(_) | Node::ListItem(_) | Node::Code(_) | Node::Table(_) => {
            write_block(node, out)
        }
        Node::Definition(_)
        | Node::Link(_)
        | Node::Image(_)
        | Node::LinkReference(_)
        | Node::ImageReference(_)
        | Node::FootnoteDefinition(_)
        | Node::FootnoteReference(_) => write_reference(node, out),
        // Math and MDX: constructs the parser options never turn on.
        _ => Err(Unsupported),
    }
}

/// A heading, list, list item, code block or table, with the fields of its own.
fn write_block(node: &Node, out: &mut Out) -> Steps<()> {
    match node {
        Node::Heading(x) => {
            out.open("heading");
            out.children(&x.children)?;
            out.position(x.position.as_ref());
            out.key("depth");
            out.number(usize::from(x.depth));
            out.raw("}");
            Ok(())
        }
        Node::List(x) => {
            out.open("list");
            out.children(&x.children)?;
            out.position(x.position.as_ref());
            out.bool("ordered", x.ordered);
            if let Some(start) = x.start {
                out.key("start");
                out.number(start as usize);
            }
            out.bool("spread", x.spread);
            out.null_if_none("start", x.start.as_ref());
            out.raw("}");
            Ok(())
        }
        Node::ListItem(x) => {
            out.open("listItem");
            out.children(&x.children)?;
            out.position(x.position.as_ref());
            out.bool("spread", x.spread);
            if let Some(checked) = x.checked {
                out.bool("checked", checked);
            }
            out.null_if_none("checked", x.checked.as_ref());
            out.raw("}");
            Ok(())
        }
        Node::Code(x) => {
            out.open("code");
            out.text_field("value", &x.value)?;
            out.position(x.position.as_ref());
            out.optional("lang", x.lang.as_ref())?;
            out.optional("meta", x.meta.as_ref())?;
            out.null_if_none("lang", x.lang.as_ref());
            out.null_if_none("meta", x.meta.as_ref());
            out.raw("}");
            Ok(())
        }
        Node::Table(x) => {
            out.open("table");
            out.children(&x.children)?;
            out.position(x.position.as_ref());
            out.raw(",\"align\":[");
            for (i, align) in x.align.iter().enumerate() {
                if i > 0 {
                    out.raw(",");
                }
                out.raw(match align {
                    AlignKind::Left => "\"left\"",
                    AlignKind::Right => "\"right\"",
                    AlignKind::Center => "\"center\"",
                    AlignKind::None => "null",
                });
            }
            out.raw("]}");
            Ok(())
        }
        _ => Err(Unsupported),
    }
}

/// A node that names a target: a definition, link, image, reference or footnote.
fn write_reference(node: &Node, out: &mut Out) -> Steps<()> {
    match node {
        Node::Definition(x) => {
            out.open("definition");
            out.position(x.position.as_ref());
            out.text_field("url", &x.url)?;
            out.optional("title", x.title.as_ref())?;
            out.text_field("identifier", &x.identifier)?;
            out.optional("label", x.label.as_ref())?;
            out.null_if_none("title", x.title.as_ref());
            out.raw("}");
            Ok(())
        }
        Node::Link(x) => {
            out.open("link");
            out.children(&x.children)?;
            out.position(x.position.as_ref());
            out.text_field("url", &x.url)?;
            out.optional("title", x.title.as_ref())?;
            out.null_if_none("title", x.title.as_ref());
            out.raw("}");
            Ok(())
        }
        Node::Image(x) => {
            out.open("image");
            out.position(x.position.as_ref());
            out.text_field("alt", &x.alt)?;
            out.text_field("url", &x.url)?;
            out.optional("title", x.title.as_ref())?;
            out.null_if_none("title", x.title.as_ref());
            out.raw("}");
            Ok(())
        }
        Node::LinkReference(x) => {
            out.open("linkReference");
            out.children(&x.children)?;
            out.position(x.position.as_ref());
            out.reference(x.reference_kind);
            out.text_field("identifier", &x.identifier)?;
            out.optional("label", x.label.as_ref())?;
            out.raw("}");
            Ok(())
        }
        Node::ImageReference(x) => {
            out.open("imageReference");
            out.position(x.position.as_ref());
            out.text_field("alt", &x.alt)?;
            out.reference(x.reference_kind);
            out.text_field("identifier", &x.identifier)?;
            out.optional("label", x.label.as_ref())?;
            out.raw("}");
            Ok(())
        }
        Node::FootnoteDefinition(x) => {
            out.open("footnoteDefinition");
            out.children(&x.children)?;
            out.position(x.position.as_ref());
            out.text_field("identifier", &x.identifier)?;
            out.optional("label", x.label.as_ref())?;
            out.raw("}");
            Ok(())
        }
        Node::FootnoteReference(x) => {
            out.open("footnoteReference");
            out.position(x.position.as_ref());
            out.text_field("identifier", &x.identifier)?;
            out.optional("label", x.label.as_ref())?;
            out.raw("}");
            Ok(())
        }
        _ => Err(Unsupported),
    }
}

fn parent(out: &mut Out, kind: &str, children: &[Node], position: Option<&Position>) -> Steps<()> {
    out.open(kind);
    out.children(children)?;
    out.position(position);
    out.raw("}");
    Ok(())
}

fn literal(out: &mut Out, kind: &str, value: &str, position: Option<&Position>) -> Steps<()> {
    out.open(kind);
    out.text_field("value", value)?;
    out.position(position);
    out.raw("}");
    Ok(())
}

fn void(out: &mut Out, kind: &str, position: Option<&Position>) -> Steps<()> {
    out.open(kind);
    out.position(position);
    out.raw("}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every field a reader reads ([`MdNode`]) is the same on the typed tree after [`adapted`] as on
    /// the value, node for node (finding 4622: the mentions walker and the fix checks read `url`,
    /// `title`, `alt`, `identifier` and whether a node has children).
    fn same_fields(typed: &Node, value: &Value, at: &str) {
        let points = [
            At::StartLine,
            At::StartColumn,
            At::StartOffset,
            At::EndLine,
            At::EndColumn,
            At::EndOffset,
        ];
        assert_eq!(typed.kind(), value.kind(), "{at}: kind");
        let at = format!("{at}/{}", typed.kind());
        assert_eq!(typed.value(), value.value(), "{at}: value");
        assert_eq!(typed.checked(), value.checked(), "{at}: checked");
        assert_eq!(typed.lang(), value.lang(), "{at}: lang");
        assert_eq!(typed.depth(), value.depth(), "{at}: depth");
        assert_eq!(typed.url(), value.url(), "{at}: url");
        assert_eq!(typed.title(), value.title(), "{at}: title");
        assert_eq!(typed.alt(), value.alt(), "{at}: alt");
        assert_eq!(typed.identifier(), value.identifier(), "{at}: identifier");
        assert_eq!(typed.has_kids(), value.has_kids(), "{at}: has children");
        assert_eq!(typed.has_position(), value.has_position(), "{at}: position");
        for point in points {
            assert_eq!(typed.at(point), value.at(point), "{at}: a point");
        }
        assert_eq!(typed.kids().len(), value.kids().len(), "{at}: children");
        for (i, (t, v)) in typed.kids().iter().zip(value.kids()).enumerate() {
            same_fields(t, v, &format!("{at}/{i}"));
        }
    }

    #[test]
    fn the_typed_tree_reads_as_the_value() {
        let texts = [
            "# A\n\npara\n",
            "\u{feff}# Bom\n\nx ü\n",
            "---\ntitle: x\n---\n\n# T\n",
            "- [ ] open\n- [x] done\n- [ ] **bold** first\n",
            "> - a\n>\n> - b\n>\n>\n> > c\n",
            "[http://x](http://x \"t\") [r][] [s] ![i][r] ![alt](u)\n\n[r]: /u 'title'\n[s]: /s\n",
            "x[^1] <a href=\"y\">z</a>\n\n[^1]: note\n    more\n",
            "| a | `b` |\n|:--|--:|\n| 1 | [2](x) |\n",
            "```ts\ncode\n```\n\n<!-- c -->\n\n<div>\nblock\n</div>\n\n---\n",
            "\tcode\n- \titem\n  \tcont\n",
            "😀 ünï [x](y)\n- [ ] 😀\n",
        ];
        for text in texts {
            for front_matter in [true, false] {
                let options = crate::front_matter::options(text, front_matter);
                let mut typed = markdown::to_mdast(text, &options).expect("parses");
                assert!(adapted(&mut typed, text), "{text:?}: typed");
                let mut value =
                    crate::node_json(&markdown::to_mdast(text, &options).expect("parses"));
                super::super::adapt::adapt(&mut value, text);
                same_fields(&typed, &value, &format!("{text:?} {front_matter}"));
            }
        }
    }

    /// The typed steps and the writer give the text the value gives, on texts that take each step
    /// (tabs, a byte order mark, non-ASCII, task items, nested and broken lists, quotes, links
    /// inside links, escapes, definitions before a setext heading, tables, footnotes, front matter).
    #[test]
    fn the_tree_text_is_the_values() {
        let texts = [
            "",
            "# A\n\npara\n",
            "\u{feff}# Bom\n\nx ü\n",
            "---\ntitle: x\n---\n\n# T\n",
            "---\n- [ ] a\n---\n",
            "- [ ] open\n- [x] done\n- [ ] **bold** first\n",
            "1. a\n\n   b\n2. c\n",
            "- a\n```\n- b\n",
            "> - a\n>\n> - b\n>\n>\n> > c\n",
            "> quote\n> - item\n> > inner\n",
            "[http://x](http://x)\n",
            "\\*not em* and `code\nmore\n",
            "> a `b\n> c\n> d\n",
            "[a]: http://x\nHeading\n===\n",
            "| a | b |\n|:--|--:|\n| 1 | 2 |\n",
            "x[^1]\n\n[^1]: note\n    more\n",
            "\tcode\n- \titem\n  \tcont\n",
            "- a\n  - b\n\n  c\n- d\n",
            "![alt](u \"t\") [r][] [s] ![i][r]\n\n[r]: /u 'title'\n",
            "~~del~~ <b>html</b>\n\n<div>\nblock\n</div>\n",
            "  para with indent\n   - item\n",
            "* a\n\n\n* b\n",
            "😀 ünï [x](y)\n- [ ] 😀\n",
        ];
        for text in texts {
            for front_matter in [true, false] {
                let value = crate::cmd::documents::tree_value_text(text, front_matter);
                assert!(
                    typed(text, front_matter).ok().as_ref() == Some(&value),
                    "{text:?} front matter {front_matter}: the typed steps' text is not the value's"
                );
                assert_eq!(tree_text(text, front_matter), value);
            }
        }
    }
}

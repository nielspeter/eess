//! Turn this parser's tree into the tree eess-md's own parser gives. Each step is a difference
//! found by comparing the two, document by document.
use crate::num::{i64_of, usize_of};
use serde_json::{Map, Value};

/// The member at `path` (`/key/key…`, object keys only): `Value::pointer` without its unescaping,
/// which makes a new string for every key (finding 1700).
fn at<'a>(node: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('/')
        .skip(1)
        .try_fold(node, |value, key| value.get(key))
}

/// `map.insert(key, value)` without a new key string when the member is there: in its place, as
/// `insert` leaves it.
fn set(map: &mut Map<String, Value>, key: &str, value: Value) {
    match map.get_mut(key) {
        Some(slot) => *slot = value,
        None => {
            map.insert(key.to_string(), value);
        }
    }
}

/// Byte offsets to UTF-16 units, for a text that is not all ASCII.
pub(super) struct Units {
    map: Vec<u32>,
    line_starts: Vec<usize>,
}

impl Units {
    pub(super) fn of(text: &str) -> Option<Self> {
        if text.is_ascii() {
            return None;
        }
        let bytes = text.as_bytes();
        let mut map = vec![0u32; bytes.len() + 1];
        let mut units = 0u32;
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            let len = if b < 0x80 {
                1
            } else if b < 0xe0 {
                2
            } else if b < 0xf0 {
                3
            } else {
                4
            };
            for k in 0..len {
                if i + k < map.len() {
                    map[i + k] = units;
                }
            }
            units += if len == 4 { 2 } else { 1 };
            i += len;
        }
        map[bytes.len()] = units;
        let mut line_starts = vec![0];
        line_starts.extend(
            bytes
                .iter()
                .enumerate()
                .filter(|(_, b)| **b == b'\n')
                .map(|(i, _)| i + 1),
        );
        Some(Self { map, line_starts })
    }
    pub(super) fn at(&self, byte: usize) -> u64 {
        u64::from(self.map[byte.min(self.map.len() - 1)])
    }
    fn point(&self, point: &mut Map<String, Value>) {
        let number = |v: Option<&Value>| usize_of(v.and_then(Value::as_u64).unwrap_or(0));
        let (line, column, offset) = (
            number(point.get("line")),
            number(point.get("column")),
            number(point.get("offset")),
        );
        let start = self
            .line_starts
            .get(line.saturating_sub(1))
            .copied()
            .unwrap_or(0);
        let units = self.at(start + column.saturating_sub(1)) - self.at(start) + 1;
        set(point, "column", units.into());
        set(point, "offset", self.at(offset).into());
    }
    /// [`Units::point`] on the parser's own point (`super::tree`).
    pub(super) fn typed_point(&self, point: &mut markdown::unist::Point) {
        let start = self
            .line_starts
            .get(point.line.saturating_sub(1))
            .copied()
            .unwrap_or(0);
        let units = self.at(start + point.column.saturating_sub(1)) - self.at(start) + 1;
        point.column = usize_of(units);
        point.offset = usize_of(self.at(point.offset));
    }
}

const NULLS: [(&str, &[&str]); 6] = [
    ("list", &["start"]),
    ("listItem", &["checked"]),
    ("link", &["title"]),
    ("image", &["title"]),
    ("code", &["lang", "meta"]),
    ("definition", &["title"]),
];

fn visit(node: &mut Value, units: Option<&Units>, in_quote: bool) {
    let Some(object) = node.as_object_mut() else {
        return;
    };
    let kind = object
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    // A member the other parser writes as `null` is left out by this one.
    if let Some((_, keys)) = NULLS.iter().find(|(k, _)| *k == kind) {
        for key in *keys {
            if !object.contains_key(*key) {
                object.insert((*key).to_string(), Value::Null);
            }
        }
    }
    // Offsets and columns: bytes there, UTF-16 units here.
    if let (Some(units), Some(position)) = (
        units,
        object.get_mut("position").and_then(Value::as_object_mut),
    ) {
        for end in ["start", "end"] {
            if let Some(point) = position.get_mut(end).and_then(Value::as_object_mut) {
                units.point(point);
            }
        }
    }
    if let Some(children) = object.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            visit(child, units, in_quote || kind == "blockquote");
        }
    }
    if kind == "listItem" && object.get("checked").is_some_and(Value::is_boolean) {
        paragraph_starts_at_box(object);
    }
    if kind == "link" {
        unnest_links(object);
    }
    // A list item ends where its content ends, and a list where its last item ends: except inside
    // a block quote, where the other parser too leaves the list's end after the quote marker of the
    // blank lines that follow it (and calls the list spread when there are two or more of them).
    // Blank lines after a list item make that item "spread" for this parser. For the other, an
    // item is spread only by a blank line between two of its own children.
    if kind == "list" {
        unspread_items(object);
    }
    if kind == "list" || kind == "listItem" || kind == "footnoteDefinition" {
        end_with_last_child(object, &kind, units, in_quote);
    }
}

/// In a task item whose paragraph does not open with plain text, the other parser leaves the
/// paragraph starting at the box; this one starts it after the box.
fn paragraph_starts_at_box(object: &mut Map<String, Value>) {
    let Some(paragraph) = object
        .get_mut("children")
        .and_then(Value::as_array_mut)
        .and_then(|c| c.first_mut())
    else {
        return;
    };
    let is_paragraph = paragraph.get("type").and_then(Value::as_str) == Some("paragraph");
    let opens_with_text = paragraph
        .pointer("/children/0/type")
        .and_then(Value::as_str)
        == Some("text");
    if is_paragraph
        && !opens_with_text
        && let Some(start) = paragraph
            .pointer_mut("/position/start")
            .and_then(Value::as_object_mut)
    {
        for key in ["column", "offset"] {
            let value = start.get(key).and_then(Value::as_i64).unwrap_or(0) - 4;
            set(start, key, value.into());
        }
    }
}

/// A link written as its own text, `[http://x](http://x)`: this parser reads the text as a link
/// of its own inside the link; the other reads it as text.
fn unnest_links(object: &mut Map<String, Value>) {
    let Some(children) = object.get_mut("children").and_then(Value::as_array_mut) else {
        return;
    };
    let mut flat = Vec::with_capacity(children.len());
    for child in children.drain(..) {
        if child.get("type").and_then(Value::as_str) == Some("link") {
            flat.extend(
                child
                    .get("children")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default(),
            );
        } else {
            flat.push(child);
        }
    }
    *children = flat;
}

/// An item this parser calls spread for the blank lines after it is spread for the other only
/// when a blank line falls between two of its own children.
fn unspread_items(object: &mut Map<String, Value>) {
    let line = |node: &Value, path: &str| at(node, path).and_then(Value::as_u64).unwrap_or(0);
    if let Some(items) = object.get_mut("children").and_then(Value::as_array_mut) {
        for item in items.iter_mut() {
            if item.get("spread").and_then(Value::as_bool) != Some(true) {
                continue;
            }
            let inner = item
                .get("children")
                .and_then(Value::as_array)
                .is_some_and(|children| {
                    children.windows(2).any(|pair| {
                        line(&pair[1], "/position/start/line")
                            > line(&pair[0], "/position/end/line") + 1
                    })
                });
            if !inner && let Some(object) = item.as_object_mut() {
                object.insert("spread".into(), Value::Bool(false));
            }
        }
    }
}

/// A list, list item or footnote definition ends where its last child ends (a list in a quote
/// keeps its end and is spread by two or more blank lines after it), or after the next item's
/// marker where `on_bytes` marked it so.
fn end_with_last_child(
    object: &mut Map<String, Value>,
    kind: &str,
    units: Option<&Units>,
    in_quote: bool,
) {
    let last_end = object
        .get("children")
        .and_then(Value::as_array)
        .and_then(|c| c.last())
        .and_then(|c| at(c, "/position/end"))
        .cloned();
    if kind == "list" && in_quote {
        let last_line = last_end
            .as_ref()
            .and_then(|e| e.get("line"))
            .and_then(Value::as_u64);
        let own_line = object
            .get("position")
            .and_then(|p| at(p, "/end/line"))
            .and_then(Value::as_u64);
        if let (Some(last), Some(own)) = (last_line, own_line)
            && own >= last + 2
        {
            object.insert("spread".into(), Value::Bool(true));
        }
    } else if let (Some(end), Some(position)) = (
        last_end,
        object.get_mut("position").and_then(Value::as_object_mut),
    ) {
        set(position, "end", end);
    }
    if let Some(mut end) = object.remove("ends_after_next_marker") {
        if let (Some(units), Some(point)) = (units, end.as_object_mut()) {
            units.point(point);
        }
        if let Some(position) = object.get_mut("position").and_then(Value::as_object_mut) {
            set(position, "end", end);
        }
    }
}

fn number(node: &Value, path: &str) -> usize {
    usize_of(at(node, path).and_then(Value::as_u64).unwrap_or(0))
}

fn move_point(node: &mut Value, end: &str, by: i64) {
    if let Some(point) = node
        .get_mut("position")
        .and_then(|position| position.get_mut(end))
        .and_then(Value::as_object_mut)
    {
        for key in ["column", "offset"] {
            let value = point.get(key).and_then(Value::as_i64).unwrap_or(0) + by;
            set(point, key, value.into());
        }
    }
}

/// A block the other parser starts at its first character, where this one starts it at the
/// indentation before it (one to three spaces before a paragraph, a quote, a heading, a list…).
const STARTS_AFTER_INDENT: [&str; 11] = [
    "paragraph",
    "blockquote",
    "heading",
    "list",
    "listItem",
    "thematicBreak",
    "table",
    "tableRow",
    "tableCell",
    "definition",
    "footnoteDefinition",
];

/// A container around a paragraph: what it takes off the front of each of the paragraph's lines.
#[derive(Clone, Copy)]
pub(super) enum Container {
    Quote,
    /// A list item, and the width of its marker and the spaces after it.
    Item(usize),
    Other,
}

/// How many bytes of `line` the containers take: where the paragraph's own line starts. `None`
/// when the line does not continue every container (a lazy line), or the answer is not known.
pub(super) fn prefix(line: &[u8], containers: &[Container]) -> Option<usize> {
    let mut at = 0;
    for container in containers {
        match container {
            Container::Quote => {
                let spaces = line[at..]
                    .iter()
                    .take(3)
                    .take_while(|b| **b == b' ')
                    .count();
                if line.get(at + spaces) != Some(&b'>') {
                    return None;
                }
                at += spaces + 1;
                if line.get(at) == Some(&b' ') {
                    at += 1;
                }
            }
            Container::Item(width) => {
                if line.len() < at + width || line[at..at + width].iter().any(|b| *b != b' ') {
                    return None;
                }
                at += width;
            }
            Container::Other => return None,
        }
    }
    Some(at)
}

pub(super) fn item_width(text: &[u8], start: usize) -> Container {
    let rest = &text[start.min(text.len())..];
    let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    let marker = digits + 1;
    let spaces = rest
        .get(marker..)
        .map_or(0, |after| after.iter().take_while(|b| **b == b' ').count());
    if rest.get(marker + spaces) == Some(&b'\t') {
        return Container::Other;
    }
    let blank = matches!(rest.get(marker + spaces), None | Some(b'\n' | b'\r'));
    Container::Item(if blank || spaces == 0 || spaces > 4 {
        marker + 1
    } else {
        marker + spaces
    })
}

/// micromark's text tokenizer learns where each line of a paragraph starts (after the containers'
/// markers) only when it reaches that line. A code span that never closes is tried to the end of
/// the paragraph and then given up, and from then on the tokenizer knows every line's start: a
/// line ending read after that ends at that start, not at column 1. Seen where text (or a hard
/// break) ends at a line ending and something else opens the next line.
fn line_ends_after_unclosed_code(
    node: &mut Value,
    text: &[u8],
    containers: &[Container],
    unclosed: &mut bool,
) {
    let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) else {
        return;
    };
    for index in 0..children.len() {
        let kind = children[index]
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let (start, end) = (
            number(&children[index], "/position/start/offset"),
            number(&children[index], "/position/end/offset"),
        );
        if kind == "text"
            && let Some(slice) = text.get(start..end)
        {
            // A backtick left in text, not escaped, is a code span that did not close.
            let mut escaped = false;
            for byte in slice {
                if *byte == b'`' && !escaped {
                    *unclosed = true;
                }
                escaped = *byte == b'\\' && !escaped;
            }
        }
        if (kind == "text" || kind == "break")
            && *unclosed
            && index + 1 < children.len()
            && number(&children[index], "/position/end/column") == 1
        {
            let line = &text[end.min(text.len())..];
            let line = &line[..line.iter().position(|b| *b == b'\n').unwrap_or(line.len())];
            if let Some(taken) = prefix(line, containers).filter(|taken| *taken > 0) {
                move_point(&mut children[index], "end", i64_of(taken));
            }
        }
        line_ends_after_unclosed_code(&mut children[index], text, containers, unclosed);
    }
}

/// The differences that are read off the source, on this parser's own byte positions.
fn on_bytes(node: &mut Value, text: &[u8], containers: &mut Vec<Container>, after_task_box: bool) {
    let kind = node
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if kind == "list" {
        flatten_nested_lists(node);
    }
    // (The paragraph after a task box starts where its text does; the spaces there are its text's.)
    if STARTS_AFTER_INDENT.contains(&kind.as_str())
        && node.get("position").is_some()
        && !after_task_box
    {
        start_after_indent(node, text);
    }
    if kind == "paragraph" && !containers.is_empty() {
        line_ends_after_unclosed_code(node, text, containers, &mut false);
    }
    let own_start = number(node, "/position/start/offset");
    let container = match kind.as_str() {
        "blockquote" => Some(Container::Quote),
        "listItem" => Some(item_width(text, own_start)),
        "footnoteDefinition" => Some(Container::Other),
        _ => None,
    };
    let task = kind == "listItem" && node.get("checked").is_some_and(Value::is_boolean);
    let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) else {
        return;
    };
    if let Some(container) = container {
        containers.push(container);
    }
    let first_paragraph = children
        .iter()
        .position(|c| c.get("type").and_then(Value::as_str) == Some("paragraph"));
    for index in 0..children.len() {
        if children[index].get("type").and_then(Value::as_str) == Some("text") {
            unindent_continuations(&mut children[index]);
        }
        start_at_escape(children, index, own_start, text);
        on_bytes(
            &mut children[index],
            text,
            containers,
            task && first_paragraph == Some(index),
        );
        heading_after_definitions(children, index, text);
    }
    // Inside a block quote, a quote or list that the next line closes by opening another container
    // ends, for the other parser, on that next line, after the markers of the containers that go on.
    if containers.iter().any(|c| matches!(c, Container::Quote)) {
        quotes_end_on_next_line(children, text, containers);
    }
    if container.is_some() {
        containers.pop();
    }
    if kind == "list" {
        items_end_after_next_marker(children, text);
    }
}

/// A list that holds a list: this parser's tree when an item ends inside a code fence that never
/// closes and another item follows. The inner list's items are the outer list's next items.
fn flatten_nested_lists(node: &mut Value) {
    let Some(children) = node.get_mut("children").and_then(Value::as_array_mut) else {
        return;
    };
    while children
        .iter()
        .any(|c| c.get("type").and_then(Value::as_str) == Some("list"))
    {
        let mut items = Vec::with_capacity(children.len() + 1);
        for mut child in children.drain(..) {
            if child.get("type").and_then(Value::as_str) == Some("list") {
                items.extend(
                    child
                        .get_mut("children")
                        .and_then(Value::as_array_mut)
                        .map(std::mem::take)
                        .unwrap_or_default(),
                );
            } else {
                items.push(child);
            }
        }
        *children = items;
    }
}

/// A block that starts after spaces or tabs: the other parser starts it where its content does.
fn start_after_indent(node: &mut Value, text: &[u8]) {
    let (start, end) = (
        number(node, "/position/start/offset"),
        number(node, "/position/end/offset"),
    );
    let indent = text.get(start..end).map_or(0, |rest| {
        rest.iter()
            .take_while(|b| matches!(**b, b' ' | b'\t'))
            .count()
    });
    if indent > 0 && start + indent < end {
        move_point(node, "start", i64_of(indent));
    }
}

/// A continuation line's indentation is not text: this parser leaves a tab there when a
/// container took only part of it.
fn unindent_continuations(child: &mut Value) {
    let indented = child
        .get("value")
        .and_then(Value::as_str)
        .is_some_and(|v| v.contains("\n\t") || v.contains("\n "));
    if indented {
        let value = child["value"].as_str().unwrap_or_default();
        let mut out = String::with_capacity(value.len());
        let mut after_break = false;
        for c in value.chars() {
            if after_break && matches!(c, ' ' | '\t') {
                continue;
            }
            after_break = c == '\n';
            out.push(c);
        }
        child["value"] = out.into();
    }
}

/// Text that opens with a character escape: the other parser starts it at the backslash, this one
/// after it.
fn start_at_escape(children: &mut [Value], index: usize, own_start: usize, text: &[u8]) {
    if children[index].get("type").and_then(Value::as_str) != Some("text")
        || children[index].get("position").is_none()
    {
        return;
    }
    let start = number(&children[index], "/position/start/offset");
    let before = if index == 0 {
        own_start
    } else {
        number(&children[index - 1], "/position/end/offset")
    };
    if start > before && text.get(start - 1) == Some(&b'\\') {
        move_point(&mut children[index], "start", -1);
    }
}

/// A heading with an underline, straight after definitions (one block of content to the parser):
/// the other parser starts the heading where that block starts.
fn heading_after_definitions(children: &mut [Value], index: usize, text: &[u8]) {
    if children[index].get("type").and_then(Value::as_str) != Some("heading")
        || text.get(number(&children[index], "/position/start/offset")) == Some(&b'#')
    {
        return;
    }
    let mut first = index;
    while first > 0
        && children[first - 1].get("type").and_then(Value::as_str) == Some("definition")
        && number(&children[first - 1], "/position/end/line") + 1
            == number(&children[first], "/position/start/line")
    {
        first -= 1;
    }
    if first < index
        && let (Some(start), Some(position)) = (
            at(&children[first], "/position/start").cloned(),
            children[index]
                .get_mut("position")
                .and_then(Value::as_object_mut),
        )
    {
        position.insert("start".into(), start);
    }
}

/// Inside a block quote, a quote or list that the next line closes by opening another container
/// ends, for the other parser, on that next line, after the markers of the containers that go on.
fn quotes_end_on_next_line(children: &mut [Value], text: &[u8], containers: &[Container]) {
    for index in 0..children.len().saturating_sub(1) {
        let kind_of = |node: &Value| {
            node.get("type")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        if !matches!(kind_of(&children[index]).as_str(), "blockquote" | "list")
            || !matches!(
                kind_of(&children[index + 1]).as_str(),
                "blockquote" | "list" | "footnoteDefinition"
            )
        {
            continue;
        }
        let (next_line, next_column, next_offset) = (
            number(&children[index + 1], "/position/start/line"),
            number(&children[index + 1], "/position/start/column"),
            number(&children[index + 1], "/position/start/offset"),
        );
        if next_line != number(&children[index], "/position/end/line") + 1
            || next_column == 0
            || next_offset + 1 < next_column
        {
            continue;
        }
        let line_start = next_offset + 1 - next_column;
        let line = &text[line_start.min(text.len())..];
        let line = &line[..line.iter().position(|b| *b == b'\n').unwrap_or(line.len())];
        if let (Some(taken), Some(position)) = (
            prefix(line, containers),
            children[index]
                .get_mut("position")
                .and_then(Value::as_object_mut),
        ) {
            position.insert("end".into(), serde_json::json!({ "line": next_line, "column": taken + 1, "offset": line_start + taken }));
        }
    }
}

/// An item whose last block runs to the start of the next item's line (a code fence that never
/// closes): the other parser ends that item after the next item's marker.
fn items_end_after_next_marker(children: &mut [Value], text: &[u8]) {
    for index in 0..children.len().saturating_sub(1) {
        let next_start = number(&children[index + 1], "/position/start/offset");
        let last_end = children[index]
            .get("children")
            .and_then(Value::as_array)
            .and_then(|c| c.last())
            .map(|c| number(c, "/position/end/offset"));
        if last_end != Some(next_start) {
            continue;
        }
        if let Container::Item(width) = item_width(text, next_start) {
            let Some(mut end) = at(&children[index + 1], "/position/start").cloned() else {
                continue;
            };
            for key in ["column", "offset"] {
                let moved = end.get(key).and_then(Value::as_u64).unwrap_or(0) + width as u64;
                end[key] = moved.into();
            }
            children[index]["ends_after_next_marker"] = end;
        }
    }
}

/// A byte order mark is no column: every column on line 1 is one less than this parser's. Every
/// offset counts it, so it names its place in the text eess-md read (finding 6096; micromark steps
/// over the mark without counting it, and stock 8595143 slices that text with its offsets, one
/// character early, eess bug 0669).
fn uncount_mark(node: &mut Value) {
    let Some(object) = node.as_object_mut() else {
        return;
    };
    if let Some(position) = object.get_mut("position").and_then(Value::as_object_mut) {
        for end in ["start", "end"] {
            if let Some(point) = position.get_mut(end).and_then(Value::as_object_mut)
                && point.get("line").and_then(Value::as_u64) == Some(1)
                && point.get("offset").and_then(Value::as_u64).unwrap_or(0) > 0
            {
                let column = point.get("column").and_then(Value::as_u64).unwrap_or(1);
                set(point, "column", column.saturating_sub(1).max(1).into());
            }
        }
    }
    if let Some(children) = object.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            uncount_mark(child);
        }
    }
}

/// A tab is one column to micromark; this parser counts it to the next tab stop. Every column is
/// the point's distance from the start of its line.
fn columns_from_offsets(node: &mut Value, line_starts: &[usize]) {
    let Some(object) = node.as_object_mut() else {
        return;
    };
    if let Some(position) = object.get_mut("position").and_then(Value::as_object_mut) {
        for end in ["start", "end"] {
            if let Some(point) = position.get_mut(end).and_then(Value::as_object_mut) {
                let line = usize_of(point.get("line").and_then(Value::as_u64).unwrap_or(1));
                let offset = usize_of(point.get("offset").and_then(Value::as_u64).unwrap_or(0));
                if let Some(start) = line_starts
                    .get(line.saturating_sub(1))
                    .filter(|start| **start <= offset)
                {
                    set(point, "column", (offset - start + 1).into());
                }
            }
        }
    }
    if let Some(children) = object.get_mut("children").and_then(Value::as_array_mut) {
        for child in children {
            columns_from_offsets(child, line_starts);
        }
    }
}

pub fn adapt(tree: &mut Value, text: &str) {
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
    on_bytes(tree, text.as_bytes(), &mut Vec::new(), false);
    let units = Units::of(text);
    visit(tree, units.as_ref(), false);
    if text.starts_with('\u{feff}') {
        uncount_mark(tree);
    }
}

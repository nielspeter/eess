//! The functions of eess-md's `model/html-attributes.ts`, replayed against `html.rs` (and
//! `links::read_html_node`). eess's indexes are UTF-16 units and the native ones bytes: inputs are
//! converted to bytes, answers back to units, against the text they index.
use eess_md_native::html::{self, Attr, HtmlRead, InlineAttr, InlineKind, StartTag, Unfinished};
use markdown::mdast::{Html, Node, Root};
use markdown::unist::{Point, Position};
use serde_json::{Value, json};

/// The UTF-16 index of byte `at` of `text`.
fn units(text: &str, at: usize) -> usize {
    text.get(..at).map_or(at, |s| s.encode_utf16().count())
}

/// The byte of UTF-16 index `at` of `text` (the end of the text past it).
fn byte_of(text: &str, at: usize) -> usize {
    let mut seen = 0;
    for (b, c) in text.char_indices() {
        if seen >= at {
            return b;
        }
        seen += c.len_utf16();
    }
    text.len()
}

fn quote(q: Option<char>) -> Value {
    q.map_or(Value::Null, |c| json!(c.to_string()))
}

fn attr_json(a: &Attr) -> Value {
    json!({ "name": a.name, "value": a.value, "quote": quote(a.quote), "line": a.line })
}

fn unfinished_json(u: &Unfinished, value: &str) -> Value {
    json!({ "name": u.name, "line": u.line, "start": units(value, u.start), "cause": u.cause.name() })
}

/// An `HtmlRead` as eess-md's, its indexes into `value`.
fn read_json(read: &HtmlRead, value: &str) -> Value {
    json!({
        "starts": read.starts.iter().map(|t| json!({
            "name": t.name,
            "attributes": t.attributes.iter().map(attr_json).collect::<Vec<_>>(),
            "line": t.line,
            "start": units(value, t.start),
            "end": units(value, t.end),
        })).collect::<Vec<_>>(),
        "ends": read.ends.iter().map(|e| json!({ "name": e.name, "line": e.line, "start": units(value, e.start) })).collect::<Vec<_>>(),
        "unfinished": read.unfinished.iter().map(|u| unfinished_json(u, value)).collect::<Vec<_>>(),
        "silenced": read.silenced.iter().map(|u| unfinished_json(u, value)).collect::<Vec<_>>(),
    })
}

static NULL: Value = Value::Null;

/// Argument `i`, or null when the call passed fewer.
fn at(input: &[Value], i: usize) -> &Value {
    input.get(i).unwrap_or(&NULL)
}

fn usize_of(v: &Value, what: &str) -> Result<usize, String> {
    v.as_u64()
        .and_then(|n| usize::try_from(n).ok())
        .ok_or_else(|| format!("{what} is not a whole number"))
}

/// A recorded start tag (`HtmlStartTag`) as the native one; its indexes are not read by the
/// functions that take one, and are kept as recorded.
fn start_tag(v: &Value) -> Result<StartTag, String> {
    let attributes = v["attributes"]
        .as_array()
        .ok_or("a tag without attributes")?
        .iter()
        .map(|a| {
            Ok(Attr {
                name: a["name"]
                    .as_str()
                    .ok_or("an attribute without a name")?
                    .to_string(),
                value: a["value"]
                    .as_str()
                    .ok_or("an attribute without a value")?
                    .to_string(),
                quote: match a["quote"].as_str() {
                    None => None,
                    Some("\"") => Some('"'),
                    Some("'") => Some('\''),
                    Some(q) => return Err(format!("a quote `{q}`")),
                },
                line: usize_of(&a["line"], "an attribute's line")?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(StartTag {
        name: v["name"]
            .as_str()
            .ok_or("a tag without a name")?
            .to_string(),
        attributes,
        line: usize_of(&v["line"], "a tag's line")?,
        start: usize_of(&v["start"], "a tag's start")?,
        end: usize_of(&v["end"], "a tag's end")?,
    })
}

fn point(v: &Value, source: Option<&str>) -> Result<Point, String> {
    let offset = usize_of(&v["offset"], "an offset")?;
    Ok(Point {
        line: usize_of(&v["line"], "a line")?,
        column: usize_of(&v["column"], "a column")?,
        offset: source.map_or(offset, |s| byte_of(s, offset)),
    })
}

/// `readHtmlNode(node, context | 'no-source')`.
fn read_html_node(input: &[Value]) -> Result<Value, String> {
    let node = at(input, 0);
    let ctx = match at(input, 1) {
        Value::String(s) if s == "no-source" => None,
        Value::Object(o) => Some((
            o.get("source")
                .and_then(Value::as_str)
                .ok_or("a context without a source")?,
            usize_of(o.get("depth").unwrap_or(&Value::Null), "the depth")?,
        )),
        other => return Err(format!("a context that is neither: {other}")),
    };
    let value = node["value"].as_str().unwrap_or_default();
    let native = if node["type"] == "html" {
        let p = &node["position"];
        Node::Html(Html {
            value: value.to_string(),
            position: Some(Position {
                start: point(&p["start"], ctx.map(|c| c.0))?,
                end: point(&p["end"], ctx.map(|c| c.0))?,
            }),
        })
    } else {
        Node::Root(Root {
            children: Vec::new(),
            position: None,
        })
    };
    let read = eess_md_native::links::read_html_node(&native, ctx);
    Ok(read_json(&read, value))
}

/// The source spans of the `text` nodes under `node`, in UTF-16 units.
fn text_spans(node: &Value, out: &mut Vec<(usize, usize)>) -> Result<(), String> {
    if node["type"] == "text" {
        let p = &node["position"];
        if p.is_object() {
            out.push((
                usize_of(&p["start"]["offset"], "a text's start")?,
                usize_of(&p["end"]["offset"], "a text's end")?,
            ));
        }
        return Ok(());
    }
    for c in node["children"].as_array().into_iter().flatten() {
        text_spans(c, out)?;
    }
    Ok(())
}

/// `inlineTagStarts(container, source, depth)`.
fn inline_tag_starts(input: &[Value]) -> Result<Value, String> {
    let container = at(input, 0);
    let source = at(input, 1).as_str().ok_or("the source is not a string")?;
    let depth = usize_of(at(input, 2), "the depth")?;
    let p = &container["position"];
    if !p.is_object() {
        return Ok(json!([]));
    }
    let from = byte_of(source, usize_of(&p["start"]["offset"], "the start")?);
    let end = byte_of(source, usize_of(&p["end"]["offset"], "the end")?);
    let first_line = usize_of(&p["start"]["line"], "the first line")?;
    let mut spans = Vec::new();
    text_spans(container, &mut spans)?;
    let spans: Vec<(usize, usize)> = spans
        .into_iter()
        .map(|(s, e)| (byte_of(source, s), byte_of(source, e)))
        .collect();
    let starts = html::inline_tag_starts(&spans, from, end, first_line, source, depth);
    Ok(Value::Array(
        starts
            .into_iter()
            .map(|(kind, line)| match kind {
                InlineKind::NotATag => json!({ "kind": "not-a-tag", "line": line }),
                InlineKind::NoHref(name) => json!({ "kind": "no-href", "line": line, "name": name }),
                InlineKind::RefusedTag(name) => {
                    json!({ "kind": "refused-tag", "line": line, "name": name })
                }
                InlineKind::UnquotedSlash(name, attributes) => {
                    json!({ "kind": "unquoted-slash", "line": line, "name": name, "attributes": attributes })
                }
            })
            .collect(),
    ))
}

/// `inlineKind(attributes)`.
fn inline_kind(input: &[Value]) -> Result<Value, String> {
    let attributes = at(input, 0)
        .as_array()
        .ok_or("the attributes are not an array")?
        .iter()
        .map(|a| {
            Ok(InlineAttr {
                name: a["name"]
                    .as_str()
                    .ok_or("an attribute without a name")?
                    .to_string(),
                raw_has_slash: a["raw"]
                    .as_str()
                    .ok_or("an attribute without a raw value")?
                    .contains('/'),
                quoted: a["quoted"] == true,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(match html::inline_kind(&attributes, String::new()) {
        InlineKind::NoHref(_) => json!({ "kind": "no-href" }),
        InlineKind::RefusedTag(_) | InlineKind::NotATag => json!({ "kind": "refused-tag" }),
        InlineKind::UnquotedSlash(_, attributes) => {
            json!({ "kind": "unquoted-slash", "attributes": attributes })
        }
    })
}

/// The answer of one of the module's functions, `{ value }`; `None` when `name` is not one of them.
pub fn call(name: &str, input: &[Value]) -> Option<Result<Value, String>> {
    let answer = match name {
        "readHtmlNode" => read_html_node(input),
        "tokenizeHtml" => (|| {
            let value = at(input, 0).as_str().ok_or("the value is not a string")?;
            let read = html::tokenize_html(
                value,
                usize_of(at(input, 1), "the first line")?,
                *at(input, 2) == true,
            );
            Ok(read_json(&read, value))
        })(),
        "attributeOf" => (|| {
            let tag = start_tag(at(input, 0))?;
            let name = at(input, 1).as_str().ok_or("the name is not a string")?;
            Ok(html::attribute_of(&tag, name).map_or(Value::Null, attr_json))
        })(),
        "isLinkStart" => start_tag(at(input, 0)).map(|t| json!(html::is_link_start(&t))),
        "inlineTagStarts" => inline_tag_starts(input),
        "inlineKind" => inline_kind(input),
        "decodeReferences" => at(input, 0)
            .as_str()
            .map(|t| json!(html::decode_references(t)))
            .ok_or_else(|| "the text is not a string".to_string()),
        _ => return None,
    };
    Some(answer.map(|v| json!({ "value": v })))
}

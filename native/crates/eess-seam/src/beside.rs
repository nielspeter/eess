//! A request's file texts handed beside its JSON rather than inside it (finding 5725): a host that
//! sends the texts of many files it holds (eess-ts's `collectCallsOfFiles`) writes each into the
//! request's JSON and the engine reads each back out, about 30 ms over eess-ts's 806 files, where
//! handing them as strings costs the copy a binding makes of each. Who reads does not change: the
//! engine reads and judges every text as before; only the way it crosses does.
//!
//! The request names a text by its place among those handed: a ts-morph node's `text` written
//! `{"$text": i}` (`{"$node": {"file", "text": {"$text": i}, "kind", "start", "end"}}`), or a file's
//! of a project built by hand the request sends (`{"heldProjects": [{"files": [{"path", "text":
//! {"$text": i}}], "also": […]}]}`, finding 5796). Each named text is put where it is named once the
//! request is read, so every engine reads the request it read before. A request that names a text
//! not handed, or one text twice, is not a request.
use serde_json::{Map, Value};

/// Puts each text of `texts` that `envelope` names where it is named. `carried`: the request's own
/// JSON holds half of a surrogate pair alone, carried as a stand-in (`eess_kernel::carried`), which
/// a text that holds a stand-in's character itself could not be told from: such a request is
/// refused, as one whose JSON held both is.
pub(crate) fn put(
    envelope: &mut Map<String, Value>,
    texts: Vec<String>,
    carried: bool,
) -> Result<(), String> {
    if carried
        && texts
            .iter()
            .any(|t| eess_kernel::carried::holds_stand_in(t))
    {
        return Err("a request that holds half of a surrogate pair alone and a character of U+10D800 to U+10DFFF, which eess-native uses to carry such a half and so cannot tell from one (finding 5401)".to_string());
    }
    let mut texts: Vec<Option<String>> = texts.into_iter().map(Some).collect();
    if let Some(Value::Array(held)) = envelope.get_mut("heldProjects") {
        for project in held.iter_mut().filter_map(Value::as_object_mut) {
            for key in ["files", "also"] {
                let Some(Value::Array(files)) = project.get_mut(key) else {
                    continue;
                };
                for text in files.iter_mut().filter_map(|f| f.get_mut("text")) {
                    if let Some(at) = named(text) {
                        *text = Value::String(taken(&mut texts, at)?);
                    }
                }
            }
        }
    }
    for value in envelope.values_mut() {
        put_in(value, &mut texts)?;
    }
    Ok(())
}

/// [`put`] in `value` and everything it holds.
fn put_in(value: &mut Value, texts: &mut [Option<String>]) -> Result<(), String> {
    match value {
        Value::Array(items) => items.iter_mut().try_for_each(|v| put_in(v, texts)),
        Value::Object(o) => {
            if let Some(Value::Object(node)) = o.get_mut("$node")
                && let Some(text) = node.get_mut("text")
                && let Some(at) = named(text)
            {
                *text = Value::String(taken(texts, at)?);
            }
            o.values_mut().try_for_each(|v| put_in(v, texts))
        }
        _ => Ok(()),
    }
}

/// The place `{"$text": i}` names, or `None` for any other value. A place that is no whole number
/// is named as one past every text, which no request has.
fn named(value: &Value) -> Option<u64> {
    let o = value.as_object()?;
    let at = o.get("$text")?;
    (o.len() == 1).then(|| at.as_u64().unwrap_or(u64::MAX))
}

/// Text `at` of `texts`, taken: `Err` where none was handed there, or it was taken already.
fn taken(texts: &mut [Option<String>], at: u64) -> Result<String, String> {
    let handed = texts.len();
    let slot = usize::try_from(at)
        .ok()
        .and_then(|i| texts.get_mut(i))
        .ok_or_else(|| {
            format!("a node's text named {{\"$text\": {at}}} where {handed} texts were handed")
        })?;
    slot.take()
        .ok_or_else(|| format!("a node's text named {{\"$text\": {at}}} twice"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn envelope(v: Value) -> Map<String, Value> {
        match v {
            Value::Object(o) => o,
            _ => panic!("not an object"),
        }
    }

    /// Each node's text is put where it is named, whatever holds the node; anything else that
    /// looks like a name is left as it is.
    #[test]
    fn each_named_text_is_put_where_its_node_names_it() {
        let mut e = envelope(json!({
            "op": "call",
            "args": [[
                {"$node": {"file": "/b.ts", "text": {"$text": 1}, "kind": "SourceFile"}},
                {"$node": {"file": "/a.ts", "text": {"$text": 0}, "kind": "SourceFile"}},
                {"$node": {"file": "/c.ts", "text": "inline", "kind": "SourceFile"}},
            ], {"data": {"$text": 0}, "$node": {"text": {"$text": 2, "more": 1}}}]
        }));
        put(
            &mut e,
            vec!["a()".into(), "b()".into(), "unused".into()],
            false,
        )
        .unwrap();
        assert_eq!(
            Value::Object(e),
            json!({
                "op": "call",
                "args": [[
                    {"$node": {"file": "/b.ts", "text": "b()", "kind": "SourceFile"}},
                    {"$node": {"file": "/a.ts", "text": "a()", "kind": "SourceFile"}},
                    {"$node": {"file": "/c.ts", "text": "inline", "kind": "SourceFile"}},
                ], {"data": {"$text": 0}, "$node": {"text": {"$text": 2, "more": 1}}}]
            })
        );
    }

    /// A file of a project built by hand names its text as a node does, in its `files` and its
    /// `also`; a name anywhere else in a held project is left as it is.
    #[test]
    fn a_held_project_s_file_texts_are_put_where_they_are_named() {
        let mut e = envelope(json!({
            "op": "rule",
            "heldProjects": [{
                "id": 1, "version": 2, "options": {"text": {"$text": 0}},
                "files": [{"path": "/a.ts", "text": {"$text": 1}}, {"path": "/b.ts", "text": "inline"}],
                "also": [{"path": "/c.ts", "text": {"$text": 0}}],
            }],
            "args": [{"$node": {"file": "/d.ts", "text": {"$text": 2}}}],
        }));
        put(
            &mut e,
            vec!["c()".into(), "a()".into(), "d()".into()],
            false,
        )
        .unwrap();
        assert_eq!(
            Value::Object(e),
            json!({
                "op": "rule",
                "heldProjects": [{
                    "id": 1, "version": 2, "options": {"text": {"$text": 0}},
                    "files": [{"path": "/a.ts", "text": "a()"}, {"path": "/b.ts", "text": "inline"}],
                    "also": [{"path": "/c.ts", "text": "c()"}],
                }],
                "args": [{"$node": {"file": "/d.ts", "text": "d()"}}],
            })
        );
        // Named twice, once by a file and once by a node: refused.
        let mut e = envelope(json!({
            "heldProjects": [{"files": [{"path": "/a.ts", "text": {"$text": 0}}]}],
            "args": [{"$node": {"file": "/a.ts", "text": {"$text": 0}}}],
        }));
        assert!(
            put(&mut e, vec!["a()".into()], false)
                .unwrap_err()
                .contains("twice")
        );
    }

    /// A text not handed, one named twice, or a place that is no number is refused by name.
    #[test]
    fn a_text_not_handed_or_named_twice_is_refused() {
        let node = |at: Value| json!({"$node": {"file": "/a.ts", "text": {"$text": at}}});
        for (args, texts, refused) in [
            (
                json!([node(json!(1))]),
                1,
                "named {\"$text\": 1} where 1 texts",
            ),
            (json!([node(json!(0)), node(json!(0))]), 1, "twice"),
            (json!([node(json!(-1))]), 2, "where 2 texts"),
            (json!([node(json!("0"))]), 2, "where 2 texts"),
        ] {
            let mut e = envelope(json!({ "args": args }));
            let err = put(&mut e, vec![String::new(); texts], false).unwrap_err();
            assert!(err.contains(refused), "{err}");
        }
    }

    /// A request whose JSON carries a lone half refuses a text beside it that holds a stand-in's
    /// character; without a lone half the same text is read as it is.
    #[test]
    fn a_stand_in_beside_a_carried_half_is_refused() {
        let held = "x\u{10D800}y".to_string();
        let mut e = envelope(json!({"args": [{"$node": {"text": {"$text": 0}}}]}));
        assert!(
            put(&mut e, vec![held.clone()], true)
                .unwrap_err()
                .contains("finding 5401")
        );
        put(&mut e, vec![held.clone()], false).unwrap();
        assert_eq!(e["args"][0]["$node"]["text"], json!(held));
    }
}

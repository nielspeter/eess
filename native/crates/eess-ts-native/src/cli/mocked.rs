//! What `explain` reads of a rule file a test's mock of eess-ts's rule loader answered for: each
//! entry's `describeRule()`. The rest of a mocked rule file (`is_mocked`, its entries'
//! `violations()`) is the library's (`eess_ts_native::mocked`), which `check` reads too.
use eess_ts_native::check::mocked::the_call;
use serde_json::Value;

use super::explain::Description;

pub use eess_ts_native::check::mocked::is_mocked;

/// The keys of a `RuleDescription` in the order this program writes them.
const DESCRIPTION: [&str; 6] = ["rule", "id", "because", "suggestion", "docs", "imperative"];

/// `isDescribable(entry) ? entry.describeRule() : left out`, as the command got it.
pub fn description(entry: &Value) -> Result<Option<Description>, String> {
    if entry["kind"] != "object" || entry["describable"] != true {
        return Ok(None);
    }
    let call = the_call(entry, "describeRule")?;
    if call.get("threw").is_some() {
        return Err("a describeRule() that threw, which eess-ts does not catch".to_string());
    }
    let d = call["returned"]
        .as_object()
        .ok_or("a describeRule() that returned no object")?;
    if let Some(key) = d.keys().find(|k| !DESCRIPTION.contains(&k.as_str())) {
        return Err(format!(
            "a description with the key `{key}`, which this program does not write"
        ));
    }
    // JSON.stringify writes the object's keys in its order; this program writes DESCRIPTION's.
    let mut at = 0;
    let in_order = d.keys().all(
        |key| match DESCRIPTION[at..].iter().position(|k| k == key) {
            Some(i) => {
                at += i + 1;
                true
            }
            None => false,
        },
    );
    let text = |key: &str| -> Result<Option<String>, String> {
        match d.get(key) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.clone())),
            Some(other) => Err(format!(
                "a description whose `{key}` is {other}, not a string"
            )),
        }
    };
    Ok(Some(Description {
        rule: text("rule")?.ok_or("a description with no `rule`")?,
        id: text("id")?,
        because: text("because")?,
        suggestion: text("suggestion")?,
        docs: text("docs")?,
        imperative: text("imperative")?,
        in_order,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_description_out_of_order_is_marked_and_one_with_another_key_declined() {
        let entry = |d: Value| serde_json::json!({ "kind": "object", "describable": true, "describeRule": [{ "returned": d }] });
        let ok = description(&entry(serde_json::json!({ "rule": "r", "id": "a/b" }))).unwrap();
        assert_eq!(ok.unwrap().id.as_deref(), Some("a/b"));
        let swapped = description(&entry(serde_json::json!({ "id": "a/b", "rule": "r" })));
        assert!(!swapped.unwrap().unwrap().in_order);
        assert!(description(&entry(serde_json::json!({ "rule": "r", "x": "y" }))).is_err());
        let none = serde_json::json!({ "kind": "object", "describable": false });
        assert!(description(&none).unwrap().is_none());
    }
}

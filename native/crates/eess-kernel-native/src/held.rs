//! Values a host hands over once and names after (finding 5956, step 13): a baseline's hashes and a
//! diff filter's changed files, which every terminal, `isKnown` and `filterNew` read. The host
//! sends the value once (`hold`) and each request after names it (`{"$held": <id>}`) where it
//! sent the whole value; it releases it when its object is collected (`release`).
//!
//! The values live for the process, not for one engine handle: a host asks through several
//! handles (one per depth of host calls, the reporter's), and any of them may read a value another
//! held. Hence one map behind a mutex, which a request locks only to read the value it names.
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use serde_json::Value;

/// The held values, by id, and the next id.
static HELD: Mutex<Option<(u64, HashMap<u64, Value>)>> = Mutex::new(None);

/// Holds `value`: its id, which a request names it by after.
pub fn hold(value: Value) -> u64 {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    let (next, values) = held.get_or_insert_with(|| (1, HashMap::new()));
    let id = *next;
    *next += 1;
    values.insert(id, value);
    id
}

/// Lets the value `id` names go; one never held, or let go already, is no error.
pub fn release(id: u64) {
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, values)) = held.as_mut() {
        values.remove(&id);
    }
}

/// The id a value given as `{"$held": <id>}` names; `None` for a value given whole.
fn named(given: &Value) -> Option<Option<u64>> {
    let o = given.as_object()?;
    let id = o.get("$held")?;
    (o.len() == 1).then(|| id.as_u64())
}

/// `read(value)` of the value `given` stands for: `given` itself, or the held value it names. A
/// name of no held value is refused by name.
pub fn reading<R>(given: &Value, read: impl FnOnce(&Value) -> R) -> Result<R, String> {
    match named(given) {
        None => Ok(read(given)),
        Some(None) => Err(format!("a held value named by {given}, not an id")),
        Some(Some(id)) => {
            let held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
            match held.as_ref().and_then(|(_, values)| values.get(&id)) {
                Some(value) => Ok(read(value)),
                None => Err(format!("no held value {id} (released, or never held)")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_held_value_is_read_by_its_id_until_it_is_released() {
        let id = hold(json!({ "known": ["a"] }));
        let read = |v: &Value| v["known"][0].as_str().map(str::to_string);
        assert_eq!(reading(&json!({ "$held": id }), read), Ok(Some("a".into())));
        assert_eq!(
            reading(&json!({ "known": ["b"] }), read),
            Ok(Some("b".into()))
        );
        release(id);
        assert!(reading(&json!({ "$held": id }), read).is_err());
        assert!(reading(&json!({ "$held": "x" }), read).is_err());
        assert_eq!(
            reading(&json!({ "$held": 1, "other": 2 }), |v| v
                .as_object()
                .map(serde_json::Map::len)),
            Ok(Some(2))
        );
    }

    #[test]
    fn values_held_side_by_side_are_each_read_by_their_own_id() {
        let ids: Vec<u64> = ["a", "b", "c"]
            .iter()
            .map(|k| hold(json!({ "known": [k] })))
            .collect();
        let read = |v: &Value| v["known"][0].as_str().map(str::to_string);
        for (id, k) in ids.iter().zip(["a", "b", "c"]) {
            assert_eq!(reading(&json!({ "$held": id }), read), Ok(Some(k.into())));
        }
        for id in ids {
            release(id);
        }
    }
}

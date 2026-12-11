//! `matching.ts`'s `matchSelections(left, right, opts)`, judged by the kernel library (finding
//! 5291): which strategy the options choose, the pairs, and what each side leaves unmatched or
//! ambiguous. The caller's functions are called on the host, the elements named by their places.
//!
//! `matchSelections({"matchBy", "leftKey", "rightKey"}, leftIds, rightIds)`: each option is whether
//! the caller gave it (its truthiness); each side's ids name its elements by identity (the same
//! element given twice has one id). The host is asked, as the strategy needs:
//!
//! - by a predicate, `{"call": "matrix"}` → `{"values": [<bool>…]}`, `matchBy(l, r)` of every pair,
//!   left by left;
//! - by key, `{"call": "keys", "side": "right" | "left"}` → `{"values": [<key id>…]}`, the side's
//!   keys in its order, each named by a number the host gives equal keys (eess's `Map`), right first
//!   as eess indexes them.
//!
//! The value is `{"pairs": [[l, r]…], "leftUnmatched", "rightUnmatched", "leftAmbiguous"}` (places),
//! or `{"threw": {"name": "TypeError", "message"}}` when neither a predicate nor both keys were given.
use eess_kernel::matching::{Strategy, pair_by_keys, pair_by_predicate, strategy};
use serde_json::{Value, json};

use crate::{HostFn, json_host};

/// `matchSelections`, or `None` for another name.
pub(super) fn called(
    function: &str,
    args: &[Value],
    host: Option<&mut HostFn<'_>>,
) -> Option<Result<Value, String>> {
    if function != "matchSelections" {
        return None;
    }
    Some(answered(args, host).map_err(|e| format!("{function}: {e}")))
}

fn answered(args: &[Value], host: Option<&mut HostFn<'_>>) -> Result<Value, String> {
    let arg = |i: usize| args.get(i).unwrap_or(&Value::Null);
    let given = |key: &str| arg(0).get(key) == Some(&Value::Bool(true));
    let strategy = match strategy(given("matchBy"), given("leftKey"), given("rightKey")) {
        Ok(s) => s,
        Err(message) => return Ok(json!({ "threw": { "name": "TypeError", "message": message } })),
    };
    let ids = |v: &Value| -> Result<Vec<u64>, String> {
        v.as_array()
            .ok_or("a side with no ids")?
            .iter()
            .map(|i| i.as_u64().ok_or_else(|| format!("not an id: {i}")))
            .collect()
    };
    let (left, right) = (ids(arg(1))?, ids(arg(2))?);
    let Some(host) = host else {
        return Err("a function the caller wrote, and no host to call it on".into());
    };
    let mut call = json_host(host);
    let mut values = |call_of: Value, count: usize| -> Result<Vec<Value>, String> {
        let said = call(call_of)?;
        match said.get("values").and_then(Value::as_array) {
            Some(v) if v.len() == count => Ok(v.clone()),
            _ => Err(format!(
                "the host answered {count} values with something else: {said}"
            )),
        }
    };
    let paired = match strategy {
        Strategy::Predicate => {
            let matched = values(json!({ "call": "matrix" }), left.len() * right.len())?
                .iter()
                .map(|v| {
                    v.as_bool()
                        .ok_or_else(|| format!("a match that is not a boolean: {v}"))
                })
                .collect::<Result<Vec<_>, _>>()?;
            pair_by_predicate(&left, &right, &matched)
        }
        Strategy::Keys => {
            let mut keys = |side: &str, count: usize| -> Result<Vec<u64>, String> {
                values(json!({ "call": "keys", "side": side }), count)?
                    .iter()
                    .map(|k| {
                        k.as_u64()
                            .ok_or_else(|| format!("a key the host did not number: {k}"))
                    })
                    .collect()
            };
            let right_keys = keys("right", right.len())?;
            let left_keys = keys("left", left.len())?;
            pair_by_keys(&left_keys, &right_keys)
        }
    };
    Ok(json!({
        "pairs": paired.pairs.iter().map(|(l, r)| json!([l, r])).collect::<Vec<_>>(),
        "leftUnmatched": paired.left_unmatched,
        "rightUnmatched": paired.right_unmatched,
        "leftAmbiguous": paired.left_ambiguous,
    }))
}

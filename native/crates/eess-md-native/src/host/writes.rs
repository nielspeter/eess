//! A cause's member the host holds (an object, a function, a symbol, a bigint a hand-written
//! predicate gave, finding 5737) is written by the host each time stock's reader writes it, there
//! and then (finding 5758): `keyOf`'s `${u.file}`, `String(u.line)` and `${u.message}`, and a door's
//! `${first.element}: ${first.message}`. A reading that writes one the host has not written yet
//! waits for it, and the rule is read again with the answer, as for a predicate's answer:
//!
//!   {"call": "write", "members": [{"held": <i>, "as": "text" | "string"}, …]}
//!       → {"values": [{"text"} | {"threw": {"name", "message"}}, …]}
//!                                                  each in order, none after the first that threw
//!
//! Each write is kept by the member, how it is written, and which of that member's writes in a
//! reading it is, so a rule read again makes each write once.
use std::collections::HashMap;

use eess_kernel::violation::Writing;
use serde_json::{Value, json};

use super::{FRAMES, Frame, Host, Outcome};
use crate::builder::RunError;

/// One write: the member's place, how it is written, and which of its writes in a reading it is.
type Asked = (u64, Writing, usize);

/// A frame's writes: what the host wrote, by write; how many of each member's writes this reading
/// made; those it wants and the host has not made, in order; and whether this reading waits for
/// writes alone.
#[derive(Default)]
pub(super) struct Writes {
    made: HashMap<Asked, Wrote>,
    counted: HashMap<(u64, Writing), usize>,
    wanted: Vec<Asked>,
    waits: bool,
}

impl Writes {
    pub(super) fn start_reading(&mut self) {
        self.counted.clear();
        self.waits = false;
    }
}

/// What a reader's write of a member gives this reading: its text, what JavaScript threw writing
/// it (`name`, `message`), or nothing yet (the host is asked, and the rule read again).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrote {
    Text(String),
    Threw(String, String),
    Waiting,
}

/// `${v}` (`how` [`Writing::Template`]) or `String(v)` ([`Writing::String`]) of a cause's member
/// as the host handed it: one the host holds (`{"$member": {"held"}}`) written by the host, there
/// and then; any other as [`super::js_text`] writes it (both alike for a primitive). A reading that
/// already waits for a predicate's answer, or already ends (a refusal, a throw), wants no write.
pub fn write_member(v: &Value, how: Writing) -> Wrote {
    let Some(held) = v
        .get("$member")
        .and_then(|m| m.get("held"))
        .and_then(Value::as_u64)
    else {
        return Wrote::Text(super::js_text(v));
    };
    FRAMES.with(|f| {
        let mut frames = f.borrow_mut();
        let Some(frame) = frames.last_mut() else {
            return Wrote::Waiting;
        };
        let w = &mut frame.writes;
        let n = w.counted.entry((held, how)).or_default();
        let asked = (held, how, *n);
        *n += 1;
        if let Some(made) = w.made.get(&asked) {
            return made.clone();
        }
        if !wants(frame) {
            return Wrote::Waiting;
        }
        frame.writes.wanted.push(asked);
        frame.writes.waits = true;
        frame.pending = true;
        Wrote::Waiting
    })
}

/// Whether this reading may ask for a write: it waits for nothing but writes, and ends in nothing.
fn wants(frame: &Frame) -> bool {
    frame.outcome.is_none() && (!frame.pending || frame.writes.waits)
}

/// The writes this frame's readings wanted, in order.
pub fn take_wanted_writes() -> Vec<(u64, Writing, usize)> {
    FRAMES.with(|f| {
        f.borrow_mut()
            .last_mut()
            .map(|frame| std::mem::take(&mut frame.writes.wanted))
            .unwrap_or_default()
    })
}

/// Asks the host for `wanted`, in one call, and keeps what it wrote: each in order, none after the
/// first that threw (which the next reading throws).
pub fn write_wanted(host: Option<&Host>, wanted: &[(u64, Writing, usize)]) -> Result<(), RunError> {
    if wanted.is_empty() {
        return Ok(());
    }
    let host = host.ok_or_else(|| {
        RunError::Unsupported("a cause's member the host holds, and no host to write it".into())
    })?;
    let members: Vec<Value> = wanted
        .iter()
        .map(|(held, how, _)| json!({ "held": held, "as": how.name() }))
        .collect();
    let said = host
        .ask(&json!({ "call": "write", "members": members }))
        .map_err(RunError::Unsupported)?;
    let values = said["values"]
        .as_array()
        .ok_or_else(|| RunError::Unsupported("the host's write answer has no values".into()))?;
    let made: Vec<Wrote> = values.iter().map(wrote).collect::<Result<_, _>>()?;
    let ended = made.iter().any(|w| matches!(w, Wrote::Threw(..)));
    if made.len() != wanted.len() && !ended {
        return Err(RunError::Unsupported(
            "the host answered another number of writes than asked".into(),
        ));
    }
    FRAMES.with(|f| {
        if let Some(frame) = f.borrow_mut().last_mut() {
            frame.writes.made.extend(wanted.iter().copied().zip(made));
        }
    });
    Ok(())
}

/// One write as the host answered it.
fn wrote(v: &Value) -> Result<Wrote, RunError> {
    if let Some(t) = v.get("threw") {
        return Ok(Wrote::Threw(
            t["name"].as_str().unwrap_or("Error").to_string(),
            t["message"].as_str().unwrap_or("").to_string(),
        ));
    }
    v["text"]
        .as_str()
        .map(|t| Wrote::Text(t.to_string()))
        .ok_or_else(|| RunError::Unsupported(format!("a member's write with no text: {v}")))
}

/// `${first.element}: ${first.message}` of a door's first cause, written there (finding 5758):
/// both texts, or where the reading ends. A write not made yet ends this reading in `waiting` (the
/// rule is read again, and nothing after the door is written meanwhile); one that threw ends it in
/// that throw.
pub fn door_texts(
    written: Option<&serde_json::Map<String, Value>>,
    own: (&str, &str),
) -> Option<(String, String)> {
    let Some(w) = written else {
        return Some((own.0.to_string(), own.1.to_string()));
    };
    let mut texts = Vec::new();
    for key in ["element", "message"] {
        match w.get(key).map_or(Wrote::Text(own_of(key, own)), |v| {
            write_member(v, Writing::Template)
        }) {
            Wrote::Text(t) => texts.push(t),
            Wrote::Threw(name, message) => {
                super::note(Outcome::Throw { name, message });
                return None;
            }
            Wrote::Waiting => {
                super::note(Outcome::Decline(WAITING.into()));
                return None;
            }
        }
    }
    let message = texts.pop().unwrap_or_default();
    let element = texts.pop().unwrap_or_default();
    Some((element, message))
}

fn own_of(key: &str, own: (&str, &str)) -> String {
    if key == "element" { own.0 } else { own.1 }.to_string()
}

/// The outcome of a reading that waits for a write: never the judgement's, as the rule is read
/// again once the host has written it.
pub const WAITING: &str =
    "a reading that waits for the host to write a cause's member (finding 5758)";

#[cfg(test)]
mod tests {
    use super::*;

    /// A host that writes each member as `<as> <held>`, and throws writing the member 9: what it
    /// was asked, call by call.
    fn host_asked(
        asked: &std::cell::RefCell<Vec<Value>>,
    ) -> impl FnMut(&str) -> Result<String, String> + '_ {
        move |call: &str| {
            let call: Value = serde_json::from_str(call).map_err(|e| e.to_string())?;
            asked.borrow_mut().push(call["members"].clone());
            let mut values = Vec::new();
            for m in call["members"].as_array().into_iter().flatten() {
                if m["held"] == 9 {
                    values.push(json!({ "threw": { "name": "TypeError", "message": "no" } }));
                    break;
                }
                values.push(
                    json!({ "text": format!("{} {}", m["as"].as_str().unwrap_or(""), m["held"]) }),
                );
            }
            Ok(json!({ "values": values }).to_string())
        }
    }

    /// Finding 5758: a reading waits for the writes it wants, all asked in one call in its order,
    /// and the rule read again makes each write once, by which of its member's writes it is.
    #[test]
    fn a_member_the_host_holds_is_written_once_per_write_a_reading_makes() {
        let asked = std::cell::RefCell::new(Vec::new());
        let mut answer = host_asked(&asked);
        let host = Host::new(&mut answer);
        let held = |at: u64| json!({ "$member": { "held": at } });
        super::super::open_frame();
        let read = || {
            super::super::start_reading();
            [
                write_member(&held(0), Writing::Template),
                write_member(&held(0), Writing::Template),
                write_member(&held(1), Writing::String),
                write_member(&json!(7), Writing::Template),
            ]
        };
        assert_eq!(
            read()[..3],
            [Wrote::Waiting, Wrote::Waiting, Wrote::Waiting]
        );
        let wanted = take_wanted_writes();
        assert!(write_wanted(Some(&host), &wanted).is_ok());
        let again = read();
        assert!(take_wanted_writes().is_empty());
        super::super::close_frame();
        assert_eq!(
            again,
            [
                Wrote::Text("text 0".into()),
                Wrote::Text("text 0".into()),
                Wrote::Text("string 1".into()),
                Wrote::Text("7".into()),
            ]
        );
        assert_eq!(asked.borrow().len(), 1);
    }

    /// Finding 5759: none is written after one that threw, and a reading that ends wants no more.
    #[test]
    fn nothing_is_written_after_a_write_that_threw() {
        let asked = std::cell::RefCell::new(Vec::new());
        let mut answer = host_asked(&asked);
        let host = Host::new(&mut answer);
        super::super::open_frame();
        super::super::start_reading();
        write_member(&json!({ "$member": { "held": 9 } }), Writing::Template);
        write_member(&json!({ "$member": { "held": 2 } }), Writing::Template);
        let wanted = take_wanted_writes();
        assert!(write_wanted(Some(&host), &wanted).is_ok());
        super::super::start_reading();
        let first = write_member(&json!({ "$member": { "held": 9 } }), Writing::Template);
        super::super::note(Outcome::Throw {
            name: "TypeError".into(),
            message: "no".into(),
        });
        let after = write_member(&json!({ "$member": { "held": 2 } }), Writing::Template);
        let wanted_after = take_wanted_writes();
        super::super::close_frame();
        assert_eq!(first, Wrote::Threw("TypeError".into(), "no".into()));
        assert_eq!(after, Wrote::Waiting);
        assert!(wanted_after.is_empty());
    }
}

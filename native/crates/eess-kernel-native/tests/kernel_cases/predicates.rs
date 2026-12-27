//! `undecided.ts`'s `membership` and `partition`, and `matching.ts`'s `matchSelections`, replayed
//! against the kernel's run of the instruction list it compiles (`undecided::list::evaluate`, ADR-025
//! amendment 3) and `matching::{pair_by_keys, pair_by_predicate}` (findings 5291, 5586). The predicates and options are functions the scenario wrote
//! (`trace/scenarios/kernel-reading.test.ts`), each carrying what it answers as data: a predicate
//! its `answers` (per element: `true`, `false`, its causes, `{"throws"}`, or `{"value"}` its `test`
//! returns) or its `turns` (the same, per turn of the case: each call of such a predicate, of any of
//! them, takes the next turn, so the answers pin the order and number of the calls), and one
//! `and()`, `or()` or `not()` made the `tree` it was made from (`id` naming one made once and used
//! twice); a key option its side's `leftKeys` or `rightKeys`, a `matchBy` its `pairs`. Each is
//! called as the host would call it. A partition's elements may hold a hole (`{"$hole"}`), and a
//! predicate may add elements as it is asked (`grows`: each call of its `test` appends the next, as
//! the scenario's pushes it), so the walk is replayed as stock walks (finding 5720).
//!
//! `kleene.test` and `kleene.undecided` (`written/`, recorded from stock by
//! `record/kernel-predicate-doors.mjs`, finding 6164) are a member of `kleene(predicates, op)` asked
//! of the `kleene` the case's receiver made: one root, a `kleene` whatever its inputs, asked by its
//! own door, its answer read as the host's `kleene` reads it (`test`'s `=== true`, `undecided`'s
//! causes).
use std::collections::HashMap;

use eess_kernel::matching::{Paired, Strategy, pair_by_keys, pair_by_predicate, strategy};
use eess_kernel::undecided::list::{Asked, Host, Ran, Stop, evaluate};
use eess_kernel::undecided::{Door, Node, Op, Program, Undecided, refuse_undecided};
use serde_json::{Value, json};

static NULL: Value = Value::Null;

fn at(input: &[Value], i: usize) -> &Value {
    input.get(i).unwrap_or(&NULL)
}

fn is_function(v: Option<&Value>) -> bool {
    v.and_then(|f| f.get("$notData")) == Some(&json!("function"))
}

/// A leaf the scenario wrote: what it answers, by element or by turn.
enum Leaf<'a> {
    ByElement(&'a Value),
    ByTurn(&'a Value),
}

/// The trees of the recorded predicates, as the host numbers their leaves.
struct Built<'a> {
    leaves: Vec<Leaf<'a>>,
    /// Whether each leaf has an `undecided`.
    three: Vec<bool>,
    /// What each leaf's `test` adds to the elements, one per call.
    grows: Vec<&'a [Value]>,
    slots: HashMap<u64, usize>,
    next_slot: usize,
}

impl<'a> Built<'a> {
    fn leaf(&mut self, data: Leaf<'a>, undecided: bool) -> Node {
        self.leaves.push(data);
        self.three.push(undecided);
        self.grows.push(&[]);
        Node::Leaf {
            leaf: self.leaves.len() - 1,
            truthy: undecided,
        }
    }

    /// A recorded predicate: its tree, or itself a leaf.
    fn predicate(&mut self, p: &'a Value) -> Result<Node, String> {
        if let Some(t) = p.get("tree") {
            return self.spec(t);
        }
        let data = match (p.get("answers"), p.get("turns")) {
            (Some(a), _) => Leaf::ByElement(a),
            (None, Some(t)) => Leaf::ByTurn(t),
            _ => return Err("a predicate with no answers".into()),
        };
        let node = self.leaf(data, is_function(p.get("undecided")));
        if let (Some(grows), Some(last)) = (
            p.get("grows").and_then(Value::as_array),
            self.grows.last_mut(),
        ) {
            *last = grows.as_slice();
        }
        Ok(node)
    }

    /// A tree, each combination of the kind stock makes of its inputs: three-valued when one of
    /// them has `undecided`.
    fn spec(&mut self, t: &'a Value) -> Result<Node, String> {
        let undecided = t.get("undecided") == Some(&Value::Bool(true));
        if let Some(answers) = t.get("leaf") {
            return Ok(self.leaf(Leaf::ByElement(answers), undecided));
        }
        if let Some(turns) = t.get("turns") {
            return Ok(self.leaf(Leaf::ByTurn(turns), undecided));
        }
        let three = |n: &Node| match n {
            Node::Leaf { truthy, .. } => *truthy,
            Node::Kleene(..) | Node::Negated(_) => true,
            Node::Two(..) | Node::Not(_) => false,
        };
        for (key, op) in [("all", Op::All), ("any", Op::Any)] {
            if let Some(list) = t.get(key) {
                let inputs = list
                    .as_array()
                    .ok_or("a combination with no list")?
                    .iter()
                    .map(|x| self.spec(x))
                    .collect::<Result<Vec<_>, _>>()?;
                if !inputs.iter().any(three) {
                    return Ok(Node::Two(op, inputs));
                }
                let slot = match t.get("id").and_then(Value::as_u64) {
                    Some(id) if self.slots.contains_key(&id) => self.slots[&id],
                    id => {
                        let slot = self.next_slot;
                        self.next_slot += 1;
                        if let Some(id) = id {
                            self.slots.insert(id, slot);
                        }
                        slot
                    }
                };
                return Ok(Node::Kleene(op, inputs, slot));
            }
        }
        let input = self.spec(t.get("not").ok_or_else(|| format!("not a tree: {t}"))?)?;
        Ok(if three(&input) {
            Node::Negated(Box::new(input))
        } else {
            Node::Not(Box::new(input))
        })
    }
}

/// The scenario's functions, as the host calls them: what each answers, read as eess's own leaf
/// reads it (`read(e)`, which throws an answer `{"throws"}`), and their values read as JavaScript
/// reads them; each `kleene`'s memo by element (the elements are names, the same as `===` says).
struct Recorded<'a> {
    leaves: Vec<Leaf<'a>>,
    three: Vec<bool>,
    grows: Vec<&'a [Value]>,
    /// The elements by name, `None` a hole (read as `undefined`), and how many the door was given.
    elements: Vec<Option<String>>,
    given: usize,
    memo: HashMap<usize, (usize, Value)>,
    turn: usize,
}

/// What a door threw, as the host throws it, or why the replay cannot go on.
enum Raised {
    Thrown(Value),
    Broken(String),
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `[...v]`: the items of an array, or a string's characters; anything else is not iterable.
fn items(v: &Value) -> Option<Vec<Value>> {
    match v {
        Value::Array(items) => Some(items.clone()),
        Value::String(s) => Some(s.chars().map(|c| json!(c.to_string())).collect()),
        _ => None,
    }
}

impl Recorded<'_> {
    fn read(&mut self, leaf: usize, element: usize) -> Result<Value, Raised> {
        let a = match self.leaves.get(leaf) {
            Some(Leaf::ByElement(answers)) => {
                let name = self
                    .elements
                    .get(element)
                    .ok_or_else(|| Raised::Broken("no such element".into()))?;
                answers
                    .get(name.as_deref().unwrap_or("undefined"))
                    .cloned()
                    .unwrap_or(json!(false))
            }
            Some(Leaf::ByTurn(turns)) => {
                let a = turns.get(self.turn).cloned().unwrap_or(json!(false));
                self.turn += 1;
                a
            }
            None => return Err(Raised::Broken("no such leaf".into())),
        };
        match a.get("throws").and_then(Value::as_str) {
            Some(message) => Err(Raised::Thrown(thrown("Error", message))),
            None => Ok(a),
        }
    }

    fn name(&self, element: usize) -> Result<usize, Raised> {
        let name = self
            .elements
            .get(element)
            .ok_or_else(|| Raised::Broken("no such element".into()))?;
        Ok(self
            .elements
            .iter()
            .position(|x| x == name)
            .unwrap_or(element))
    }
}

impl Host for Recorded<'_> {
    type Value = Value;
    type Error = Raised;
    fn length(&mut self) -> Result<usize, Raised> {
        Ok(self.elements.len())
    }
    fn present(&mut self, element: usize) -> Result<bool, Raised> {
        Ok(self.elements.get(element).is_some_and(Option::is_some))
    }
    fn undecided(&mut self, leaf: usize, element: usize) -> Result<Value, Raised> {
        // A predicate without `undecided` is read as `[]`, and nothing of it is called.
        if !self.three.get(leaf).copied().unwrap_or(false) {
            return Ok(json!([]));
        }
        let a = self.read(leaf, element)?;
        Ok(match a {
            Value::Array(items) => Value::Array(items),
            _ => json!([]),
        })
    }
    fn test(&mut self, leaf: usize, element: usize) -> Result<Value, Raised> {
        let a = self.read(leaf, element)?;
        let grows = self.grows.get(leaf).copied().unwrap_or_default();
        let grown = self.elements.len().saturating_sub(self.given);
        if let Some(next) = grows.get(grown) {
            self.elements.push(next.as_str().map(str::to_string));
        }
        Ok(match a.get("value") {
            Some(v) => v.clone(),
            None => Value::Bool(a == Value::Bool(true)),
        })
    }
    fn undecided_member(&mut self, leaf: usize) -> Result<Value, Raised> {
        Ok(Value::Bool(self.three.get(leaf).copied().unwrap_or(false)))
    }
    fn list(&mut self) -> Result<Value, Raised> {
        Ok(json!([]))
    }
    fn boolean(&mut self, b: bool) -> Result<Value, Raised> {
        Ok(Value::Bool(b))
    }
    fn truthy(&mut self, v: &Value) -> Result<bool, Raised> {
        Ok(truthy(v))
    }
    fn is_boolean(&mut self, v: &Value, b: bool) -> Result<bool, Raised> {
        Ok(*v == Value::Bool(b))
    }
    fn has_items(&mut self, v: &Value) -> Result<bool, Raised> {
        Ok(match v {
            Value::Array(items) => !items.is_empty(),
            Value::String(s) => !s.is_empty(),
            _ => false,
        })
    }
    fn spread(&mut self, into: &mut Value, from: &Value) -> Result<(), Raised> {
        let Some(more) = items(from) else {
            return Err(Raised::Thrown(thrown(
                "TypeError",
                "a value that is not iterable",
            )));
        };
        match into {
            Value::Array(list) => {
                list.extend(more);
                Ok(())
            }
            _ => Err(Raised::Broken("a spread into what is not a list".into())),
        }
    }
    fn remembered(&mut self, slot: usize, element: usize) -> Result<Option<Value>, Raised> {
        let id = self.name(element)?;
        Ok(match self.memo.get(&slot) {
            Some((at, v)) if *at == id => Some(v.clone()),
            _ => None,
        })
    }
    fn remember(&mut self, slot: usize, element: usize, v: &Value) -> Result<(), Raised> {
        let id = self.name(element)?;
        self.memo.insert(slot, (id, v.clone()));
        Ok(())
    }
    /// `refuseUndecided(v, 'test()')`, as the host throws it: nothing when its first item is
    /// `undefined`, otherwise the kernel's refusal naming the first cause as stock's template reads
    /// it, and how many more there are.
    fn refuse(&mut self, v: &Value) -> Result<(), Raised> {
        let Some(causes) = items(v) else {
            return Err(Raised::Thrown(thrown(
                "TypeError",
                "undecided is not iterable",
            )));
        };
        let Some(first) = causes.first() else {
            return Ok(());
        };
        let text = |k: &str| match first.get(k) {
            Some(Value::String(s)) => s.clone(),
            Some(other) => other.to_string(),
            None => "undefined".into(),
        };
        let named = Undecided {
            file: String::new(),
            line: 0,
            element: text("element"),
            message: text("message"),
            advice: None,
        };
        let all = vec![named; causes.len()];
        match refuse_undecided(&all, Door::named("test()")) {
            Ok(()) => Ok(()),
            Err(e) => Err(Raised::Thrown(thrown("ArchConfigError", &e.message))),
        }
    }
}

fn thrown(name: &str, message: &str) -> Value {
    json!({ "threw": { "name": name, "message": message } })
}

/// The door asked of the recorded predicates on the elements, answered as the host answers it: the
/// value, or what it threw. `kleene`: the predicates are the inputs of one `kleene` root of that
/// combination.
fn judged(
    predicates: &Value,
    door: Asked,
    elements: Vec<Option<String>>,
    kleene: Option<Op>,
) -> Result<Value, String> {
    let mut built = Built {
        leaves: Vec::new(),
        three: Vec::new(),
        grows: Vec::new(),
        slots: HashMap::new(),
        next_slot: 0,
    };
    let mut roots = predicates
        .as_array()
        .ok_or("predicates not a list")?
        .iter()
        .map(|p| built.predicate(p))
        .collect::<Result<Vec<_>, _>>()?;
    if let Some(op) = kleene {
        let slot = built.next_slot;
        built.next_slot += 1;
        roots = vec![Node::Kleene(op, roots, slot)];
    }
    let program = Program {
        roots,
        slots: built.next_slot,
    };
    let mut host = Recorded {
        leaves: built.leaves,
        three: built.three,
        grows: built.grows,
        given: elements.len(),
        elements,
        memo: HashMap::new(),
        turn: 0,
    };
    Ok(match evaluate(&program, door, &mut host) {
        Ok(Ran::Value(v)) => json!({ "value": v }),
        Ok(Ran::Partition {
            admitted,
            undecided,
        }) => json!({ "value": {
            "elements": admitted.iter().map(|e| json!(host.elements.get(*e).cloned().flatten())).collect::<Vec<_>>(),
            "undecided": undecided,
        } }),
        Err(Stop::Host(Raised::Thrown(v))) => v,
        Err(Stop::Host(Raised::Broken(why)) | Stop::Broken(why)) => return Err(why),
    })
}

/// The elements by name, a hole (`{"$hole"}`) or `undefined` as `None`.
fn names(v: &Value) -> Result<Vec<Option<String>>, String> {
    v.as_array()
        .ok_or("elements not a list")?
        .iter()
        .map(|e| match e {
            Value::String(name) => Ok(Some(name.clone())),
            Value::Object(m) if m.contains_key("$hole") || m.contains_key("$undefined") => Ok(None),
            _ => Err(format!("an element not a name: {e}")),
        })
        .collect()
}

/// Whether every function of the case's input carries what it answers as data, so the case is
/// replayed though its input is not data: a predicate its `answers`, `turns` or `tree`, a
/// `matchBy` its `pairs`, two keys their sides' keys (and options that choose no strategy need
/// none).
pub fn answered_by_data(name: &str, raw: &[Value]) -> bool {
    let described = |list: &Value| {
        list.as_array().is_some_and(|ps| {
            ps.iter().all(|p| {
                p.get("answers").is_some() || p.get("turns").is_some() || p.get("tree").is_some()
            })
        })
    };
    match name {
        "membership" => described(at(raw, 0)),
        "partition" => described(at(raw, 1)),
        "matchSelections" => {
            let opts = at(raw, 2);
            match strategy(
                is_function(opts.get("matchBy")),
                is_function(opts.get("leftKey")),
                is_function(opts.get("rightKey")),
            ) {
                Err(_) => true,
                Ok(Strategy::Predicate) => opts.get("pairs").is_some(),
                Ok(Strategy::Keys) => {
                    opts.get("leftKeys").is_some() && opts.get("rightKeys").is_some()
                }
            }
        }
        _ => false,
    }
}

fn op_of(v: &Value) -> Result<Op, String> {
    match v.as_str() {
        Some("all") => Ok(Op::All),
        Some("any") => Ok(Op::Any),
        other => Err(format!("not a combination: {other:?}")),
    }
}

/// A member of `kleene(predicates, op)` (`receiver`) asked of `raw`'s one element: `test`'s answer
/// `=== true`, `undecided`'s its causes, or what it threw.
fn kleene_member(door: Asked, receiver: &Value, raw: &[Value]) -> Result<Value, String> {
    let made = receiver
        .get("input")
        .and_then(Value::as_array)
        .filter(|_| receiver.get("function") == Some(&json!("kleene")))
        .ok_or("a member of an object `kleene` did not make")?;
    let answer = judged(
        at(made, 0),
        door,
        names(&json!([at(raw, 0)]))?,
        Some(op_of(at(made, 1))?),
    )?;
    Ok(match answer.get("value") {
        Some(v) if door == Asked::Test => json!({ "value": *v == Value::Bool(true) }),
        Some(Value::Array(causes)) => json!({ "value": causes }),
        Some(_) => json!({ "value": [] }),
        None => answer,
    })
}

pub fn call(name: &str, raw: &[Value], case: &Value) -> Option<Result<Value, String>> {
    let receiver = case.get("receiver").unwrap_or(&NULL);
    Some(match name {
        "kleene.test" => kleene_member(Asked::Test, receiver, raw),
        "kleene.undecided" => kleene_member(Asked::Undecided, receiver, raw),
        "membership" => (|| {
            judged(
                at(raw, 0),
                Asked::Membership(op_of(at(raw, 1))?),
                names(&json!([at(raw, 2)]))?,
                None,
            )
        })(),
        "partition" => (|| judged(at(raw, 1), Asked::Partition, names(at(raw, 0))?, None))(),
        "matchSelections" => match_selections(raw),
        _ => return None,
    })
}

fn ids(side: &[Value]) -> Vec<u64> {
    let mut seen: HashMap<String, u64> = HashMap::new();
    side.iter()
        .map(|e| {
            let n = u64::try_from(seen.len()).unwrap_or(u64::MAX);
            *seen.entry(e.to_string()).or_insert(n)
        })
        .collect()
}

fn match_selections(raw: &[Value]) -> Result<Value, String> {
    let empty = Vec::new();
    let left = at(raw, 0).as_array().unwrap_or(&empty);
    let right = at(raw, 1).as_array().unwrap_or(&empty);
    let opts = at(raw, 2);
    let chosen = strategy(
        is_function(opts.get("matchBy")),
        is_function(opts.get("leftKey")),
        is_function(opts.get("rightKey")),
    );
    let paired: Paired = match chosen {
        Err(message) => return Ok(thrown("TypeError", message)),
        Ok(Strategy::Predicate) => {
            let pairs: Vec<&str> = opts["pairs"]
                .as_array()
                .ok_or("a matchBy with no pairs")?
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let name = |e: &Value| e["name"].as_str().unwrap_or_default().to_string();
            let matched: Vec<bool> = left
                .iter()
                .flat_map(|l| right.iter().map(move |r| (l, r)))
                .map(|(l, r)| pairs.contains(&format!("{}{}", name(l), name(r)).as_str()))
                .collect();
            pair_by_predicate(&ids(left), &ids(right), &matched)
        }
        Ok(Strategy::Keys) => {
            let keys = |side: &[Value], by: &Value| -> Vec<String> {
                side.iter()
                    .map(|e| {
                        by[e["name"].as_str().unwrap_or_default()]
                            .as_str()
                            .unwrap_or_default()
                            .to_string()
                    })
                    .collect()
            };
            pair_by_keys(
                &keys(left, &opts["leftKeys"]),
                &keys(right, &opts["rightKeys"]),
            )
        }
    };
    let of = |side: &[Value], places: &[usize]| -> Vec<Value> {
        places.iter().map(|i| side[*i].clone()).collect()
    };
    Ok(json!({ "value": {
        "pairs": paired.pairs.iter().map(|(l, r)| json!({ "left": left[*l], "right": right[*r] })).collect::<Vec<_>>(),
        "leftUnmatched": of(left, &paired.left_unmatched),
        "rightUnmatched": of(right, &paired.right_unmatched),
        "leftAmbiguous": of(left, &paired.left_ambiguous),
    } }))
}

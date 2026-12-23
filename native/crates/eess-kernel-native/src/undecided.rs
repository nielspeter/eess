//! `undecided.ts`'s `membership`, `partition` and `refuseUndecided`, and `correspondence.ts`'s
//! `matchingElements`: the elements every predicate admits, and the refusal a door that hands back
//! elements alone gives when a predicate cannot judge one (ADR-021 clause 6), and
//! `undecidedViolations`: the findings a rule reports for the subjects its predicates could not judge.
use std::collections::HashSet;

use crate::config_error::ConfigError;

pub mod javascript;
pub mod list;
use crate::violation::{Violation, written_keys};

/// Why a predicate cannot judge an element (`Undecided`, `predicate.ts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Undecided {
    pub file: String,
    pub line: u32,
    pub element: String,
    pub message: String,
    /// What to do about it, where the dialect says it apart from the message (plan 0686, task 43): the finding's `Fix:`
    /// begins with it. `None`: the message says what there is to say, as every cause of eess-ts's and eess-md's.
    pub advice: Option<String>,
}

/// `Predicate<T>`: its `test`, and its `undecided`. A predicate that judges every element answers
/// no causes, so `partition`'s shortcut for a predicate without `undecided` gives the same answer.
pub trait Predicate<T> {
    fn test(&self, element: &T) -> bool;
    /// Why the element cannot be judged; empty when it can. Every predicate says (no default:
    /// none was used, and an empty default could not be told from a predicate that judges all).
    fn undecided(&self, element: &T) -> Vec<Undecided>;
}

/// `Membership`: in, out, or the causes no answer could be given for. The causes are the kernel's
/// own ([`Undecided`]) or, where a host's predicates are judged, what the host named them by.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Membership<C = Undecided> {
    Yes,
    No,
    Undecided(Vec<C>),
}

/// How [`membership`] combines its predicates (`'all'`, `'any'`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    All,
    Any,
}

fn judge<T>(predicate: &dyn Predicate<T>, element: &T) -> Membership {
    let causes = predicate.undecided(element);
    if !causes.is_empty() {
        Membership::Undecided(causes)
    } else if predicate.test(element) {
        Membership::Yes
    } else {
        Membership::No
    }
}

/// `membership`: Kleene's three values. A decided answer that settles the combination (`false` for
/// all, `true` for any) wins over every cause; otherwise the causes, else all's `true` or any's
/// `false`.
pub fn membership<T>(predicates: &[&dyn Predicate<T>], op: Op, element: &T) -> Membership {
    let mut causes = Vec::new();
    for p in predicates {
        match judge(*p, element) {
            Membership::Yes if op == Op::Any => return Membership::Yes,
            Membership::No if op == Op::All => return Membership::No,
            Membership::Yes | Membership::No => {}
            Membership::Undecided(c) => causes.extend(c),
        }
    }
    if !causes.is_empty() {
        Membership::Undecided(causes)
    } else if op == Op::All {
        Membership::Yes
    } else {
        Membership::No
    }
}

/// `partition`: the elements every predicate admits, in order, and the causes of those no answer
/// could be given for.
pub fn partition<T: Clone>(
    elements: &[T],
    predicates: &[&dyn Predicate<T>],
) -> (Vec<T>, Vec<Undecided>) {
    let mut kept = Vec::new();
    let mut undecided = Vec::new();
    for e in elements {
        match membership(predicates, Op::All, e) {
            Membership::Yes => kept.push(e.clone()),
            Membership::No => {}
            Membership::Undecided(c) => undecided.extend(c),
        }
    }
    (kept, undecided)
}

/// A predicate the host's `and()`, `or()` and `not()` made (`combinators.ts`), of the kind stock's
/// JavaScript made it when it was made: an input with `undecided` makes `kleene`'s three-valued
/// combination or `negatedTest`'s `not`, otherwise the two-valued `every`/`some` and `!`. Every other
/// predicate (or matcher) is a leaf, the caller's own, by its number on the host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    /// The caller's predicate. `truthy`: its `undecided` is truthy (what `partition` and the
    /// combinators test), read when the program is written. Whether it is not nullish then is not
    /// kept: the instruction list reads a leaf's `undecided` again at each call, as stock's `?.`
    /// does (finding 5622), so no back end decides on it (finding 6163).
    Leaf { leaf: usize, truthy: bool },
    /// A two-valued `and()`/`or()`: `test` is `every`/`some` of the inputs' `test`.
    Two(Op, Vec<Node>),
    /// A two-valued `not()`: `!input.test(e)`.
    Not(Box<Node>),
    /// `kleene`: `test` and `undecided` from one `membership` of the inputs, remembered for the last
    /// element it was asked of, in a slot of its own (the same slot wherever it appears).
    Kleene(Op, Vec<Node>, usize),
    /// `not()` of an input with `undecided`: `undecided` is the input's, `test` refuses an undecided
    /// input and is otherwise `!input.test(e)` (`negatedTest`).
    Negated(Box<Node>),
}

impl Node {
    /// Whether it has an `undecided` that is truthy: what `partition` asks of each predicate.
    fn three_valued(&self) -> bool {
        match self {
            Node::Leaf { truthy, .. } => *truthy,
            Node::Kleene(..) | Node::Negated(_) => true,
            Node::Two(..) | Node::Not(_) => false,
        }
    }
}

/// How deep a predicate's combinators may nest: deeper is refused, never a stack overflow.
pub const MAX_DEPTH: usize = 1000;

/// The predicates a door is asked about, as the host writes them: a count of roots, then each node,
/// depth first. A leaf `0, <leaf>, <flags>` (1: `undecided` truthy; 2, not nullish, the host writes
/// and no back end reads); a two-valued
/// combination `1, <op>, <count>, <input>…` (op 0 `all`, 1 `any`); a two-valued not `2, <input>`;
/// `kleene` `3, <op>, <slot>, <count>, <input>…`; `negatedTest` `4, <input>`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub roots: Vec<Node>,
    /// How many memo slots its `kleene` nodes name.
    pub slots: usize,
}

impl Program {
    pub fn read(code: &[i32]) -> Result<Program, String> {
        let mut r = Reader {
            code,
            at: 0,
            slots: 0,
        };
        let n = r.count()?;
        let mut roots = Vec::new();
        for _ in 0..n {
            roots.push(r.node(0)?);
        }
        if r.at != code.len() {
            return Err("a predicate program with more after its roots".into());
        }
        Ok(Program {
            roots,
            slots: r.slots,
        })
    }
}

struct Reader<'a> {
    code: &'a [i32],
    at: usize,
    slots: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Result<i32, String> {
        let v = self
            .code
            .get(self.at)
            .copied()
            .ok_or("a predicate program that ends early")?;
        self.at += 1;
        Ok(v)
    }

    fn count(&mut self) -> Result<usize, String> {
        let n = self.next()?;
        usize::try_from(n).map_err(|_| format!("a negative number in a predicate program: {n}"))
    }

    fn op(&mut self) -> Result<Op, String> {
        match self.next()? {
            0 => Ok(Op::All),
            1 => Ok(Op::Any),
            o => Err(format!("not a combination: {o}")),
        }
    }

    fn inputs(&mut self, depth: usize) -> Result<Vec<Node>, String> {
        let n = self.count()?;
        let mut inputs = Vec::new();
        for _ in 0..n {
            inputs.push(self.node(depth + 1)?);
        }
        Ok(inputs)
    }

    fn node(&mut self, depth: usize) -> Result<Node, String> {
        if depth > MAX_DEPTH {
            return Err(format!(
                "a predicate whose combinators nest deeper than {MAX_DEPTH}"
            ));
        }
        Ok(match self.next()? {
            0 => {
                let leaf = self.count()?;
                let flags = self.next()?;
                Node::Leaf {
                    leaf,
                    truthy: flags & 1 != 0,
                }
            }
            1 => {
                let op = self.op()?;
                Node::Two(op, self.inputs(depth)?)
            }
            2 => Node::Not(Box::new(self.node(depth + 1)?)),
            3 => {
                let op = self.op()?;
                let slot = self.count()?;
                // A slot is numbered below the program's length: the memo table is never larger.
                if slot >= self.code.len() {
                    return Err(format!("a memo slot past the program: {slot}"));
                }
                self.slots = self.slots.max(slot + 1);
                Node::Kleene(op, self.inputs(depth)?, slot)
            }
            4 => Node::Negated(Box::new(self.node(depth + 1)?)),
            k => return Err(format!("not a predicate node: {k}")),
        })
    }
}

/// What a door that hands back no findings tells the caller to do instead.
pub const REPORTING_TERMINALS: &str =
    "or use the rule's check(), warn() or violations(), which report it";

/// `Door`: the call that refuses, and its remedy. A door given as a bare name has the reporting
/// terminals' remedy.
#[derive(Clone, Copy, Debug)]
pub struct Door<'a> {
    pub name: &'a str,
    pub remedy: &'a str,
}

impl<'a> Door<'a> {
    pub fn named(name: &'a str) -> Self {
        Self {
            name,
            remedy: REPORTING_TERMINALS,
        }
    }
}

/// `refuseUndecided`: nothing when every element was judged; otherwise the configuration error
/// naming the first cause and how many more there are.
pub fn refuse_undecided(undecided: &[Undecided], door: Door<'_>) -> Result<(), ConfigError> {
    let Some(first) = undecided.first() else {
        return Ok(());
    };
    let Door { name, remedy } = door;
    let more = if undecided.len() == 1 {
        String::new()
    } else {
        format!(" (and {} more)", undecided.len() - 1)
    };
    Err(ConfigError::new(
        name,
        format!(
            "{name} cannot answer: a predicate cannot judge a subject, and {name} hands back no findings to report it. {}: {}{more}. Fix the cause, {remedy}.",
            first.element,
            match &first.advice {
                Some(advice) => format!("{}; {advice}", first.message),
                None => first.message.clone(),
            }
        ),
    ))
}

/// `matchingElements`: the elements every predicate admits; a subject no predicate can judge is
/// refused rather than dropped, since this door hands back elements only.
pub fn matching_elements<T: Clone>(
    elements: &[T],
    predicates: &[&dyn Predicate<T>],
    door: Door<'_>,
) -> Result<Vec<T>, ConfigError> {
    let (admitted, undecided) = partition(elements, predicates);
    refuse_undecided(&undecided, door)?;
    Ok(admitted)
}

/// What `undecidedViolations` takes of the rule (`ConditionContext`): its description, and the id,
/// `because` and docs it stamps when the rule has them.
pub struct RuleOf<'a> {
    pub rule: &'a str,
    pub rule_id: Option<&'a str>,
    pub because: Option<&'a str>,
    pub docs: Option<&'a str>,
    /// The words its findings are said in (plan 0686, task 43).
    pub words: &'a crate::words::Words,
}

/// `advice` as a finding's `Fix:` says it: a sentence, its first letter a capital.
pub fn advised(advice: &str) -> String {
    let mut letters = advice.chars();
    let first = letters.next().map(|c| c.to_uppercase().collect::<String>());
    format!("{}{}.", first.unwrap_or_default(), letters.as_str())
}

/// `undecidedViolations`' keys, in its order.
const UNDECIDED_VIOLATION: [&str; 10] = [
    "rule",
    "ruleId?",
    "element",
    "file",
    "line",
    "message",
    "because?",
    "suggestion",
    "docs?",
    "bypassFilters",
];

/// `undecidedViolations(undecided, context, already)`: one unsuppressable finding per cause, but for
/// one an unsuppressable finding of `already` (or an earlier cause) already says, by file, line and
/// message.
pub fn undecided_violations(
    undecided: &[Undecided],
    rule: &RuleOf<'_>,
    already: &[&Violation],
) -> Vec<Violation> {
    let key = |file: &str, line: u32, message: &str| format!("{file}\u{0}{line}\u{0}{message}");
    let mut seen: HashSet<String> = already
        .iter()
        .filter(|v| v.bypass_filters)
        .map(|v| key(&v.file, v.line, &v.message))
        .collect();
    let mut out = Vec::new();
    for u in undecided {
        if !seen.insert(key(&u.file, u.line, &u.message)) {
            continue;
        }
        let mut v = Violation {
            rule: rule.rule.to_string(),
            rule_id: rule.rule_id.map(str::to_string),
            element: u.element.clone(),
            file: u.file.clone(),
            line: u.line,
            message: u.message.clone(),
            because: rule.because.map(str::to_string),
            suggestion: Some(format!(
                "{} {}",
                u.advice.as_deref().map_or_else(
                    || "Fix the cause the message names, so the rule can judge this subject."
                        .to_owned(),
                    advised
                ),
                rule.words.unsuppressable()
            )),
            docs: rule.docs.map(str::to_string),
            bypass_filters: true,
            ..Violation::default()
        };
        v.keys = Some(written_keys(&UNDECIDED_VIOLATION, &v));
        out.push(v);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    use super::list::{Asked, Host, Ran, Stop, evaluate};

    /// A cause that says what to do apart from why has it first in its `Fix:`, and what does not suppress it after; one that says
    /// nothing apart has the kernel's sentence, as every cause of eess-ts's. Two causes of one message are one finding, and a
    /// door that hands nothing back says both parts (plan 0686, task 43).
    #[test]
    fn a_causes_advice_is_the_first_of_its_fix() {
        let cause = |message: &str, advice: Option<&str>| Undecided {
            file: "a.py".into(),
            line: 3,
            element: "a".into(),
            message: message.into(),
            advice: advice.map(str::to_owned),
        };
        let words = crate::words::TYPESCRIPT;
        let rule = RuleOf {
            rule: "r",
            rule_id: None,
            because: None,
            docs: None,
            words: &words,
        };
        let causes = [
            cause("what it is is not known", Some("name it, or leave it out")),
            cause("it is unread", None),
            cause("it is unread", Some("read it")),
        ];
        let found = undecided_violations(&causes, &rule, &[]);
        let fixes: Vec<_> = found
            .iter()
            .filter_map(|v| v.suggestion.as_deref())
            .collect();
        let nothing = words.unsuppressable();
        assert_eq!(
            fixes,
            [
                format!("Name it, or leave it out. {nothing}"),
                format!(
                    "Fix the cause the message names, so the rule can judge this subject. {nothing}"
                ),
            ]
        );
        let refused = refuse_undecided(&causes[..1], Door::named("select()")).unwrap_err();
        assert!(
            refused
                .message
                .contains("a: what it is is not known; name it, or leave it out. Fix the cause"),
            "{}",
            refused.message
        );
    }

    /// A value of the test host: a boolean, or a list of causes (each a number).
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum V {
        Bool(bool),
        List(Vec<usize>),
    }

    /// A host whose leaves answer from a table, `[leaf][element]`: its `undecided`'s causes (`None`:
    /// it has no `undecided`, `[]` read and nothing called) and its `test`'s answer, or a throw; each
    /// element's identity (`None`: the same as nothing, `NaN`); the places that hold no element; how
    /// many elements its `test` adds, one per call; the memos; every call logged.
    type Row = (Option<usize>, Result<bool, &'static str>);

    struct Table {
        answers: Vec<Vec<Row>>,
        ids: Vec<Option<usize>>,
        holes: Vec<usize>,
        grows: usize,
        memo: Vec<Option<(usize, V)>>,
        log: Vec<String>,
    }

    impl Table {
        fn new(answers: Vec<Vec<Row>>, elements: usize) -> Self {
            Table {
                answers,
                ids: (0..elements).map(Some).collect(),
                holes: Vec::new(),
                grows: 0,
                memo: vec![None; 4],
                log: Vec::new(),
            }
        }
    }

    impl Host for Table {
        type Value = V;
        type Error = String;
        fn length(&mut self) -> Result<usize, String> {
            Ok(self.ids.len())
        }
        fn present(&mut self, e: usize) -> Result<bool, String> {
            Ok(!self.holes.contains(&e))
        }
        fn undecided(&mut self, leaf: usize, e: usize) -> Result<V, String> {
            let Some(n) = self.answers[leaf][e].0 else {
                return Ok(V::List(Vec::new()));
            };
            self.log.push(format!("{leaf}.u{e}"));
            Ok(V::List((0..n).map(|i| leaf * 100 + e * 10 + i).collect()))
        }
        fn test(&mut self, leaf: usize, e: usize) -> Result<V, String> {
            self.log.push(format!("{leaf}.t{e}"));
            if self.grows > 0 {
                self.grows -= 1;
                self.ids.push(Some(self.ids.len()));
            }
            match self.answers[leaf][e].1 {
                Ok(b) => Ok(V::Bool(b)),
                Err(why) => Err(format!("{why} on {e}")),
            }
        }
        fn undecided_member(&mut self, leaf: usize) -> Result<V, String> {
            Ok(V::Bool(self.answers[leaf].iter().any(|a| a.0.is_some())))
        }
        fn list(&mut self) -> Result<V, String> {
            Ok(V::List(Vec::new()))
        }
        fn boolean(&mut self, b: bool) -> Result<V, String> {
            Ok(V::Bool(b))
        }
        fn truthy(&mut self, v: &V) -> Result<bool, String> {
            Ok(*v != V::Bool(false))
        }
        fn is_boolean(&mut self, v: &V, b: bool) -> Result<bool, String> {
            Ok(*v == V::Bool(b))
        }
        fn has_items(&mut self, v: &V) -> Result<bool, String> {
            Ok(matches!(v, V::List(l) if !l.is_empty()))
        }
        fn spread(&mut self, into: &mut V, from: &V) -> Result<(), String> {
            match (into, from) {
                (V::List(to), V::List(items)) => {
                    to.extend(items);
                    Ok(())
                }
                _ => Err("not iterable".into()),
            }
        }
        fn remembered(&mut self, slot: usize, e: usize) -> Result<Option<V>, String> {
            let id = self.ids[e];
            Ok(match &self.memo[slot] {
                Some((at, v)) if id == Some(*at) => Some(v.clone()),
                _ => None,
            })
        }
        fn remember(&mut self, slot: usize, e: usize, v: &V) -> Result<(), String> {
            // An element the same as nothing is remembered, and never found again.
            self.memo[slot] = Some((self.ids[e].unwrap_or(usize::MAX), v.clone()));
            Ok(())
        }
        fn refuse(&mut self, v: &V) -> Result<(), String> {
            match v {
                V::List(l) if !l.is_empty() => Err(format!("refused {l:?}")),
                _ => Ok(()),
            }
        }
    }

    fn leaf(leaf: usize, three: bool) -> Node {
        Node::Leaf {
            leaf,
            truthy: three,
        }
    }

    fn partition(roots: Vec<Node>, table: &mut Table) -> Result<Ran<V>, Stop<String>> {
        let slots = roots.len() * 4;
        evaluate(&Program { roots, slots }, Asked::Partition, table)
    }

    const Y: Row = (Some(0), Ok(true));
    const N: Row = (Some(0), Ok(false));
    const U: Row = (Some(1), Ok(false));
    /// A leaf with no `undecided`.
    const YT: Row = (None, Ok(true));
    const NT: Row = (None, Ok(false));

    /// Stock's `not(p)` asks `p.undecided` twice before `p.test` (once as `not`'s own `undecided`,
    /// once in `negatedTest`'s refusal), and a `kleene` asks each input once per element, its
    /// `undecided` and then its `test` read from its memo.
    #[test]
    fn calls_are_stocks_element_by_element() {
        let mut t = Table::new(vec![vec![Y, U, N], vec![NT, YT, YT]], 3);
        let not_p = Node::Negated(Box::new(leaf(0, true)));
        let tree = Node::Kleene(Op::All, vec![not_p, leaf(1, false)], 0);
        let judged = partition(vec![tree], &mut t);
        assert_eq!(
            t.log.join(" "),
            "0.u0 0.u0 0.t0 0.u1 1.t1 0.u2 0.u2 0.t2 1.t2"
        );
        assert_eq!(
            judged,
            Ok(Ran::Partition {
                admitted: vec![2],
                undecided: V::List(vec![10])
            })
        );
        assert_eq!(t.memo[0], Some((2, V::Bool(true))));
    }

    /// Two predicates that throw on different elements: the first throw in element order is the one
    /// thrown, and nothing is asked after it.
    #[test]
    fn the_first_throw_in_element_order_is_thrown() {
        let mut t = Table::new(
            vec![
                vec![YT, YT, YT, (None, Err("p threw"))],
                vec![YT, (None, Err("q threw")), YT, YT],
            ],
            4,
        );
        let tree = Node::Two(Op::All, vec![leaf(0, false), leaf(1, false)]);
        let judged = partition(vec![tree], &mut t);
        assert_eq!(judged, Err(Stop::Host("q threw on 1".into())));
        assert_eq!(t.log.join(" "), "0.t0 1.t0 0.t1 1.t1");
    }

    /// A `kleene` asked of the element it remembers answers from its memo, asking nothing: the
    /// same element given twice is one element, and what it remembered before the call counts.
    #[test]
    fn a_kleene_answers_the_element_it_remembers() {
        let run = |memo: Option<(usize, V)>| {
            let mut t = Table::new(vec![vec![Y, N, Y], vec![YT, YT, YT]], 3);
            t.ids = vec![Some(0), Some(0), Some(2)];
            t.memo[0] = memo;
            let tree = Node::Kleene(Op::All, vec![leaf(0, true), leaf(1, false)], 0);
            let judged = partition(vec![tree], &mut t);
            (t.log.join(" "), judged)
        };
        let admitted = |admitted: Vec<usize>| {
            Ok(Ran::Partition {
                admitted,
                undecided: V::List(Vec::new()),
            })
        };
        // Element 1 is element 0: admitted, though its own row says false, and never asked.
        assert_eq!(
            run(None),
            (
                "0.u0 0.t0 1.t0 0.u2 0.t2 1.t2".into(),
                admitted(vec![0, 1, 2])
            )
        );
        assert_eq!(
            run(Some((0, V::Bool(false)))),
            ("0.u2 0.t2 1.t2".into(), admitted(vec![2]))
        );
    }

    /// An element the same as nothing (`NaN`) is never answered from a memo: stock's `!==`.
    #[test]
    fn an_element_the_same_as_nothing_is_never_remembered() {
        let k = Node::Kleene(Op::All, vec![leaf(0, true)], 0);
        let root = Node::Kleene(Op::Any, vec![k.clone(), k], 1);
        let run = |id: Option<usize>| {
            let mut t = Table::new(vec![vec![N]], 1);
            t.ids = vec![id];
            let program = Program {
                roots: vec![root.clone()],
                slots: 2,
            };
            let judged = evaluate(&program, Asked::Test, &mut t);
            assert_eq!(judged, Ok(Ran::Value(V::Bool(false))));
            t.log.len()
        };
        assert_eq!(run(Some(0)), 2);
        assert_eq!(run(None), 8);
    }

    /// `kleene`'s `test` hands its causes to the host's refusal, and goes on (`false`) when the host
    /// does not refuse them; `not()`'s `test` hands its input's `undecided` as it is, and goes on to
    /// the input's `test` when the host does not refuse it.
    #[test]
    fn a_refusal_is_the_hosts_and_the_list_goes_on_when_it_does_not_refuse() {
        let k = Node::Kleene(Op::All, vec![leaf(0, true)], 0);
        let program = Program {
            roots: vec![Node::Two(Op::Any, vec![k, leaf(1, false)])],
            slots: 1,
        };
        let mut t = Table::new(vec![vec![U], vec![YT]], 1);
        let judged = evaluate(&program, Asked::Test, &mut t);
        assert_eq!(judged, Err(Stop::Host("refused [0]".into())));
        let negated = Program {
            roots: vec![Node::Negated(Box::new(leaf(0, true)))],
            slots: 0,
        };
        let mut t = Table::new(vec![vec![Y]], 1);
        let judged = evaluate(&negated, Asked::Test, &mut t);
        assert_eq!(judged, Ok(Ran::Value(V::Bool(false))));
        assert_eq!(t.log.join(" "), "0.u0 0.t0");
    }

    /// A list of another version, or of a door asked of more than one element, is refused; every
    /// jump and every call in a compiled list is forward.
    #[test]
    fn a_list_is_versioned_and_runs_forward() {
        let program = Program {
            roots: vec![Node::Kleene(Op::Any, vec![leaf(0, true), leaf(1, true)], 0)],
            slots: 1,
        };
        let list = list::compile(&program, Asked::Test).unwrap();
        assert_eq!(list[0], list::VERSION);
        let mut k = list::START;
        while k < list.len() {
            if let Some(l) = list::label_of(&list, k) {
                assert!(usize::try_from(l).unwrap() > k, "a jump back at {k}");
            }
            if list[k] == list::op::CALL {
                assert!(usize::try_from(list[k + 2]).unwrap() > k);
            }
            k += list::width(list[k]).unwrap();
        }
        let mut old = list.clone();
        old[0] = list::VERSION + 1;
        let mut t = Table::new(vec![vec![Y], vec![Y]], 1);
        assert!(matches!(list::run(&old, &mut t), Err(Stop::Broken(_))));
        assert!(javascript::translate(&old, false).is_err());
        let mut t = Table::new(vec![vec![Y, Y], vec![Y, Y]], 2);
        assert!(matches!(list::run(&list, &mut t), Err(Stop::Broken(_))));
        assert!(t.log.is_empty());
        // A walk that is not the door's is refused.
        let mut walked = list.clone();
        walked[3] = list::Walk::Each.number();
        let mut t = Table::new(vec![vec![Y], vec![Y]], 1);
        assert!(matches!(list::run(&walked, &mut t), Err(Stop::Broken(_))));
        assert!(javascript::translate(&walked, false).is_err());
    }

    /// A partition walks its elements as stock's does (finding 5720): two-valued as `filter` (the
    /// length read once, a hole passed over), three-valued as `for…of` (the length read at each step,
    /// a hole walked as `undefined`, which the host reads at its place).
    #[test]
    fn a_partition_walks_as_stock_walks() {
        let roots = |three: bool| {
            if three {
                vec![Node::Kleene(Op::All, vec![leaf(0, true)], 0)]
            } else {
                vec![leaf(0, false)]
            }
        };
        let walked = |three: bool, holes: Vec<usize>, grows: usize| {
            let elements = if holes.is_empty() { 2 } else { 3 };
            let mut t = Table::new(vec![vec![if three { Y } else { YT }; 4]], elements);
            t.holes = holes;
            t.grows = grows;
            let judged = partition(roots(three), &mut t);
            (t.log.join(" "), judged)
        };
        let admitted = |admitted: Vec<usize>| {
            Ok(Ran::Partition {
                admitted,
                undecided: V::List(Vec::new()),
            })
        };
        assert_eq!(
            walked(false, vec![1], 0),
            ("0.t0 0.t2".into(), admitted(vec![0, 2]))
        );
        assert_eq!(
            walked(false, Vec::new(), 2),
            ("0.t0 0.t1".into(), admitted(vec![0, 1]))
        );
        assert_eq!(
            walked(true, vec![1], 0),
            (
                "0.u0 0.t0 0.u1 0.t1 0.u2 0.t2".into(),
                admitted(vec![0, 1, 2])
            )
        );
        assert_eq!(
            walked(true, Vec::new(), 2),
            (
                "0.u0 0.t0 0.u1 0.t1 0.u2 0.t2 0.u3 0.t3".into(),
                admitted(vec![0, 1, 2, 3])
            )
        );
        let program = Program {
            roots: roots(false),
            slots: 0,
        };
        let filter =
            javascript::translate(&list::compile(&program, Asked::Partition).unwrap(), false)
                .unwrap();
        assert!(filter.ends_with("return [walks.filter,step];"), "{filter}");
        let program = Program {
            roots: roots(true),
            slots: 1,
        };
        let each =
            javascript::translate(&list::compile(&program, Asked::Partition).unwrap(), false)
                .unwrap();
        assert!(each.ends_with("return [walks.each,step];"), "{each}");
    }

    /// The JavaScript is the list's statements: built from its numbers, one per instruction.
    #[test]
    fn the_javascript_is_the_lists_statements() {
        let program = Program {
            roots: vec![Node::Two(Op::All, vec![leaf(0, false), leaf(1, false)])],
            slots: 0,
        };
        let list = list::compile(&program, Asked::Partition).unwrap();
        let js = javascript::translate(&list, false).unwrap();
        assert!(
            js.starts_with("\"use strict\";\nfunction step(e,i,A,K,X){"),
            "{js}"
        );
        assert!(js.contains("{const p=L[0];r1=p.test(e);}"), "{js}");
        assert!(js.contains("A.push(i);K.push(e);"));
        assert!(
            js.contains("return;\n}\nreturn [walks.filter,step];"),
            "{js}"
        );
        let matcher = javascript::translate(&list, true).unwrap();
        assert!(matcher.contains("(0,L[0])(e);"));
        // A `kleene`'s subroutine called from one place is a labelled block there (finding 5710),
        // its `BACK` setting the register the call names and breaking out of the block.
        let program = Program {
            roots: vec![Node::Kleene(Op::All, vec![leaf(0, true)], 0)],
            slots: 1,
        };
        let list = list::compile(&program, Asked::Test).unwrap();
        let js = javascript::translate(&list, false).unwrap();
        assert!(!js.contains("function s"), "{js}");
        let call = (list::START..list.len())
            .find(|&k| list[k] == list::op::CALL)
            .unwrap();
        let (d, l) = (list[call + 1], list[call + 2]);
        assert!(js.contains(&format!("c{l}:{{")), "{js}");
        assert!(js.contains(&format!("r{d}=r{d};break c{l};")), "{js}");
        assert!(!js.contains("let "), "registers are `var`: {js}");
        // Called from two places (its `undecided`, then its `test`, as `judge` asks them), it is a
        // function of the element, defined before the run, its answer returned to the register the
        // call names, its registers its own.
        let list = list::compile(&program, Asked::Membership(Op::All)).unwrap();
        let js = javascript::translate(&list, false).unwrap();
        let sub = js.find("function s").unwrap();
        assert!(sub < js.find("return function run(E)").unwrap(), "{js}");
        assert!(js.contains("=s") && js.contains("(e);\n"), "{js}");
        assert!(
            js[sub..].starts_with("function s") && js.contains("(e){\nvar r"),
            "{js}"
        );
    }
    /// One hand-written predicate read as the context the engines say reads it (finding 5956's E1):
    /// `three` as `judge` asks it, its causes or its boolean; `not` its causes only where it has an
    /// `undecided`, else its `test`'s truthiness; `two` its `test`'s truthiness. The text names it as
    /// stock's code does, and names a spread's value `m`.
    #[test]
    fn a_hand_written_predicate_is_read_as_its_context_reads_it() {
        let one = |three: bool| Program {
            roots: vec![leaf(0, three)],
            slots: 0,
        };
        let read = |rows: Vec<Row>, door: Asked| {
            let list = list::compile(&one(true), door).unwrap();
            let mut log = Vec::new();
            let answers: Vec<_> = rows
                .into_iter()
                .enumerate()
                .map(|(e, row)| {
                    let mut t = Table::new(vec![vec![row]], 1);
                    let ran = list::run(&list, &mut t);
                    log.extend(t.log.iter().map(|l| format!("{e}:{}", &l[2..])));
                    ran
                })
                .collect();
            (answers, log.join(" "))
        };
        // Undecided, then true, then false: its causes, then its booleans, `test` asked only where
        // `undecided` gave none, by `three` and `not` alike.
        let read_as_judged = [
            Ok(Ran::Value(V::List(vec![0]))),
            Ok(Ran::Value(V::Bool(true))),
            Ok(Ran::Value(V::Bool(false))),
        ];
        for door in [Asked::Judged, Asked::Negand] {
            let (answers, log) = read(vec![U, Y, N], door);
            assert_eq!(answers, read_as_judged, "{door:?}");
            assert_eq!(log, "0:u0 1:u0 1:t0 2:u0 2:t0", "{door:?}");
        }
        // Without an `undecided`, `not` asks only `test`.
        let (answers, log) = read(vec![YT, NT, YT], Asked::Negand);
        assert_eq!(answers[1], Ok(Ran::Value(V::Bool(false))));
        assert_eq!(log, "0:t0 1:t0 2:t0");
        let (answers, log) = read(vec![U, Y, N], Asked::Truth);
        assert_eq!(answers[2], Ok(Ran::Value(V::Bool(false))));
        assert_eq!(log, "0:t0 1:t0 2:t0");
        // A door of one predicate is asked of one.
        let two = Program {
            roots: vec![leaf(0, true), leaf(1, true)],
            slots: 0,
        };
        assert!(list::compile(&two, Asked::Judged).is_err());
        let made = Program {
            roots: vec![Node::Not(Box::new(leaf(0, false)))],
            slots: 0,
        };
        assert!(list::compile(&made, Asked::Negand).is_err());
        // The text names the predicate as stock does, and a spread's value `m`.
        let text = |door: Asked, matcher: bool| {
            javascript::translate(&list::compile(&one(true), door).unwrap(), matcher).unwrap()
        };
        let judged = text(Asked::Judged, false);
        assert!(
            judged.contains("{const predicate=L[0];r0=predicate.undecided?.(e)??[];}"),
            "{judged}"
        );
        assert!(judged.contains("predicate.test(e);}"), "{judged}");
        assert!(judged.contains(".push(...m);}"), "{judged}");
        let negand = text(Asked::Negand, false);
        assert!(
            negand.contains("{const input=L[0];r0=input.undecided;}"),
            "{negand}"
        );
        assert!(negand.contains("input.undecided?.(e)??[];}"), "{negand}");
        assert!(negand.contains("input.test(e);}"), "{negand}");
        let matched = text(Asked::Matched, true);
        assert!(matched.contains("return function run(E,F){"), "{matched}");
        assert!(
            matched.contains("{const matchBy=L[0];r0=matchBy(e,f);}"),
            "{matched}"
        );
        // The root of a door of one combination, which a combinator made, is called by no name.
        assert!(!text(Asked::Test, false).contains("const "));
    }

    /// Finding 5975: each combination names the inputs it calls as stock's closure of its kind does,
    /// so what JavaScript throws for a caller's broken predicate says what stock's says: `combine`'s
    /// `p.test(element)`, two-valued `partition`'s `p.test(e)`, `not()`'s `input.test(element)`,
    /// `negatedTest`'s `input.undecided?.(element)` and `input.test(element)`, and `judge`'s
    /// `predicate.undecided?.(element)` and `predicate.test(element)` in `membership` and `kleene`.
    /// A matcher, a function by then, is called by its place.
    #[test]
    fn each_combination_names_its_inputs_as_stock_does() {
        let text = |root: Node, door: Asked, matcher: bool| {
            let program = Program {
                roots: vec![root],
                slots: 1,
            };
            javascript::translate(&list::compile(&program, door).unwrap(), matcher).unwrap()
        };
        let two = || Node::Two(Op::Any, vec![leaf(0, false), leaf(1, false)]);
        let js = text(two(), Asked::Test, false);
        assert!(js.contains("{const p=L[0];r1=p.test(e);}"), "{js}");
        assert!(js.contains("{const p=L[1];r2=p.test(e);}"), "{js}");
        let js = text(two(), Asked::Test, true);
        assert!(
            js.contains("r1=(0,L[0])(e);") && !js.contains("const "),
            "{js}"
        );
        let not = || Node::Not(Box::new(leaf(0, false)));
        let js = text(not(), Asked::Test, false);
        assert!(js.contains("{const input=L[0];r0=input.test(e);}"), "{js}");
        assert!(!text(not(), Asked::Test, true).contains("const "));
        let negated = || Node::Negated(Box::new(leaf(0, true)));
        let js = text(negated(), Asked::Test, false);
        assert!(
            js.contains("{const input=L[0];r0=input.undecided?.(e)??[];}"),
            "{js}"
        );
        assert!(js.contains("{const input=L[0];r1=input.test(e);}"), "{js}");
        let js = text(negated(), Asked::Undecided, false);
        assert!(
            js.contains("{const input=L[0];r0=input.undecided?.(e)??[];}"),
            "{js}"
        );
        let kleene = || Node::Kleene(Op::All, vec![leaf(0, true), leaf(1, false)], 0);
        for door in [Asked::Test, Asked::Undecided] {
            let js = text(kleene(), door, false);
            assert!(js.contains("const predicate=L[0];r"), "{door:?}: {js}");
            assert!(
                js.contains("=predicate.undecided?.(e)??[];}"),
                "{door:?}: {js}"
            );
            assert!(js.contains("const predicate=L[1];r"), "{door:?}: {js}");
            assert!(js.contains("=predicate.test(e);}"), "{door:?}: {js}");
            assert!(
                !js.contains("L[0].") && !js.contains("L[1]."),
                "{door:?}: {js}"
            );
        }
        // A selection's roots: `membership` and a three-valued `partition` judge each, a two-valued
        // `partition` asks each `p.test(e)`.
        let roots = |three: bool| Program {
            roots: vec![leaf(0, three), leaf(1, false)],
            slots: 0,
        };
        for door in [Asked::Membership(Op::Any), Asked::Partition] {
            let js =
                javascript::translate(&list::compile(&roots(true), door).unwrap(), false).unwrap();
            assert!(
                js.contains("=predicate.undecided?.(e)??[];}"),
                "{door:?}: {js}"
            );
            assert!(js.contains("const predicate=L[1];r"), "{door:?}: {js}");
            assert!(
                !js.contains("L[0].") && !js.contains("L[1]."),
                "{door:?}: {js}"
            );
        }
        let js = javascript::translate(
            &list::compile(&roots(false), Asked::Partition).unwrap(),
            false,
        )
        .unwrap();
        assert!(js.contains("{const p=L[0];r0=p.test(e);}"), "{js}");
        assert!(js.contains("{const p=L[1];r1=p.test(e);}"), "{js}");
    }

    #[test]
    fn a_program_is_read_or_refused() {
        let p = Program::read(&[1, 3, 0, 0, 2, 0, 0, 3, 2, 4, 0, 1, 3]).unwrap();
        assert_eq!(p.slots, 1);
        assert_eq!(
            p.roots,
            vec![Node::Kleene(
                Op::All,
                vec![
                    Node::Leaf {
                        leaf: 0,
                        truthy: true
                    },
                    Node::Not(Box::new(Node::Negated(Box::new(Node::Leaf {
                        leaf: 1,
                        truthy: true
                    }))))
                ],
                0
            )]
        );
        assert!(Program::read(&[1, 9]).is_err());
        assert!(Program::read(&[1, 0, 0]).is_err());
        assert!(Program::read(&[1, 0, 0, 0, 7]).is_err());
        assert!(Program::read(&[1, 3, 0, 99, 0]).is_err());
        assert_eq!(
            Program::read(&[-1]),
            Err("a negative number in a predicate program: -1".to_string())
        );
        // A combination's op that is neither `all` nor `any`, refused by name.
        assert_eq!(
            Program::read(&[1, 1, 7, 0]),
            Err("not a combination: 7".to_string())
        );
        // A leaf's flags: 1 is a truthy `undecided`; 2 alone (not nullish) is not.
        for (flags, truthy) in [(0, false), (1, true), (2, false), (3, true)] {
            assert_eq!(
                Program::read(&[1, 0, 4, flags]).map(|p| p.roots),
                Ok(vec![Node::Leaf { leaf: 4, truthy }]),
                "flags {flags}"
            );
        }
        // Each kind of combinator nests to MAX_DEPTH and no deeper: a leaf under `n` of them.
        for wrapper in [&[1, 0, 1][..], &[2], &[3, 0, 0, 1], &[4]] {
            let nested = |n: usize| {
                let mut code = vec![1];
                for _ in 0..n {
                    code.extend_from_slice(wrapper);
                }
                code.extend([0, 0, 0]);
                Program::read(&code)
            };
            assert!(nested(MAX_DEPTH).is_ok(), "{wrapper:?}");
            assert_eq!(
                nested(MAX_DEPTH + 1),
                Err(format!(
                    "a predicate whose combinators nest deeper than {MAX_DEPTH}"
                )),
                "{wrapper:?}"
            );
        }
    }
}

//! ADR-025 amendment 3, clause 17: the kernel compiles a caller's predicate tree ([`Program`]) for
//! one door into an instruction list, and every rule of combining a caller's predicates is in which
//! instructions [`compile`] emits: the order of the calls, the short-circuits, Kleene's table,
//! `not()`'s refusal, each `kleene`'s memo of its last element, which throw ends the door, and how a
//! value that is not a boolean is read. A back end only executes the list, each instruction with the
//! host's own operators: [`run`] here (the kernel's own, over a [`Host`]), and
//! [`super::javascript::translate`] for Node. The same holds for how a context reads one
//! hand-written predicate or function the engines ask a host about ([`Asked::Judged`],
//! [`Asked::Negand`], [`Asked::Truth`], [`Asked::Matched`], finding 5956's E1): the host runs the
//! list and reads nothing itself.
//!
//! A list is `[VERSION, <door>, <registers>, <walk>, <instruction>…]`; an instruction is its opcode
//! (the [`op`] constants) and its operands, a label being the index of an instruction in the list.
//! Every jump is forward, within its routine: the main routine starts at [`START`], and each
//! subroutine (a `kleene`'s `of(e)`, called by `CALL`) at the target of a `CALL`, all after the main
//! one. The [`Walk`] says how a partition walks its elements (finding 5720): the main routine is run
//! once per element the walk reaches.
use std::collections::HashMap;

use super::{Node, Op, Program};

/// The version of the instruction list, its first number: a back end refuses any other. Version 2
/// adds the walk (finding 5720); version 3 the name of each call's receiver ([`name`]), `UGET`, and
/// the doors of one hand-written predicate (finding 5956's E1).
pub const VERSION: i32 = 3;

/// Where the main routine starts: after the version, the door, the register count and the walk.
pub const START: usize = 4;

/// How a door walks its elements, the list's fourth number, as stock's `partition` walks them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Walk {
    /// A door of one element (0): no walk.
    One,
    /// `for (const e of elements)` (1), stock's three-valued `partition`: the length read at each
    /// step, a place that holds no element (a hole) walked as `undefined`.
    Each,
    /// `elements.filter(…)` (2), stock's two-valued `partition`: the length read once, at the start,
    /// a hole passed over.
    Filter,
}

impl Walk {
    pub fn of_number(walk: i32) -> Result<Walk, String> {
        Ok(match walk {
            0 => Walk::One,
            1 => Walk::Each,
            2 => Walk::Filter,
            _ => return Err(format!("not a walk: {walk}")),
        })
    }

    pub fn number(self) -> i32 {
        match self {
            Walk::One => 0,
            Walk::Each => 1,
            Walk::Filter => 2,
        }
    }
}

/// How a back end that writes text names the leaf a call reads (`n`), as stock's code names it at that
/// place, so what JavaScript throws there says what stock's says (`predicate.undecided is not a
/// function`, findings 5713, 5714, 5975). A back end that calls the leaf itself reads no name.
pub mod name {
    /// Unnamed: the leaf by its place (`L[k]`), where no call of stock's names it (the root of a
    /// door of one combination, which a combinator made).
    pub const LEAF: i32 = 0;
    /// `predicate`: `judge(predicate, element)`, as `membership` and `kleene` ask each input.
    pub const PREDICATE: i32 = 1;
    /// `input`: `not()`'s input (`!input.test(element)`, `negatedTest`'s and `not()`'s
    /// `input.undecided?.(element)`).
    pub const INPUT: i32 = 2;
    /// `matchBy`: `matchSelections`' `matchBy(l, r)`, called with the door's pair.
    pub const MATCH_BY: i32 = 3;
    /// `p`: `combine`'s `holds(predicates, (p) => p.test(element))` and two-valued `partition`'s
    /// `predicates.every((p) => p.test(e))`.
    pub const P: i32 = 4;
}

/// The instructions. `d` and `s` name registers, `L` a label, `k` a leaf, `n` its [`name`], `slot`
/// a memo slot.
pub mod op {
    /// `U d k n`: R[d] = `L[k].undecided?.(e) ?? []` (the caller's function, if it has one).
    pub const U: i32 = 0;
    /// `T d k n`: R[d] = `L[k].test(e)`, a matcher's `L[k](e)`, `matchBy`'s `L[k](e, f)`.
    pub const T: i32 = 1;
    /// `NEW d`: R[d] = a new empty list.
    pub const NEW: i32 = 2;
    /// `BOOL d b`: R[d] = the boolean `b` (0 false, 1 true).
    pub const BOOL: i32 = 3;
    /// `NOT d s`: R[d] = the boolean that R[s] is not truthy.
    pub const NOT: i32 = 4;
    /// `SPREAD d s`: every item of R[s] appended to the list R[d].
    pub const SPREAD: i32 = 5;
    /// `JT s L`: to L if R[s] is truthy.
    pub const JT: i32 = 6;
    /// `JF s L`: to L if R[s] is not truthy.
    pub const JF: i32 = 7;
    /// `JIS s b L`: to L if R[s] is the boolean `b` itself.
    pub const JIS: i32 = 8;
    /// `JLEN s L`: to L if R[s]'s length is above 0.
    pub const JLEN: i32 = 9;
    /// `JMP L`.
    pub const JMP: i32 = 10;
    /// `MGET d slot L`: if the memo `slot` remembers this element (by identity), R[d] = what it
    /// remembers; otherwise to L.
    pub const MGET: i32 = 11;
    /// `MSET slot s`: the memo `slot` remembers this element and R[s].
    pub const MSET: i32 = 12;
    /// `REFUSE s`: the host's refusal of R[s] (`refuseUndecided(R[s], 'test()')`), which throws when
    /// it refuses; otherwise on.
    pub const REFUSE: i32 = 13;
    /// `RET s`: the door's answer is R[s].
    pub const RET: i32 = 14;
    /// `ADMIT`: this element is admitted.
    pub const ADMIT: i32 = 15;
    /// `UNDEC s`: every item of R[s] appended to the selection's causes.
    pub const UNDEC: i32 = 16;
    /// `END`: this element is done; the next starts at the main routine.
    pub const END: i32 = 17;
    /// `CALL d L`: R[d] = the answer of the subroutine at L, then on.
    pub const CALL: i32 = 18;
    /// `BACK s`: the end of a subroutine, its answer R[s].
    pub const BACK: i32 = 19;
    /// `MOV d s`: R[d] = R[s].
    pub const MOV: i32 = 20;
    /// `UGET d k n`: R[d] = `L[k].undecided`, as it is (whether `not()`'s input has one).
    pub const UGET: i32 = 21;
}
use op::{
    ADMIT, BACK, BOOL, CALL, END, JF, JIS, JLEN, JMP, JT, MGET, MOV, MSET, NEW, NOT, REFUSE, RET,
    SPREAD, T, U, UGET, UNDEC,
};

/// How many numbers an instruction takes, its opcode included; `None` for a number that is none.
pub fn width(opcode: i32) -> Option<usize> {
    Some(match opcode {
        ADMIT | END => 1,
        NEW | JMP | REFUSE | RET | UNDEC | BACK => 2,
        BOOL | NOT | SPREAD | JT | JF | JLEN | MSET | MOV | CALL => 3,
        U | T | UGET | JIS | MGET => 4,
        _ => return None,
    })
}

/// The label of a jump (`JT`, `JF`, `JIS`, `JLEN`, `JMP`, `MGET`) at `at`, if it is one.
pub fn label_of(list: &[i32], at: usize) -> Option<i32> {
    let o = *list.get(at)?;
    let k = match o {
        JMP => 1,
        JT | JF | JLEN => 2,
        JIS | MGET => 3,
        _ => return None,
    };
    list.get(at + k).copied()
}

/// What is asked of the predicates, numbered as the hosts number it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// `partition(elements, roots)`.
    Partition,
    /// `membership(roots, op, element)`.
    Membership(Op),
    /// The root's own `test(element)`.
    Test,
    /// The root's own `undecided(element)`.
    Undecided,
    /// A hand-written predicate as `membership` judges it (`read: three`): `judge(predicate, e)`,
    /// its boolean, or else the value spread into new causes as `causes.push(...m)` spreads it.
    Judged,
    /// A hand-written predicate as `not()` reads its input (`read: not`): its causes, spread, where
    /// it has a truthy `undecided` that gives any, else `test`'s truthiness.
    Negand,
    /// A hand-written predicate's `test` read by its truthiness (`read: two`).
    Truth,
    /// `matchSelections`' `matchBy(l, r)` read by its truthiness, the door's element a pair.
    Matched,
}

impl Asked {
    pub fn of_number(door: i32) -> Result<Asked, String> {
        Ok(match door {
            0 => Asked::Partition,
            1 => Asked::Membership(Op::All),
            2 => Asked::Membership(Op::Any),
            3 => Asked::Test,
            4 => Asked::Undecided,
            5 => Asked::Judged,
            6 => Asked::Negand,
            7 => Asked::Truth,
            8 => Asked::Matched,
            _ => return Err(format!("not a door: {door}")),
        })
    }

    pub fn number(self) -> i32 {
        match self {
            Asked::Partition => 0,
            Asked::Membership(Op::All) => 1,
            Asked::Membership(Op::Any) => 2,
            Asked::Test => 3,
            Asked::Undecided => 4,
            Asked::Judged => 5,
            Asked::Negand => 6,
            Asked::Truth => 7,
            Asked::Matched => 8,
        }
    }
}

fn n(x: usize) -> i32 {
    i32::try_from(x).unwrap_or(i32::MAX)
}

/// A `kleene`'s `of(e)`: a subroutine per node, its answer in a register of its own.
struct Sub<'p> {
    node: &'p Node,
    reg: i32,
    start: Option<i32>,
    sites: Vec<usize>,
}

struct Compiler<'p> {
    code: Vec<i32>,
    regs: i32,
    subs: Vec<Sub<'p>>,
    by: HashMap<*const Node, usize>,
}

impl<'p> Compiler<'p> {
    fn reg(&mut self) -> i32 {
        self.regs = self.regs.saturating_add(1);
        self.regs - 1
    }

    fn emit(&mut self, xs: &[i32]) {
        self.code.extend_from_slice(xs);
    }

    fn here(&self) -> i32 {
        n(self.code.len())
    }

    /// An instruction whose last operand is a label, patched later: where the label is.
    fn jump(&mut self, xs: &[i32]) -> usize {
        self.emit(xs);
        self.code.push(-1);
        self.code.len() - 1
    }

    fn patch(&mut self, at: usize) {
        let h = self.here();
        if let Some(c) = self.code.get_mut(at) {
            *c = h;
        }
    }

    /// `p.test(e)`: a leaf's own; `every`/`some` of the inputs' `test` (truthy) and `!` for a
    /// two-valued combination; `kleene`'s `test` (its membership, refused when undecided, then
    /// `false`); `negatedTest` (the input's `undecided` refused, then `!input.test(e)`).
    /// `named`: how the text names `p` where it is a leaf ([`name`]); what it combines is named as
    /// stock's closure of its kind names it (`combine`'s `p`, `not()`'s `input`, `judge`'s
    /// `predicate`).
    fn test(&mut self, p: &'p Node, named: i32) -> i32 {
        match p {
            Node::Leaf { leaf, .. } => {
                let d = self.reg();
                self.emit(&[T, d, n(*leaf), named]);
                d
            }
            Node::Two(o, inputs) => {
                let d = self.reg();
                let any = *o == Op::Any;
                let mut exits = Vec::new();
                for q in inputs {
                    let v = self.test(q, name::P);
                    exits.push(self.jump(&[if any { JT } else { JF }, v]));
                }
                self.emit(&[BOOL, d, i32::from(!any)]);
                let end = self.jump(&[JMP]);
                for x in exits {
                    self.patch(x);
                }
                self.emit(&[BOOL, d, i32::from(any)]);
                self.patch(end);
                d
            }
            Node::Not(q) => {
                let v = self.test(q, name::INPUT);
                let d = self.reg();
                self.emit(&[NOT, d, v]);
                d
            }
            Node::Kleene(..) => {
                let m = self.of(p);
                let d = self.reg();
                let b1 = self.jump(&[JIS, m, 1]);
                let b0 = self.jump(&[JIS, m, 0]);
                self.emit(&[REFUSE, m, BOOL, d, 0]);
                let end = self.jump(&[JMP]);
                self.patch(b1);
                self.patch(b0);
                self.emit(&[MOV, d, m]);
                self.patch(end);
                d
            }
            Node::Negated(q) => {
                let u = self.undecided(q, name::INPUT);
                self.emit(&[REFUSE, u]);
                let v = self.test(q, name::INPUT);
                let d = self.reg();
                self.emit(&[NOT, d, v]);
                d
            }
        }
    }

    /// `p.undecided?.(e) ?? []`: a leaf's own, read at each call; nothing for a two-valued
    /// combination; `kleene`'s (its membership's causes, else `[]`); `not()`'s is its input's.
    fn undecided(&mut self, p: &'p Node, named: i32) -> i32 {
        match p {
            Node::Leaf { leaf, .. } => {
                let d = self.reg();
                self.emit(&[U, d, n(*leaf), named]);
                d
            }
            Node::Two(..) | Node::Not(_) => {
                let d = self.reg();
                self.emit(&[NEW, d]);
                d
            }
            Node::Kleene(..) => {
                let m = self.of(p);
                let d = self.reg();
                let b1 = self.jump(&[JIS, m, 1]);
                let b0 = self.jump(&[JIS, m, 0]);
                self.emit(&[MOV, d, m]);
                let end = self.jump(&[JMP]);
                self.patch(b1);
                self.patch(b0);
                self.emit(&[NEW, d]);
                self.patch(end);
                d
            }
            Node::Negated(q) => self.undecided(q, name::INPUT),
        }
    }

    /// `judge(p, e)`: its causes when it has any (a `length` above 0), else its `test`. What a
    /// two-valued combination made has no `undecided` of its own, so only its `test` is asked.
    fn judge(&mut self, p: &'p Node, named: i32) -> i32 {
        if matches!(p, Node::Two(..) | Node::Not(_)) {
            return self.test(p, named);
        }
        let u = self.undecided(p, named);
        let d = self.reg();
        let has = self.jump(&[JLEN, u]);
        let t = self.test(p, named);
        self.emit(&[MOV, d, t]);
        let end = self.jump(&[JMP]);
        self.patch(has);
        self.emit(&[MOV, d, u]);
        self.patch(end);
        d
    }

    /// `membership(inputs, op, e)`: each input judged in turn; the boolean that settles the
    /// combination returns, the other is passed over, any other value is spread into the causes;
    /// then the causes if there are any, else all's `true` or any's `false`.
    fn membership(&mut self, inputs: &'p [Node], o: Op) -> i32 {
        let c = self.reg();
        self.emit(&[NEW, c]);
        let d = self.reg();
        let any = o == Op::Any;
        let mut rets = Vec::new();
        for q in inputs {
            let m = self.judge(q, name::PREDICATE);
            rets.push((self.jump(&[JIS, m, i32::from(any)]), m));
            let skip = self.jump(&[JIS, m, i32::from(!any)]);
            self.emit(&[SPREAD, c, m]);
            self.patch(skip);
        }
        let has = self.jump(&[JLEN, c]);
        self.emit(&[BOOL, d, i32::from(!any)]);
        let mut ends = vec![self.jump(&[JMP])];
        self.patch(has);
        self.emit(&[MOV, d, c]);
        ends.push(self.jump(&[JMP]));
        for (r, m) in rets {
            self.patch(r);
            self.emit(&[MOV, d, m]);
            ends.push(self.jump(&[JMP]));
        }
        for e in ends {
            self.patch(e);
        }
        d
    }

    /// `Boolean(v)`: the boolean that `v` is truthy, as `!!v` reads it.
    fn truth(&mut self, v: i32) -> i32 {
        let not = self.reg();
        let d = self.reg();
        self.emit(&[NOT, not, v, NOT, d, not]);
        d
    }

    /// `p` as `not()` reads its input: where it has a truthy `undecided` and that gives causes (a
    /// `length` above 0), its causes spread into new ones; else its `test`'s truthiness.
    fn negand(&mut self, p: &'p Node) -> Result<(), String> {
        let Node::Leaf { leaf, .. } = p else {
            return Err("not()'s input read of what a combinator made".into());
        };
        let k = n(*leaf);
        let has = self.reg();
        self.emit(&[UGET, has, k, name::INPUT]);
        let none = self.jump(&[JF, has]);
        let u = self.reg();
        self.emit(&[U, u, k, name::INPUT]);
        let causes = self.jump(&[JLEN, u]);
        self.patch(none);
        let t = self.test(p, name::INPUT);
        let d = self.truth(t);
        self.emit(&[RET, d]);
        self.patch(causes);
        let c = self.reg();
        self.emit(&[NEW, c, SPREAD, c, u, RET, c]);
        Ok(())
    }

    /// `kleene`'s `of(e)`: a call of the node's subroutine, its answer in the node's register.
    fn of(&mut self, p: &'p Node) -> i32 {
        let key: *const Node = p;
        let i = match self.by.get(&key) {
            Some(i) => *i,
            None => {
                let reg = self.reg();
                self.subs.push(Sub {
                    node: p,
                    reg,
                    start: None,
                    sites: Vec::new(),
                });
                self.by.insert(key, self.subs.len() - 1);
                self.subs.len() - 1
            }
        };
        let reg = self.subs.get(i).map_or(0, |s| s.reg);
        self.emit(&[CALL, reg]);
        let at = self.code.len();
        self.code.push(-1);
        if let Some(sub) = self.subs.get_mut(i) {
            sub.sites.push(at);
        }
        self.subs.get(i).map_or(0, |s| s.reg)
    }

    /// Each subroutine after the main routine: what the memo remembers of this element, else the
    /// membership, remembered after it is known (a throw leaves the memo as it was).
    fn subroutines(&mut self) {
        let mut i = 0;
        while let Some(sub) = self.subs.get(i) {
            let (node, reg) = (sub.node, sub.reg);
            let start = self.here();
            if let Some(s) = self.subs.get_mut(i) {
                s.start = Some(start);
            }
            if let Node::Kleene(o, inputs, slot) = node {
                let miss = self.jump(&[MGET, reg, n(*slot)]);
                self.emit(&[BACK, reg]);
                self.patch(miss);
                let m = self.membership(inputs, *o);
                self.emit(&[MOV, reg, m, MSET, n(*slot), reg, BACK, reg]);
            }
            i += 1;
        }
        for sub in &self.subs {
            let start = sub.start.unwrap_or(-1);
            for at in &sub.sites {
                if let Some(c) = self.code.get_mut(*at) {
                    *c = start;
                }
            }
        }
    }
}

/// The program compiled for `door`: the instruction list every back end runs.
pub fn compile(program: &Program, door: Asked) -> Result<Vec<i32>, String> {
    let walk = match door {
        Asked::Partition if program.roots.iter().any(Node::three_valued) => Walk::Each,
        Asked::Partition => Walk::Filter,
        _ => Walk::One,
    };
    let mut c = Compiler {
        code: vec![VERSION, door.number(), 0, walk.number()],
        regs: 0,
        subs: Vec::new(),
        by: HashMap::new(),
    };
    let roots = &program.roots;
    match door {
        Asked::Test | Asked::Undecided => {
            let [root] = roots.as_slice() else {
                return Err(format!(
                    "a door of one predicate asked of {} predicates",
                    roots.len()
                ));
            };
            let r = if door == Asked::Test {
                c.test(root, name::LEAF)
            } else {
                c.undecided(root, name::LEAF)
            };
            c.emit(&[RET, r]);
        }
        Asked::Judged | Asked::Negand | Asked::Truth | Asked::Matched => {
            let [root] = roots.as_slice() else {
                return Err(format!(
                    "a door of one predicate asked of {} predicates",
                    roots.len()
                ));
            };
            match door {
                // `membership`'s `judge`, then its `m === true || m === false`, else `push(...m)`.
                Asked::Judged => {
                    let m = c.judge(root, name::PREDICATE);
                    let yes = c.jump(&[JIS, m, 1]);
                    let no = c.jump(&[JIS, m, 0]);
                    let d = c.reg();
                    c.emit(&[NEW, d, SPREAD, d, m, RET, d]);
                    c.patch(yes);
                    c.patch(no);
                    c.emit(&[RET, m]);
                }
                Asked::Negand => c.negand(root)?,
                _ => {
                    let named = if door == Asked::Matched {
                        name::MATCH_BY
                    } else {
                        name::PREDICATE
                    };
                    let t = c.test(root, named);
                    let d = c.truth(t);
                    c.emit(&[RET, d]);
                }
            }
        }
        Asked::Membership(o) => {
            let r = c.membership(roots, o);
            c.emit(&[RET, r]);
        }
        // Without an input that has a truthy `undecided`, the two-valued filter: `every` root's
        // `test`, read as truthy.
        Asked::Partition if !roots.iter().any(Node::three_valued) => {
            let mut skips = Vec::new();
            for root in roots {
                let v = c.test(root, name::P);
                skips.push(c.jump(&[JF, v]));
            }
            c.emit(&[ADMIT]);
            for s in skips {
                c.patch(s);
            }
            c.emit(&[END]);
        }
        Asked::Partition => {
            let m = c.membership(roots, Op::All);
            let yes = c.jump(&[JIS, m, 1]);
            let no = c.jump(&[JIS, m, 0]);
            c.emit(&[UNDEC, m, END]);
            c.patch(yes);
            c.emit(&[ADMIT]);
            c.patch(no);
            c.emit(&[END]);
        }
    }
    c.subroutines();
    if let Some(r) = c.code.get_mut(2) {
        *r = c.regs;
    }
    Ok(c.code)
}

/// The list's door, register count and walk, its version checked, and the walk one of the door's: a
/// partition walks as `for…of` or as `filter`, any other door has one element.
pub fn header(list: &[i32]) -> Result<(Asked, usize, Walk), String> {
    match list {
        [VERSION, door, regs, walk, ..] => {
            let (door, walk) = (Asked::of_number(*door)?, Walk::of_number(*walk)?);
            if (door == Asked::Partition) == (walk == Walk::One) {
                return Err(format!("a walk {walk:?} for the door {door:?}"));
            }
            Ok((
                door,
                usize::try_from(*regs).map_err(|_| format!("a register count of {regs}"))?,
                walk,
            ))
        }
        [version, ..] => Err(format!(
            "an instruction list of version {version}, where this kernel reads {VERSION}"
        )),
        [] => Err("an empty instruction list".into()),
    }
}

/// The caller's functions and values, on the host, read with the host's own operators: a back end
/// that runs the list in the kernel calls the caller's functions through this. Elements are named by
/// their place in the door's elements; a door of one element has one, at 0.
pub trait Host {
    /// A value of the host's.
    type Value: Clone;
    /// What a caller's function, or reading one of its values, raised.
    type Error;
    /// How many places the door's elements have now (their `length`): a [`Walk::Filter`] reads it
    /// once, at the start, a [`Walk::Each`] at each step, so an element a caller's function adds
    /// during the door is walked as stock walks it.
    fn length(&mut self) -> Result<usize, Self::Error>;
    /// Whether the place holds an element (`place in elements`): a [`Walk::Filter`] passes over one
    /// that does not (a hole).
    fn present(&mut self, element: usize) -> Result<bool, Self::Error>;
    /// `leaf.undecided?.(element) ?? []`: the leaf's `undecided`, read at each call.
    fn undecided(&mut self, leaf: usize, element: usize) -> Result<Self::Value, Self::Error>;
    /// `leaf.test(element)`, a matcher's `leaf(element)`.
    fn test(&mut self, leaf: usize, element: usize) -> Result<Self::Value, Self::Error>;
    /// `leaf.undecided`, as it is: whether `not()`'s input has one.
    fn undecided_member(&mut self, leaf: usize) -> Result<Self::Value, Self::Error>;
    /// A new empty list.
    fn list(&mut self) -> Result<Self::Value, Self::Error>;
    /// The boolean itself.
    fn boolean(&mut self, b: bool) -> Result<Self::Value, Self::Error>;
    /// Whether the value is truthy.
    fn truthy(&mut self, v: &Self::Value) -> Result<bool, Self::Error>;
    /// Whether the value is the boolean `b` itself.
    fn is_boolean(&mut self, v: &Self::Value, b: bool) -> Result<bool, Self::Error>;
    /// Whether the value's length is above 0.
    fn has_items(&mut self, v: &Self::Value) -> Result<bool, Self::Error>;
    /// Every item of `from` appended to the list `into`.
    fn spread(&mut self, into: &mut Self::Value, from: &Self::Value) -> Result<(), Self::Error>;
    /// What the memo `slot` remembers of the element, if it remembers this element (by identity).
    fn remembered(
        &mut self,
        slot: usize,
        element: usize,
    ) -> Result<Option<Self::Value>, Self::Error>;
    /// The memo `slot` remembers the element and the value.
    fn remember(&mut self, slot: usize, element: usize, v: &Self::Value)
    -> Result<(), Self::Error>;
    /// The refusal of the value, raised when it refuses.
    fn refuse(&mut self, v: &Self::Value) -> Result<(), Self::Error>;
}

/// A door's answer: a value, or the places admitted and the causes of those not decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ran<V> {
    Value(V),
    Partition { admitted: Vec<usize>, undecided: V },
}

/// Why a door gave no answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop<E> {
    /// The host's: a caller's function, or reading one of its values, raised.
    Host(E),
    /// The list or the call is not one this kernel compiled.
    Broken(String),
}

struct Machine<'h, H: Host> {
    host: &'h mut H,
    list: &'h [i32],
    regs: Vec<Option<H::Value>>,
}

type R<T, E> = Result<T, Stop<E>>;

impl<H: Host> Machine<'_, H> {
    fn at(&self, k: usize) -> R<i32, H::Error> {
        self.list
            .get(k)
            .copied()
            .ok_or_else(|| Stop::Broken(format!("no number at {k}")))
    }

    fn index(&self, k: usize) -> R<usize, H::Error> {
        let v = self.at(k)?;
        usize::try_from(v).map_err(|_| Stop::Broken(format!("a negative operand at {k}")))
    }

    fn get(&self, k: usize) -> R<&H::Value, H::Error> {
        let r = self.index(k)?;
        match self.regs.get(r) {
            Some(Some(v)) => Ok(v),
            _ => Err(Stop::Broken(format!("register {r} read before it is set"))),
        }
    }

    fn set(&mut self, k: usize, v: H::Value) -> R<(), H::Error> {
        let r = self.index(k)?;
        match self.regs.get_mut(r) {
            Some(slot) => {
                *slot = Some(v);
                Ok(())
            }
            None => Err(Stop::Broken(format!("no register {r}"))),
        }
    }

    /// An instruction on values at `pc`, for element `e`: what it reads and writes, the caller's
    /// functions called where it says.
    fn operate(&mut self, o: i32, pc: usize, e: usize) -> R<(), H::Error> {
        let host = |e: H::Error| Stop::Host(e);
        match o {
            U | T | UGET => {
                let leaf = self.index(pc + 2)?;
                let v = match o {
                    U => self.host.undecided(leaf, e),
                    T => self.host.test(leaf, e),
                    _ => self.host.undecided_member(leaf),
                }
                .map_err(host)?;
                self.set(pc + 1, v)?;
                Ok(())
            }
            NEW => {
                let v = self.host.list().map_err(host)?;
                self.set(pc + 1, v)?;
                Ok(())
            }
            BOOL => {
                let b = self.at(pc + 2)? == 1;
                let v = self.host.boolean(b).map_err(host)?;
                self.set(pc + 1, v)?;
                Ok(())
            }
            NOT => {
                let s = self.get(pc + 2)?.clone();
                let t = self.host.truthy(&s).map_err(host)?;
                let v = self.host.boolean(!t).map_err(host)?;
                self.set(pc + 1, v)?;
                Ok(())
            }
            SPREAD => {
                let s = self.get(pc + 2)?.clone();
                let d = self.index(pc + 1)?;
                let mut into =
                    self.regs.get_mut(d).and_then(Option::take).ok_or_else(|| {
                        Stop::Broken(format!("register {d} read before it is set"))
                    })?;
                let spread = self.host.spread(&mut into, &s);
                self.set(pc + 1, into)?;
                spread.map_err(host)?;
                Ok(())
            }
            MSET => {
                let slot = self.index(pc + 1)?;
                let v = self.get(pc + 2)?.clone();
                self.host.remember(slot, e, &v).map_err(host)?;
                Ok(())
            }
            REFUSE => {
                let v = self.get(pc + 1)?.clone();
                self.host.refuse(&v).map_err(host)?;
                Ok(())
            }
            MOV => {
                let v = self.get(pc + 2)?.clone();
                self.set(pc + 1, v)?;
                Ok(())
            }
            _ => Err(Stop::Broken(format!(
                "not an instruction on values: {o} at {pc}"
            ))),
        }
    }

    /// One element through the main routine: whether it ended (`END`) or answered (`RET`).
    fn element(
        &mut self,
        e: usize,
        admitted: &mut Vec<usize>,
        x: &mut H::Value,
    ) -> R<Option<H::Value>, H::Error> {
        let mut pc = START;
        // Each call's way back, and where its answer goes.
        let mut stack: Vec<(usize, usize)> = Vec::new();
        loop {
            let o = self.at(pc)?;
            let w =
                width(o).ok_or_else(|| Stop::Broken(format!("not an instruction: {o} at {pc}")))?;
            let next = pc + w;
            let jump = |m: &Self| -> R<usize, H::Error> {
                let l = label_of(m.list, pc)
                    .ok_or_else(|| Stop::Broken(format!("no label at {pc}")))?;
                let l = usize::try_from(l)
                    .map_err(|_| Stop::Broken(format!("a negative label at {pc}")))?;
                if l <= pc {
                    return Err(Stop::Broken(format!("a jump back at {pc}")));
                }
                Ok(l)
            };
            let host = |e: H::Error| Stop::Host(e);
            pc = match o {
                U | T | UGET | NEW | BOOL | NOT | SPREAD | MSET | REFUSE | MOV => {
                    self.operate(o, pc, e)?;
                    next
                }
                JT | JF => {
                    let s = self.get(pc + 1)?.clone();
                    if self.host.truthy(&s).map_err(host)? == (o == JT) {
                        jump(self)?
                    } else {
                        next
                    }
                }
                JIS => {
                    let s = self.get(pc + 1)?.clone();
                    let b = self.at(pc + 2)? == 1;
                    if self.host.is_boolean(&s, b).map_err(host)? {
                        jump(self)?
                    } else {
                        next
                    }
                }
                JLEN => {
                    let s = self.get(pc + 1)?.clone();
                    if self.host.has_items(&s).map_err(host)? {
                        jump(self)?
                    } else {
                        next
                    }
                }
                JMP => jump(self)?,
                MGET => {
                    let slot = self.index(pc + 2)?;
                    match self.host.remembered(slot, e).map_err(host)? {
                        Some(v) => {
                            self.set(pc + 1, v)?;
                            next
                        }
                        None => jump(self)?,
                    }
                }
                RET => return Ok(Some(self.get(pc + 1)?.clone())),
                ADMIT => {
                    admitted.push(e);
                    next
                }
                UNDEC => {
                    let v = self.get(pc + 1)?.clone();
                    self.host.spread(x, &v).map_err(host)?;
                    next
                }
                END => return Ok(None),
                // Every call is forward, as every jump is: no subroutine calls itself.
                CALL => {
                    let l = self.index(pc + 2)?;
                    if l <= pc {
                        return Err(Stop::Broken(format!("a call back at {pc}")));
                    }
                    stack.push((next, pc + 1));
                    l
                }
                BACK => {
                    let (back, d) = stack
                        .pop()
                        .ok_or_else(|| Stop::Broken(format!("a return with no call at {pc}")))?;
                    let v = self.get(pc + 1)?.clone();
                    self.set(d, v)?;
                    back
                }
                _ => return Err(Stop::Broken(format!("not an instruction: {o} at {pc}"))),
            };
        }
    }
}

/// The list run by the kernel over the host's elements, each of the caller's functions called on
/// the host when the list says: element by element for a partition, walked as the list says, the
/// one element for any other door.
pub fn run<H: Host>(list: &[i32], host: &mut H) -> Result<Ran<H::Value>, Stop<H::Error>> {
    let (_, regs, walk) = header(list).map_err(Stop::Broken)?;
    let length = host.length().map_err(Stop::Host)?;
    if walk == Walk::One && length != 1 {
        return Err(Stop::Broken(format!(
            "a door of one element asked of {length}"
        )));
    }
    let mut undecided = host.list().map_err(Stop::Host)?;
    let mut m = Machine {
        host,
        list,
        regs: vec![None; regs],
    };
    let mut admitted = Vec::new();
    let mut e = 0;
    loop {
        let reached = match walk {
            Walk::One | Walk::Filter => e < length,
            Walk::Each => e < m.host.length().map_err(Stop::Host)?,
        };
        if !reached {
            break;
        }
        let skipped = walk == Walk::Filter && !m.host.present(e).map_err(Stop::Host)?;
        if !skipped && let Some(v) = m.element(e, &mut admitted, &mut undecided)? {
            return Ok(Ran::Value(v));
        }
        e += 1;
    }
    if walk == Walk::One {
        Err(Stop::Broken("a door that answered nothing".into()))
    } else {
        Ok(Ran::Partition {
            admitted,
            undecided,
        })
    }
}

/// The door asked of the program on the host's elements: compiled, then run by the kernel.
pub fn evaluate<H: Host>(
    program: &Program,
    door: Asked,
    host: &mut H,
) -> Result<Ran<H::Value>, Stop<H::Error>> {
    let list = compile(program, door).map_err(Stop::Broken)?;
    run(&list, host)
}

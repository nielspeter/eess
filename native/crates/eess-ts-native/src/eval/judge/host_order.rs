//! A selection's predicates written by hand asked in eess-ts's order, over eess-ts's candidates
//! (finding 4431). eess-ts keeps an element where every predicate of `.that()…` holds, reading
//! them in order element by element (`partition`: `every`, or `membership`'s `all` where one can
//! be undecided; `and()`, `or()` and `not()` read their inputs the same way): a predicate's `test`
//! is called of an element only where the predicates before it did not already decide it, and its
//! throw is the query's only there. So the host is asked one predicate written by hand at a time:
//! the first, in that order, that an element reaches unanswered, of exactly the elements that reach
//! it. One that no element reaches is answered with nothing, and never asked. The selection's
//! reads of TypeScript's checker are answered before (finding 5876), so a predicate after one is
//! asked of what the read lets through; a condition's functions after (finding 5877), of what the
//! selection keeps.
//!
//! A read eess-ts throws at (a type read of a function outside TypeScript's program, finding 5704;
//! `extend()` or `implement()` of a class there, finding 5914) ends its selection at that element
//! (finding 5900): a predicate written by hand is asked of the
//! elements before it, and of it where the predicate comes first; the throw is the answer. Where
//! such a function reaches a predicate unanswered, the predicate is asked of the elements up to it
//! only, since whether eess-ts reads on past it turns on that answer; where it does not throw, the
//! predicate is asked again, of the elements after it that reach it (finding 5913).
//!
//! How often a predicate is called is not promised (ADR-025 amendment 2, clause 10); which
//! elements it is called of decides whether its throw is the query's, and that is the answer.

use super::super::by_text::Reading;
use super::super::{Asking, Context, Finding, HostPred, Pred, Rule, host_mark_text, host_preds};
use crate::eval_rest::El;
use crate::project::File;

/// A subject of the rule's builder before its predicates (eess-ts's `getElements()`), in order.
enum Subject<'a> {
    Function(&'a File, &'a crate::functions::FunctionFact),
    Call(&'a File, &'a crate::calls::CallFact),
    /// A class, type, JSX element or module of the file.
    Element(&'a File, El),
}

impl Subject<'_> {
    fn file(&self) -> &File {
        match self {
            Subject::Function(file, _) | Subject::Call(file, _) | Subject::Element(file, _) => file,
        }
    }
    /// The key the host's answer keeps the subject by ([`crate::host_view::tested`]).
    fn key(&self) -> Option<(u32, u32)> {
        match self {
            Subject::Function(_, f) => Some((f.start, f.end)),
            Subject::Call(_, c) => Some((c.start, c.end)),
            Subject::Element(file, el) => match *el {
                El::Class(k) | El::Type(k) => {
                    u32::try_from(k).ok().map(crate::host_view::class_key)
                }
                El::Jsx(k) => file.facts.rest.jsx.get(k).map(|j| (j.start, j.end)),
                El::Module => Some(crate::host_view::MODULE_KEY),
            },
        }
    }
}

/// A predicate's value over one subject as eess-ts's selection reads it (ADR-021's three values),
/// the predicate written by hand it reaches unanswered (or answered only for the subjects before
/// it, [`Asking::cut`]), or a read eess-ts throws at.
enum Reach<'r> {
    Is(Value3),
    Asks(&'r HostPred),
    Throws,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Value3 {
    True,
    False,
    Undecided,
    /// A read of TypeScript's checker not answered yet: it may go either way, so whatever it
    /// could let through is read on. The judgement asks the selection's reads before these
    /// predicates (`judge::predicate_reads`, finding 5876), so each is answered here.
    Unknown,
}

impl Value3 {
    fn of(holds: bool) -> Value3 {
        if holds { Value3::True } else { Value3::False }
    }
    fn not(self) -> Value3 {
        match self {
            Value3::True => Value3::False,
            Value3::False => Value3::True,
            other => other,
        }
    }
}

/// Reads the rule's predicates over one subject, in eess-ts's order.
struct Reader<'c, 'a> {
    context: &'c Context<'a>,
    subject: &'c Subject<'a>,
    /// Each predicate written by hand with its asking that holds the subject: `None` past its
    /// last cut.
    askings: &'c [(&'c HostPred, Option<&'c Asking>)],
    /// The glob that is asked by the text of an import too (bug 1181).
    by_text: Option<&'c Reading<'c>>,
}

impl Reader<'_, '_> {
    fn reach<'r>(&self, pred: &'r Pred) -> Reach<'r> {
        match pred {
            Pred::Host(host) => match self.asking(host) {
                Some(asking) if asking.answered() => Reach::Is(self.answered(host)),
                _ => Reach::Asks(host),
            },
            Pred::Not(inner) => match self.reach(inner) {
                Reach::Is(value) => Reach::Is(value.not()),
                asks => asks,
            },
            Pred::And(list) => self.membership(list, true),
            Pred::Or(list) => self.membership(list, false),
            leaf if self.throws(leaf) => Reach::Throws,
            leaf => Reach::Is(self.leaf(leaf)),
        }
    }

    /// The asking of `host` that holds the subject.
    fn asking(&self, host: &HostPred) -> Option<&Asking> {
        self.askings
            .iter()
            .find(|(h, _)| std::ptr::eq(*h, host))
            .and_then(|(_, asking)| *asking)
    }

    /// Whether eess-ts's read of `pred` throws over the subject (finding 5704): a type read of a
    /// function outside TypeScript's program, or the class chain of a class there (finding 5914).
    /// Said here without judging it, which would set the throw before the predicates written by
    /// hand before it are asked.
    fn throws(&self, pred: &Pred) -> bool {
        outside(self.subject, self.context) && throws_at(pred)
    }

    /// `membership(list, all ? 'all' : 'any')`: the input that decides (false for `all`, true for
    /// `any`) ends the reading; one undecided, or not read yet, does not.
    fn membership<'r>(&self, list: &'r [Pred], all: bool) -> Reach<'r> {
        let deciding = if all { Value3::False } else { Value3::True };
        let mut out = if all { Value3::True } else { Value3::False };
        for pred in list {
            match self.reach(pred) {
                Reach::Is(value) if value == deciding => return Reach::Is(value),
                Reach::Is(Value3::Unknown) => out = Value3::Unknown,
                Reach::Is(Value3::Undecided) if out != Value3::Unknown => out = Value3::Undecided,
                Reach::Is(_) => {}
                ends @ (Reach::Asks(_) | Reach::Throws) => return ends,
            }
        }
        Reach::Is(out)
    }

    /// What the host answered for the subject: kept, undecided (its causes), or neither.
    fn answered(&self, host: &HostPred) -> Value3 {
        let path = self.subject.file().path.as_str();
        let Some(key) = self.subject.key() else {
            return Value3::False;
        };
        if host.kept(path, key) {
            Value3::True
        } else if host.causes(path, key).is_some() {
            Value3::Undecided
        } else {
            Value3::False
        }
    }

    /// Any other predicate, as the selection judges it; a read of TypeScript's checker not answered
    /// yet (none is, finding 5876) is read past ([`Value3::Unknown`]), never judged unanswered.
    fn leaf(&self, pred: &Pred) -> Value3 {
        let waits = match pred {
            Pred::Fn(crate::fn_eval::FnPred::Typed(typed)) => !typed.read.answered(),
            Pred::Rest(rest) => rest.element_read().is_some_and(|r| !r.answered()),
            _ => false,
        };
        if waits {
            return Value3::Unknown;
        }
        let context = self.context;
        if let (Some(reading), Subject::Element(file, _)) = (self.by_text, self.subject)
            && let Some(holds) = reading.holds(context, pred, file)
        {
            return Value3::of(holds);
        }
        let holds = match *self.subject {
            Subject::Function(file, function) => context.holds_fn(pred, file, function),
            Subject::Call(file, call) => context.holds_call(pred, file, call),
            Subject::Element(file, el) => context.holds(pred, file, el),
        };
        Value3::of(holds)
    }
}

/// Whether the rule selects the module `file`, or cannot judge it, once its predicates written by hand are
/// answered; `by_text` with the one glob asked by the text too.
pub(in crate::eval) fn may_select(
    rule: &Rule,
    context: &Context,
    file: &File,
    by_text: Option<&Reading>,
) -> bool {
    let preds = host_preds(rule);
    let askings: Vec<(&HostPred, Option<&Asking>)> =
        preds.iter().map(|h| (*h, Some(h.first()))).collect();
    let reader = Reader {
        context,
        subject: &Subject::Element(file, El::Module),
        askings: &askings,
        by_text,
    };
    !matches!(
        reader.membership(&rule.preds, true),
        Reach::Is(Value3::False)
    )
}

/// Whether the subject is one eess-ts's reads throw at outside TypeScript's program: a function
/// or a class of a file the program leaves out (finding 5704).
fn outside(subject: &Subject, context: &Context) -> bool {
    matches!(
        subject,
        Subject::Function(..) | Subject::Element(_, El::Class(_))
    ) && context.project.takes_js.leaves_out(&subject.file().path)
}

/// Whether `pred` is a read eess-ts throws at over a subject outside TypeScript's program
/// ([`outside`]): a type read of a function, or `extend()` and `implement()` as predicates, which
/// read a class's chain (`getBaseClass()`, finding 5914).
fn throws_at(pred: &Pred) -> bool {
    match pred {
        Pred::Fn(crate::fn_eval::FnPred::Typed(typed)) => typed.thrown_outside_program().is_some(),
        Pred::Rest(
            crate::eval_rest::RestPred::Extends(_) | crate::eval_rest::RestPred::Implements(_),
        ) => true,
        _ => false,
    }
}

/// Whether any of `preds`, anywhere in it, is a read eess-ts throws at over a subject outside
/// TypeScript's program ([`throws_at`]).
fn may_throw(preds: &[Pred]) -> bool {
    preds.iter().any(|pred| match pred {
        Pred::Not(inner) => may_throw(std::slice::from_ref(inner)),
        Pred::Or(list) | Pred::And(list) => may_throw(list),
        leaf => throws_at(leaf),
    })
}

/// The subjects of the rule's builder before its predicates, as `select` reads them: a
/// `functions()` rule's with its options, and of those only the ones a condition was given.
fn subjects<'a>(rule: &'a Rule, context: &Context<'a>) -> Vec<Subject<'a>> {
    if let Some(selection) = &rule.within {
        return super::callbacks_of(selection, context, &[], &[])
            .into_iter()
            .map(|e| Subject::Function(e.file, e.function))
            .collect();
    }
    if rule.head == "functions" {
        return super::functions_of(rule, context, &[], &[])
            .into_iter()
            .map(|e| Subject::Function(e.file, e.function))
            .collect();
    }
    let only = rule.only.as_ref();
    let files = context
        .project
        .files
        .iter()
        .filter(|f| only.is_none_or(|only| only.file(&f.path)));
    let picked = |f: &File, i: usize| only.is_none_or(|only| only.pick(&f.path, i));
    let mut out = Vec::new();
    for file in files {
        let facts = &file.facts;
        match rule.head.as_str() {
            "calls" => out.extend(
                facts
                    .call_list
                    .iter()
                    .enumerate()
                    .filter(|&(i, _)| picked(file, i))
                    .map(|(_, call)| Subject::Call(file, call)),
            ),
            head => {
                let (count, el): (usize, fn(usize) -> El) = match head {
                    "classes" => (facts.classes.len(), El::Class),
                    "types" => (facts.rest.types.len(), El::Type),
                    "jsxElements" => (facts.rest.jsx.len(), El::Jsx),
                    _ => (1, |_| El::Module),
                };
                out.extend(
                    (0..count)
                        .filter(|&i| picked(file, i))
                        .map(|i| Subject::Element(file, el(i))),
                );
            }
        }
    }
    out
}

/// The marker that asks the host `host` of `asked` (`{"test": id, …}`, as
/// [`crate::host_view::tested`] reads it): functions, classes, types and modules as elements,
/// calls and JSX elements by file and span.
fn marker(host: &HostPred, asked: &[&Subject]) -> String {
    let (field, elements) = match asked.first() {
        Some(Subject::Call(..)) => ("spans", spans("call", asked)),
        Some(Subject::Element(_, El::Jsx(_))) => ("spans", spans("jsx", asked)),
        _ => {
            let list: Vec<serde_json::Value> = asked
                .iter()
                .filter_map(|s| match *s {
                    Subject::Function(file, f) => {
                        Some(crate::host_view::function_element(&file.path, f))
                    }
                    Subject::Element(file, El::Class(k)) => {
                        Some(crate::host_view::element(file, Some(*k)))
                    }
                    Subject::Element(file, El::Type(k)) => {
                        crate::element_reads::element(file, "types", *k)
                    }
                    Subject::Element(file, _) => Some(crate::host_view::element(file, None)),
                    Subject::Call(..) => None,
                })
                .collect();
            ("elements", serde_json::Value::Array(list).to_string())
        }
    };
    // How the context that reads it asks it (findings 5712, 5713).
    let read = serde_json::Value::from(host.read.asked());
    format!(
        r#"{{"test":{},"{field}":{elements},"read":{read},"all":{}}}"#,
        host.id, host.all
    )
}

/// `asked`'s calls or JSX elements by file, in order ([`crate::host_view::span_marker`]).
fn spans(of: &str, asked: &[&Subject]) -> String {
    let mut files: Vec<(&str, Vec<(u32, u32)>)> = Vec::new();
    for subject in asked {
        let path = subject.file().path.as_str();
        let Some(key) = subject.key() else {
            continue;
        };
        match files.last_mut() {
            Some((last, keys)) if *last == path => keys.push(key),
            _ => files.push((path, vec![key])),
        }
    }
    crate::host_view::span_marker(of, files)
}

/// The next predicate written by hand the host is asked, in eess-ts's order, with the elements
/// eess-ts asks it of: its marker. Where no element reaches any that waits, each is answered with
/// nothing (eess-ts calls none of them) and `None` is given; `None` too where none waits.
///
/// The subjects are read in order, and the reading ends at one whose read eess-ts throws at
/// (finding 5900): no subject after it is asked anything. A function outside TypeScript's program
/// that reaches a predicate unanswered ends the reading after it: whether it throws after the
/// predicate turns on the answer, so the predicate is asked of the subjects up to it
/// ([`Asking::cut`]); where it does not throw, a subject after it that reaches the predicate asks
/// it again, in the asking after (finding 5913).
///
/// A module is read once more for each glob written with a dot that names an import of it by the text
/// ([`Reading`], bug 1181): a predicate that it reaches so is asked of it too, since what is said of the
/// glob hangs on the answer.
pub(super) fn next_asked(rule: &Rule, context: &Context) -> Option<Finding> {
    let preds = host_preds(rule);
    if !preds.iter().any(|h| h.waits() || h.cut()) {
        return None;
    }
    let may_throw = may_throw(&rule.preds);
    let subjects = subjects(rule, context);
    let readings = Reading::all(rule);
    let mut askings: Vec<(&HostPred, Option<&Asking>)> =
        preds.iter().map(|h| (*h, Some(h.first()))).collect();
    let mut asking: Vec<(&Subject, &HostPred)> = Vec::new();
    let mut ended_at: Option<&Subject> = None;
    for subject in &subjects {
        let mut reader = Reader {
            context,
            subject,
            askings: &askings,
            by_text: None,
        };
        match reader.membership(&rule.preds, true) {
            Reach::Is(_) => {}
            Reach::Throws => break,
            Reach::Asks(host) => {
                asking.push((subject, host));
                if may_throw && outside(subject, context) {
                    ended_at = Some(subject);
                    break;
                }
            }
        }
        for reading in readings.iter().filter(|r| r.is_of(subject.file())) {
            reader.by_text = Some(reading);
            if let Reach::Asks(host) = reader.membership(&rule.preds, true)
                && !asking
                    .iter()
                    .rev()
                    .take_while(|(of, _)| std::ptr::eq(*of, subject))
                    .any(|(_, asked)| std::ptr::eq(*asked, host))
            {
                asking.push((subject, host));
            }
        }
        // A predicate asked of the subjects up to this one only: past it, its next asking.
        let path = subject.file().path.as_str();
        let key = subject.key();
        for (_, held) in &mut askings {
            if let Some(at) = *held
                && at.cut_at(path, key)
            {
                *held = at.next();
            }
        }
    }
    // The first in eess-ts's order that an element reaches: every element that reaches it read
    // only answered predicates before it, so these are all it is asked of.
    let Some(first) = preds
        .iter()
        .find(|h| asking.iter().any(|(_, a)| std::ptr::eq(*a, **h)))
    else {
        for host in preds.iter().filter(|h| h.waits()) {
            host.answered_with_nothing();
        }
        return None;
    };
    let next = first.again();
    if let Some(at) = ended_at
        && let Some(key) = at.key()
    {
        let _ = next.cut.set((at.file().path.clone(), key));
    }
    let asked: Vec<&Subject> = asking
        .iter()
        .filter(|(_, a)| std::ptr::eq(*a, *first))
        .map(|(s, _)| *s)
        .collect();
    Some(host_mark_text(rule, marker(first, &asked)))
}

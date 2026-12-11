//! eess-md's `taskItems()` (`builders/task-items.ts`): the rule builder over the task boxes of a
//! corpus's documents (`collectTaskItems`, `tasks.rs`), its predicates `areOpen`, `areChecked`,
//! `haveTextMatching` and conditions `haveTextMatching`, `notExist`, and the boxes it cannot read
//! wherever its predicates reach them (`box-mark-findings.ts`). A box is `(document, index in its
//! document's boxes, state)`: the state is the box's own, or one `inScope` reads an unread box as.
use crate::num::usize_of;
use std::collections::HashSet;

use std::rc::Rc;

use serde_json::{Value, json};

use crate::builder::{Ctx, Found, Receipt, RunError, md_violation, unread_finding};
use crate::corpus_rule::{self, Chain, Cond, Leaf, M, Pat, Pred, Run, fold, undecided_findings};
use crate::host::{Host, HostTest};
use crate::lift::Lift;
use crate::link_rule::MdCorpus;
use crate::tasks::{Marks, TaskBox};

/// A box as a predicate reads it: where it is, the state it is read in, and its text.
#[derive(Clone, Debug)]
pub struct B {
    pub d: usize,
    pub i: usize,
    pub state: &'static str,
    pub text: std::rc::Rc<str>,
    pub line: usize,
}

const UNDECLARED_BOX_MARK: &str = "md/undeclared-box-mark";
const MALFORMED_BOX: &str = "md/malformed-box";
const NOT_A_BOX: &str = "If it is not a box, write the bracket escaped (`\\[`) or in inline code.";

/// The boxes of a corpus, read once for a run.
pub struct Boxes {
    pub lists: Vec<std::sync::Arc<[TaskBox]>>,
}

impl Boxes {
    /// Each document's boxes, on the caller's pool's number of threads: each read from its tree
    /// the first time any corpus holding its parse asks with these marks ([`MdCorpus::boxes`]).
    pub fn of(c: &MdCorpus, marks: &[(String, String)]) -> Boxes {
        let m = Marks::of(marks);
        Boxes {
            lists: crate::link_rule::each(c.docs.len(), |d| c.boxes(d, marks, &m)),
        }
    }
    pub fn get(&self, e: &B) -> &TaskBox {
        &self.lists[e.d][e.i]
    }
    pub(crate) fn element(&self, d: usize, i: usize, state: &'static str) -> B {
        B {
            d,
            i,
            state,
            text: self.lists[d][i].text.as_str().into(),
            line: usize_of(self.lists[d][i].line),
        }
    }
}

pub(crate) fn read_state(state: &str) -> Option<&'static str> {
    match state {
        "open" => Some("open"),
        "done" => Some("done"),
        "unjudged" => Some("unjudged"),
        _ => None,
    }
}

/// A box's key for a host's answers: where it is, and the state it is read in.
pub type Key = (usize, usize, &'static str);

#[derive(Clone, Debug)]
pub enum TaskLeaf {
    Open,
    Checked,
    TextMatching(Pat),
    Lift(std::rc::Rc<Lift>),
    /// A hand-written predicate, evaluated by the host (`host.rs`).
    Host(Rc<HostTest<Key>>),
}

impl Leaf<B> for TaskLeaf {
    fn description(&self) -> String {
        match self {
            TaskLeaf::Open => "are open".into(),
            TaskLeaf::Checked => "are checked".into(),
            TaskLeaf::TextMatching(p) => format!("have text matching {}", p.written()),
            TaskLeaf::Lift(l) => l.description(),
            TaskLeaf::Host(h) => h.description.clone(),
        }
    }
    fn judge(&self, c: &MdCorpus, e: &B) -> M {
        M::of(match self {
            TaskLeaf::Lift(l) => return l.judge(c, e.d, e.line),
            TaskLeaf::Host(h) => return h.judge_offered(&(e.d, e.i, e.state)),
            TaskLeaf::Open => e.state == "open",
            TaskLeaf::Checked => e.state == "done",
            TaskLeaf::TextMatching(p) => p.test(&e.text),
        })
    }
    fn sections(&self) -> Option<Vec<crate::corpus_rule::SectionDecl>> {
        match self {
            Self::Lift(l) => l.sections(),
            _ => None,
        }
    }
    fn globs(&self) -> Option<crate::corpus_rule::GlobTree> {
        if let Self::Host(h) = self {
            return h.globs.clone();
        }
        match self {
            Self::Lift(l) => l.globs(),
            _ => None,
        }
    }
    fn origin_label(&self) -> Option<String> {
        if let Self::Host(h) = self {
            return h.origin.clone();
        }
        match self {
            Self::Lift(l) => l.origin_label(),
            _ => None,
        }
    }
    fn lift(&self) -> Option<&crate::lift::Lift> {
        match self {
            Self::Lift(l) => Some(l),
            _ => None,
        }
    }
    /// Whether the host says it has `undecided` (finding 5665).
    fn host_undecided(&self) -> bool {
        matches!(self, TaskLeaf::Host(h) if h.undecided)
    }
}

#[derive(Clone, Debug)]
pub enum TaskCond {
    /// A hand-written condition whose `evaluate` is `() => []`, stood in for by its text.
    Empty(String),
    TextMatching(Pat),
    NotExist,
    /// A hand-written condition, evaluated by the host over the selection (`host.rs`).
    Host {
        id: u64,
        description: String,
    },
}

impl Cond for TaskCond {
    fn description(&self) -> String {
        match self {
            TaskCond::Empty(d) => d.clone(),
            TaskCond::TextMatching(p) => format!("have text matching {}", p.written()),
            TaskCond::NotExist => "not exist".into(),
            TaskCond::Host { description, .. } => description.clone(),
        }
    }
    fn not_exist(&self) -> bool {
        matches!(self, TaskCond::NotExist)
    }
}

/// `taskItems(corpus, { marks })` and its chain.
#[derive(Clone, Debug, Default)]
pub struct TaskRule {
    pub chain: Chain<TaskLeaf, TaskCond>,
    pub marks: Vec<(String, String)>,
}

fn list_lines(lines: &[u64]) -> String {
    let s: Vec<String> = lines.iter().map(u64::to_string).collect();
    match s.len() {
        0 => String::new(),
        1 => s[0].clone(),
        n => format!("{} and {}", s[..n - 1].join(", "), s[n - 1]),
    }
}

/// `unreadFindings(boxes, examinedNothing)`
fn unread_findings(
    c: &MdCorpus,
    boxes: &Boxes,
    reached: &[(usize, usize)],
    examined_nothing: bool,
) -> Vec<Found> {
    let why = if examined_nothing {
        " They are why this rule examined nothing."
    } else {
        ""
    };
    let mut out = Vec::new();
    let mut groups: Vec<((usize, String), Vec<u64>)> = Vec::new();
    for &(d, i) in reached {
        let b = &boxes.lists[d][i];
        if b.state == "malformed" {
            let gfm = b.mark == " " || b.mark == "x" || b.mark == "X";
            out.push(unread_finding(
                MALFORMED_BOX,
                &format!("{}:{}", c.docs[d].rel, b.line),
                &c.file(d),
                usize_of(b.line),
                &format!("this box reads like a box (mark `{}`), but GFM does not read it as one, so it is neither open nor done.{why}", b.mark),
                &format!(
                    "Write the mark you meant as `[{}]` followed by a space and the item's text{}. Write `[x]` only if the work is done. {NOT_A_BOX} A template's blank box (an issue or PR checklist) is given text, or left out of the rule's selection by its own predicates.",
                    b.mark,
                    if gfm { "" } else { ", and declare it if it is not GFM's" }
                ),
            ));
            continue;
        }
        let key = (d, b.mark.clone());
        match groups.iter_mut().find(|g| g.0 == key) {
            Some(g) => g.1.push(b.line),
            None => groups.push((key, vec![b.line])),
        }
    }
    for ((d, mark), lines) in groups {
        let one = lines.len() == 1;
        let count = if one {
            "1 box, line".to_string()
        } else {
            format!("{} boxes, lines", lines.len())
        };
        out.push(unread_finding(
            UNDECLARED_BOX_MARK,
            &format!("{} [{mark}]", c.docs[d].rel),
            &c.file(d),
            usize_of(lines[0]),
            &format!(
                "`[{mark}]` is not a box mark this rule was told about ({count} {}), so {} neither open nor done and no rule can judge {}.{why}",
                list_lines(&lines),
                if one { "it is" } else { "they are" },
                if one { "it" } else { "them" }
            ),
            &format!(
                "Declare the state it means in the rule's `marks`, passed to taskItems() or honestyAtClose(): {{ '{mark}': 'open' }} if the work is not finished (in a closed record an open box then needs a disposition), 'done' only if it is, or 'unjudged' only if it never blocks a close in any record: it then leaves every close rule for good, so never for unfinished work. Or rewrite each box as `[ ]`, or `[x]` if done. {NOT_A_BOX}"
            ),
        ));
    }
    out
}

/// A box as eess-md's `taskItems()` hands it to a predicate or condition (`ReadBox`: `checked` from
/// the state it is read in), with its document named: the view a host makes its element from.
pub fn view(c: &MdCorpus, boxes: &Boxes, e: &B) -> Value {
    let b = boxes.get(e);
    json!({
        "mark": b.mark, "state": e.state, "text": b.text,
        "checked": e.state == "done", "line": b.line, "doc": crate::queries::doc_json(c, e.d),
    })
}

/// Asks the host once per hand-written predicate, in order, about every read box it can be handed
/// (in its own state) that no earlier predicate leaves out (`host::reaches`), as the selection's
/// `partition` asks it. An unread box is never asked here: `inScope` reads it, as open, as done and
/// as unjudged, only in a rule's own round, after the selection's causes are keyed
/// (`unread_reached`), and `select()` never reads it (findings 5848, 5850): each predicate is
/// offered its views, to be asked when that round reaches them.
pub fn bind_hosts(
    preds: &[Pred<TaskLeaf>],
    c: &MdCorpus,
    boxes: &Boxes,
    host: Option<&Host>,
) -> Result<(), RunError> {
    let three_valued = preds.iter().any(Pred::can_be_undecided::<B>);
    for (k, p) in preds.iter().enumerate() {
        let Some(TaskLeaf::Host(h)) = p.leaf() else {
            continue;
        };
        let mut read = (Vec::new(), Vec::new());
        for (d, l) in boxes.lists.iter().enumerate() {
            for (i, b) in l.iter().enumerate() {
                if let Some(s) = read_state(&b.state) {
                    let e = boxes.element(d, i, s);
                    if crate::host::reaches(c, preds, k, &e) {
                        read.0.push((d, i, s));
                        read.1.push(view(c, boxes, &e));
                    }
                }
            }
        }
        {
            let _reading = crate::host::reading_of(three_valued);
            h.bind(host, read.0, &read.1)?;
        }
    }
    // A predicate is asked about a box it was not bound for when the rule reaches it: one of the
    // rule's own list about an unread box, in each state; one inside `and`/`or`/`not` about any.
    let mut all = std::collections::HashMap::new();
    let mut unread = std::collections::HashMap::new();
    for (d, l) in boxes.lists.iter().enumerate() {
        for (i, b) in l.iter().enumerate() {
            let states = match read_state(&b.state) {
                Some(s) => vec![s],
                None => vec!["open", "done", "unjudged"],
            };
            for s in states {
                let text = view(c, boxes, &boxes.element(d, i, s)).to_string();
                if read_state(&b.state).is_none() {
                    unread.insert((d, i, s), text.clone());
                }
                all.insert((d, i, s), text);
            }
        }
    }
    for p in preds {
        match p.leaf() {
            Some(TaskLeaf::Host(h)) => h.offer(unread.clone()),
            Some(_) => {}
            None => {
                for l in p.leaves() {
                    if let TaskLeaf::Host(h) = l {
                        h.offer(all.clone());
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn violations(rule: &TaskRule, c: &MdCorpus) -> Result<Receipt, RunError> {
    violations_with(rule, c, None)
}

/// [`violations`], with the host that evaluates the rule's hand-written functions.
pub fn violations_with(
    rule: &TaskRule,
    c: &MdCorpus,
    host: Option<&Host>,
) -> Result<Receipt, RunError> {
    violations_on(rule, c, &Boxes::of(c, &rule.marks), host)
}

/// `collectViolations`: the boxes the rule cannot read, wherever its predicates reach them (in
/// any of the three states), after the causes its predicates give for those they cannot decide;
/// with how many causes there are.
fn unread_reached(
    rule: &TaskRule,
    c: &MdCorpus,
    boxes: &Boxes,
    ctx: &Ctx,
    base: &Receipt,
) -> (Vec<Found>, usize) {
    let preds: Vec<&Pred<TaskLeaf>> = rule.chain.preds.iter().collect();
    // `inScope`'s `membership(predicates, 'all', copy)` (finding 5665).
    let _reading = crate::host::reading(crate::host::Reading::Spread { all: true });
    let mut reached: HashSet<(usize, usize)> = HashSet::new();
    let mut undecided = Vec::new();
    for state in ["open", "done", "unjudged"] {
        for (d, list) in boxes.lists.iter().enumerate() {
            for (i, b) in list.iter().enumerate() {
                if read_state(&b.state).is_some() {
                    continue;
                }
                let e = boxes.element(d, i, state);
                match fold(preds.iter().map(|p| p.judge(c, &e)), true) {
                    M::No | M::Throws | M::Pending => {}
                    M::Yes => {
                        reached.insert((d, i));
                    }
                    M::Unknown(u) => {
                        reached.insert((d, i));
                        undecided.extend(u);
                    }
                }
            }
        }
    }
    if reached.is_empty() {
        return (Vec::new(), 0);
    }
    let in_order: Vec<(usize, usize)> = boxes
        .lists
        .iter()
        .enumerate()
        .flat_map(|(d, l)| (0..l.len()).map(move |i| (d, i)))
        .filter(|x| reached.contains(x))
        .collect();
    let causes = undecided_findings(&undecided, ctx, &base.found);
    let n = causes.len();
    let mut out = causes;
    out.extend(unread_findings(c, boxes, &in_order, base.examined == 0));
    (out, n)
}

/// [`violations_with`] over the corpus's boxes read with the rule's marks, already read.
pub fn violations_on(
    rule: &TaskRule,
    c: &MdCorpus,
    boxes: &Boxes,
    host: Option<&Host>,
) -> Result<Receipt, RunError> {
    bind_hosts(&rule.chain.preds, c, boxes, host)?;
    let failed: std::cell::RefCell<Option<String>> = std::cell::RefCell::new(None);
    let mut elements: Vec<B> = Vec::new();
    for (d, l) in boxes.lists.iter().enumerate() {
        for (i, b) in l.iter().enumerate() {
            if let Some(s) = read_state(&b.state) {
                elements.push(boxes.element(d, i, s));
            }
        }
    }
    let locate = |e: &B| (e.d, usize_of(boxes.get(e).line));
    let evaluate = |cond: &TaskCond, els: &[B], ctx: &Ctx| -> Vec<Found> {
        if let TaskCond::Host { id, .. } = cond {
            let views: Vec<Value> = els.iter().map(|e| view(c, boxes, e)).collect();
            let answer = match host {
                Some(host) => host.evaluate(*id, &views, ctx),
                None => Err("a hand-written condition, and no host to evaluate it".into()),
            };
            return answer.unwrap_or_else(|e| {
                failed.replace(Some(e));
                Vec::new()
            });
        }
        els.iter()
            .filter_map(|e| {
                let b = boxes.get(e);
                let at = format!("{}:{}", c.docs[e.d].rel, b.line);
                match cond {
                    TaskCond::Empty(_) | TaskCond::Host { .. } => None,
                    TaskCond::NotExist => Some(md_violation(
                        ctx,
                        &at,
                        &c.file(e.d),
                        usize_of(b.line),
                        &format!("{at} should not exist"),
                        None,
                        None,
                    )),
                    TaskCond::TextMatching(p) => (!p.test(&b.text)).then(|| {
                        md_violation(
                            ctx,
                            &at,
                            &c.file(e.d),
                            usize_of(b.line),
                            &format!(
                                "the box's text does not match {}: \"{}\"",
                                p.written(),
                                b.text
                            ),
                            Some(&c.docs[e.d].text),
                            None,
                        )
                    }),
                }
            })
            .collect()
    };
    // `collectViolations`: the boxes the rule cannot read, wherever its predicates reach them.
    let unread_boxes = |ctx: &Ctx, base: &Receipt| unread_reached(rule, c, boxes, ctx, base);
    let run = Run {
        elements,
        noun: "task items",
        locate: &locate,
        visible: None,
        own_sections: Vec::new(),
        miss_reason: "this rule does not read it",
        extra: Some(&unread_boxes),
    };
    let receipt = corpus_rule::violations(&rule.chain, c, &run, &evaluate)?;
    match failed.into_inner() {
        Some(why) => Err(RunError::Unsupported(why)),
        None => Ok(receipt),
    }
}

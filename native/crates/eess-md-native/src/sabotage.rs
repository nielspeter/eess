//! `--sabotage <member>:<kind>`: the gates' own proof that they can fail, compiled into the shipped
//! binary. eess's non-vacuity rows `emitter/one-dead-check`, `emitter/ledger-dead-check`,
//! `corpus/record-mention/target-empty` and `corpus/frozen-scope` prove the JavaScript gates' wiring
//! by editing the scripts' text; a native gate has no text to edit, so it takes the same edits here:
//!
//! - `<member>:dead-member`: the member's receipt is replaced by one that examined nothing and found
//!   nothing (`collectResult([], { examined: 0 })`), while every other member stays as it ran;
//! - `record-mention-join:empty-join[=left|right]`: one side of the record-mention join is empty
//!   (`left`, the default: the linked mentions; `right`: the records);
//! - `frozen:widen-frozen=<glob>`: `<glob>` is appended to the corpus's `frozen` list;
//! - `roots:add-root=<glob>`: `<glob>` is put first in the corpus gate's `ROOTS`;
//! - `site-opts:resolve-directories`: the corpus gate's site profile resolves directories.
//!
//! The last two are eess's non-vacuity rows `corpus/unclassified-root` and
//! `corpus/site-resolves-directories` (eess bug 0675).
//!
//! `--sabotage list` prints every member with its kinds. The switch may be given more than once.
//! While any sabotage is on, a banner says so on stderr before anything else; a member the gate does
//! not have refuses the run (exit 2), and so does a sabotage the run never reached. Off (no switch),
//! nothing here is consulted beyond an empty check, and the gate's output is the gate's.
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    DeadMember,
    EmptyJoin(Side),
    WidenFrozen(String),
    AddRoot(String),
    ResolveDirectories,
}

impl Kind {
    fn parse(text: &str) -> Option<Kind> {
        match text {
            "dead-member" => Some(Kind::DeadMember),
            "empty-join" | "empty-join=left" => Some(Kind::EmptyJoin(Side::Left)),
            "empty-join=right" => Some(Kind::EmptyJoin(Side::Right)),
            "resolve-directories" => Some(Kind::ResolveDirectories),
            _ => {
                let glob = |prefix: &str| text.strip_prefix(prefix).filter(|g| !g.is_empty());
                glob("widen-frozen=")
                    .map(|g| Kind::WidenFrozen(g.to_string()))
                    .or_else(|| glob("add-root=").map(|g| Kind::AddRoot(g.to_string())))
            }
        }
    }
    /// The name a member's list of kinds uses.
    fn name(&self) -> &'static str {
        match self {
            Kind::DeadMember => "dead-member",
            Kind::EmptyJoin(_) => "empty-join",
            Kind::WidenFrozen(_) => "widen-frozen",
            Kind::AddRoot(_) => "add-root",
            Kind::ResolveDirectories => "resolve-directories",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub member: String,
    pub kind: Kind,
    pub spelled: String,
}

/// A gate's member and the kinds it takes (`dead-member`, `empty-join`, `widen-frozen`, `add-root`,
/// `resolve-directories`).
pub struct Member {
    pub name: String,
    pub kinds: &'static [&'static str],
}

pub const RECEIPT: &[&str] = &["dead-member"];

pub enum Request {
    Off,
    List,
    On(Vec<Item>),
}

/// Takes every `--sabotage <spec>` out of `args`. A spec that does not parse refuses (exit 2).
pub fn take(gate: &str, args: &mut Vec<String>) -> Request {
    let mut items = Vec::new();
    let mut list = false;
    let mut i = 0;
    while i < args.len() {
        if args[i] != "--sabotage" {
            i += 1;
            continue;
        }
        args.remove(i);
        if i >= args.len() {
            refuse(gate, "--sabotage needs <member>:<kind>, or `list`");
        }
        let spec = args.remove(i);
        if spec == "list" {
            list = true;
            continue;
        }
        let Some((member, kind)) = spec.split_once(':') else {
            refuse(gate, &format!("--sabotage {spec}: not <member>:<kind>"))
        };
        let Some(kind) = Kind::parse(kind) else {
            refuse(
                gate,
                &format!(
                    "--sabotage {spec}: no kind `{kind}` (dead-member, empty-join[=left|right], widen-frozen=<glob>, add-root=<glob>, resolve-directories)"
                ),
            )
        };
        items.push(Item {
            member: member.to_string(),
            kind,
            spelled: spec,
        });
    }
    if list {
        Request::List
    } else if items.is_empty() {
        Request::Off
    } else {
        Request::On(items)
    }
}

pub fn print_list(members: &[Member]) -> ! {
    let mut text = String::new();
    for m in members {
        text.push_str(&format!("{}\t{}\n", m.name, m.kinds.join(" ")));
    }
    use std::io::Write;
    // This function ends the process, so an error writing stdout ends it here, as `main` would.
    if let Err(e) = std::io::stdout().lock().write_all(text.as_bytes()) {
        eprintln!("eess-md-native: stdout: {e}");
        std::process::exit(i32::from(eess_kernel::fail::EXIT_CODE));
    }
    std::process::exit(0);
}

struct Plan {
    gate: String,
    items: Vec<Item>,
    applied: Mutex<Vec<bool>>,
}

static PLAN: OnceLock<Plan> = OnceLock::new();

fn refuse(gate: &str, why: &str) -> ! {
    eprintln!("eess-md-native {gate}: {why}");
    std::process::exit(2);
}

/// Turns the sabotage on: each item must name a member of `members` and a kind it takes. Prints
/// the banner first, so no sabotaged run is ever without it.
pub fn install(gate: &str, items: Vec<Item>, members: &[Member]) {
    let spelled: Vec<&str> = items.iter().map(|i| i.spelled.as_str()).collect();
    eprintln!(
        "eess-md-native {gate}: SABOTAGE ON ({}) — a non-vacuity probe: this run is not the gate's verdict",
        spelled.join(", ")
    );
    for item in &items {
        let Some(m) = members.iter().find(|m| m.name == item.member) else {
            refuse(
                gate,
                &format!(
                    "--sabotage {}: no member `{}` (see --sabotage list)",
                    item.spelled, item.member
                ),
            );
        };
        if !m.kinds.contains(&item.kind.name()) {
            refuse(
                gate,
                &format!(
                    "--sabotage {}: `{}` takes {}",
                    item.spelled,
                    m.name,
                    m.kinds.join(", ")
                ),
            );
        }
    }
    let applied = Mutex::new(vec![false; items.len()]);
    if PLAN
        .set(Plan {
            gate: gate.to_string(),
            items,
            applied,
        })
        .is_err()
    {
        refuse(gate, "--sabotage installed twice");
    }
}

pub fn active() -> bool {
    PLAN.get().is_some()
}

/// Whether `member` is sabotaged with `kind` (compared by its name); marks the item applied.
fn find(member: &str, matches: impl Fn(&Kind) -> bool) -> Option<Kind> {
    let plan = PLAN.get()?;
    let mut found = None;
    for (i, item) in plan.items.iter().enumerate() {
        if item.member == member && matches(&item.kind) {
            plan.applied
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)[i] = true;
            found = Some(item.kind.clone());
        }
    }
    found
}

/// `<member>:dead-member`
pub fn dead(member: &str) -> bool {
    find(member, |k| *k == Kind::DeadMember).is_some()
}

/// `<member>:empty-join[=side]`
pub fn empty_join(member: &str) -> Option<Side> {
    match find(member, |k| matches!(k, Kind::EmptyJoin(_)))? {
        Kind::EmptyJoin(side) => Some(side),
        _ => None,
    }
}

/// Every `<member>:widen-frozen=<glob>`, in the order given.
pub fn widen_frozen(member: &str) -> Vec<String> {
    globs_of(member, |k| match k {
        Kind::WidenFrozen(g) => Some(g),
        _ => None,
    })
}

/// Every `<member>:add-root=<glob>`, in the order given.
pub fn add_root(member: &str) -> Vec<String> {
    globs_of(member, |k| match k {
        Kind::AddRoot(g) => Some(g),
        _ => None,
    })
}

/// `<member>:resolve-directories`
pub fn resolve_directories(member: &str) -> bool {
    find(member, |k| *k == Kind::ResolveDirectories).is_some()
}

/// The glob of each of `member`'s items whose kind `glob` reads one from, in the order given; marks
/// each applied.
fn globs_of(member: &str, glob: impl Fn(&Kind) -> Option<&String>) -> Vec<String> {
    let Some(plan) = PLAN.get() else {
        return Vec::new();
    };
    let mut globs = Vec::new();
    for (i, item) in plan.items.iter().enumerate() {
        if let (true, Some(g)) = (item.member == member, glob(&item.kind)) {
            plan.applied
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)[i] = true;
            globs.push(g.clone());
        }
    }
    globs
}

/// Refuses the run (exit 2) if a sabotage was asked for and never reached: a probe that did not
/// happen must not read as one that did.
pub fn all_applied() {
    let Some(plan) = PLAN.get() else { return };
    let applied = plan
        .applied
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let missed: Vec<&str> = plan
        .items
        .iter()
        .zip(applied.iter())
        .filter(|(_, a)| !**a)
        .map(|(i, _)| i.spelled.as_str())
        .collect();
    if !missed.is_empty() {
        refuse(
            &plan.gate,
            &format!(
                "--sabotage {}: never applied in this run, so it proves nothing",
                missed.join(", ")
            ),
        );
    }
}

/// A member's receipt, or the dead one when it is sabotaged.
pub fn receipt_of<T: Default>(member: &str, real: T) -> T {
    if dead(member) { T::default() } else { real }
}

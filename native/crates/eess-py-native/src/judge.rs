//! An eess-py rule judged (spike 0695): the elements of its subject the filters select over the
//! project's facts, its conditions over them, and the receipt the kernel's terminal reads. Which
//! elements a rule selects is the kernel's three-valued membership (`eess_kernel::undecided`,
//! ADR-021): a file eess-py has no facts for is a subject no filter but a path's can judge.
use eess_kernel::collect_result::{CollectResult, Evidence, WhyNothing};
use eess_kernel::glob::Glob;
use eess_kernel::jsre::{JsRegex, why_refused};
use eess_kernel::missing::Declares;
use eess_kernel::notes::{Looked, Note};
use eess_kernel::recorded_rule::{Host, RuleStep, Stopped, receipt_answer, stopped_answer};
use eess_kernel::terminal;
use eess_kernel::undecided::{
    Door, Membership, Op, Predicate, RuleOf, Undecided, advised, membership, partition,
    refuse_undecided, undecided_violations,
};
use eess_kernel::vacuity::{configuration_finding, dead_exclusion_violation};
use eess_kernel::violation::{Violation, written_keys};
use eess_kernel::words::Words;
use serde_json::{Value, json};
use std::cell::{OnceCell, RefCell};
use std::collections::BTreeSet;
use std::collections::btree_map::{BTreeMap, Entry};
use std::sync::Arc;

use crate::PyVersion;
use crate::author::{About, Answers, Asked as Of, Said, Written};
use crate::comments;
use crate::cycles::Cycles;
use crate::defined::{self, Unchecked, Wanted};
use crate::disk::Reading;
use crate::facts::{Call, Comment, CommentKind, Def, DefKind, Facts, Handler, Reference, Variable};
use crate::globs::{self, DeadGlob};
use crate::handlers::{self, Broad};
use crate::heritage::{Break, Extends, Heritage};
use crate::hints;
use crate::imports::{self, Condition, Declared, Fault};
use crate::missing;
use crate::modules::{Memo, Modules};
use crate::names::{Asked, Asks, Meant, Names, OfItsOwn, Read as NameRead};
use crate::plan::{ENUMERATIONS, Kind, NOT_EXIST, PyArgs, PyRule, PyStep, read};
use crate::project::{self, Project, ProjectCall, PyFile, Read};
use crate::request::Run;
use crate::resolve::{Environment, Resolver, Root};
use crate::variables::{self, Hinted, NoneAsked};
use crate::words::{cause, on_one_line, or_else, or_listed};
use eess_kernel::bounded::BoundedMap;

mod kept_nothing;
mod rests;

use kept_nothing::is_subject;

/// What a rule collected, and what the verdict on it rests on (`rests`).
type Collected = (CollectResult, Vec<Note>);

/// One thing a rule's filters and conditions read: an element of its subject, or a file with no
/// facts, which holds an unknown number of them.
#[derive(Clone, Copy)]
struct Element<'p> {
    /// Which of the subject's elements over the project it is ([`PyRule::elements`]), the same in each
    /// run that judges its file.
    nth: usize,
    file: &'p PyFile,
    /// The file's place among the project's files.
    place: usize,
    what: What<'p>,
}

#[derive(Clone, Copy)]
enum What<'p> {
    /// A file eess-py has no facts for.
    Unread,
    /// The file itself, as a module.
    Module(&'p Facts),
    Function(&'p Def, &'p Facts),
    /// A `class` statement, wherever it stands, with its place among the file's definitions.
    Class(&'p Def, usize),
    Variable(&'p Variable, &'p Facts),
    Call(&'p Call),
    Reference(&'p Reference),
    Handler(&'p Handler, &'p Facts),
    Comment(&'p Comment),
}

impl<'p> Element<'p> {
    /// What a function of the rule's author is asked about, where the element has a record: a file with no facts has none.
    fn about(&self) -> Option<About<'p>> {
        let what = match self.what {
            What::Function(def, _) => Of::Function(def),
            What::Call(call) => Of::Call(call),
            _ => return None,
        };
        let (nth, file) = (self.nth, self.file);
        Some(About { nth, file, what })
    }
}

/// A file with no facts cannot be judged, whatever the rule asks of what it holds.
struct Readable<'r>(&'r Words);

impl<'p> Predicate<Element<'p>> for Readable<'_> {
    fn test(&self, element: &Element<'p>) -> bool {
        !matches!(element.what, What::Unread)
    }

    fn undecided(&self, element: &Element<'p>) -> Vec<Undecided> {
        let file = element.file;
        let Some(why) = file.not_read(self.0) else {
            return Vec::new();
        };
        let at = (file.named(), line_of(file.read.line()));
        vec![cause(at, file.file.clone(), &why)]
    }
}

/// A filter that reads what an element is: whether it holds, of a subject's element. A file with no
/// facts holds whatever it holds ([`Readable`] says so).
struct Is(fn(&What<'_>) -> bool);

impl<'p> Predicate<Element<'p>> for Is {
    fn test(&self, element: &Element<'p>) -> bool {
        matches!(element.what, What::Unread) || (self.0)(&element.what)
    }

    fn undecided(&self, _: &Element<'p>) -> Vec<Undecided> {
        Vec::new()
    }
}

/// `haveNameMatching()`: the pattern is found in the class's own name, whatever holds the class (`Meta` of `Order.Meta`), as
/// eess-ts's and eess-mermaid's is. A file with no facts holds whatever it holds ([`Readable`] says so).
struct NameMatches(JsRegex);

impl<'p> Predicate<Element<'p>> for NameMatches {
    fn test(&self, element: &Element<'p>) -> bool {
        match element.what {
            What::Unread => true,
            What::Class(def, _) => self.0.is_match(&def.name),
            _ => false,
        }
    }

    fn undecided(&self, _: &Element<'p>) -> Vec<Undecided> {
        Vec::new()
    }
}

fn is_public(what: &What<'_>) -> bool {
    match what {
        What::Function(def, _) => hints::is_public(&def.qualname),
        What::Variable(variable, _) => hints::is_public(&variable.qualname),
        _ => false,
    }
}

fn is_method(what: &What<'_>) -> bool {
    matches!(what, What::Function(def, _) if def.in_class)
}

fn is_async(what: &What<'_>) -> bool {
    matches!(what, What::Function(def, _) if matches!(def.kind, DefKind::Function { is_async: true, .. }))
}

fn is_class_field(what: &What<'_>) -> bool {
    matches!(what, What::Variable(variable, _) if variable.in_class)
}

fn is_a_type_ignore(what: &What<'_>) -> bool {
    matches!(what, What::Comment(comment) if comment.kind == CommentKind::TypeIgnore)
}

/// `catchBroadly()`: the handler catches every ordinary exception. One that may, by a name that is not known to be another's, is
/// undecided, but where the rule passes it either way: one that is not silent, of a rule that asks no more, is judged, and
/// counts as examined.
struct CatchesBroadly<'r, 'p> {
    broad: Broad<'r, 'p>,
    modules: &'r Modules<'p>,
    only_if_silent: bool,
}

impl CatchesBroadly<'_, '_> {
    /// Whether the rule passes `handler` whatever it catches.
    fn passes_it(&self, handler: &Handler) -> bool {
        self.only_if_silent && !handlers::is_silent(handler)
    }
}

impl<'p> Predicate<Element<'p>> for CatchesBroadly<'_, '_> {
    fn test(&self, element: &Element<'p>) -> bool {
        let What::Handler(handler, facts) = element.what else {
            return true;
        };
        let file = &element.file.absolute;
        match self.broad.judge(handler, facts, file) {
            Names::Yes(_) => true,
            Names::No => false,
            Names::Open(_) => self.passes_it(handler),
        }
    }

    fn undecided(&self, element: &Element<'p>) -> Vec<Undecided> {
        let What::Handler(handler, facts) = element.what else {
            return Vec::new();
        };
        let file = &element.file.absolute;
        let Names::Open(why) = self.broad.judge(handler, facts, file) else {
            return Vec::new();
        };
        if self.passes_it(handler) {
            return Vec::new();
        }
        let why = if self.only_if_silent {
            or_else(
                &why,
                "log the exception or raise it again, for then what it catches does not matter",
            )
        } else {
            why
        };
        let (name, line) = named(element, self.modules);
        vec![cause(
            (element.file.named(), line_of(line)),
            name,
            &format!(
                "whether `{}` catches broadly is not known: {why}",
                handlers::shown(handler)
            ),
        )]
    }
}

/// The filters that ask for names: `haveDecorator(...names)` of a function, `call(...names)` of a call. One that may be one of
/// `names` leaves its element undecided.
struct ByName<'r, 'p> {
    names: &'r [String],
    asked: Asked,
    modules: &'r Modules<'p>,
}

impl ByName<'_, '_> {
    fn judge(&self, element: &Element<'_>) -> Names {
        match element.what {
            What::Function(def, facts) => self.decorated(def, facts, element.file),
            What::Call(call) => self.called(call, element.file),
            _ => Names::Yes(String::new()),
        }
    }

    /// Whether some decorator of the function is one of the names, as the scopes and the imports name it. One that may be, and
    /// one that names nothing (`@decorators[0]`), leaves it open, where no other decorator decides it.
    fn decorated(&self, def: &Def, facts: &Facts, file: &PyFile) -> Names {
        let mut open = None;
        for (name, written) in def.decorator_names.iter().zip(&def.decorators) {
            let read = name
                .as_ref()
                .and_then(|name| hints::reference_at(facts, name));
            let answer = match read {
                Some(read) => {
                    let own = OfItsOwn::AsWritten;
                    let meant = Meant::of(read.into(), &file.absolute, own, self.modules);
                    meant.map_or(Names::No, |meant| meant.is_one_of(&self.asked))
                }
                None => Names::Open(format!("`@{written}` is no name")),
            };
            match answer {
                Names::Yes(name) => return Names::Yes(name),
                Names::No => {}
                Names::Open(why) => open = open.or(Some(why)),
            }
        }
        // What was not asked all of what is asked for is not known (ADR-016).
        self.asked.ran_out().or(open).map_or(Names::No, Names::Open)
    }

    /// Whether the call is of one of the names, as `notCall` reads what a call names. A callee that is no dotted name (`f()()`,
    /// `names[0]()`) is of nothing a rule can ask for by name: the filter drops the call, as `notCall` passes it.
    fn called(&self, call: &Call, file: &PyFile) -> Names {
        let Some(callee) = NameRead::of_call(call) else {
            return Names::No;
        };
        let answer = named_among(callee, file, &self.asked, self.modules);
        self.asked.unless_it_ran_out(answer)
    }
}

impl<'p> Predicate<Element<'p>> for ByName<'_, '_> {
    fn test(&self, element: &Element<'p>) -> bool {
        matches!(self.judge(element), Names::Yes(_))
    }

    fn undecided(&self, element: &Element<'p>) -> Vec<Undecided> {
        let Names::Open(why) = self.judge(element) else {
            return Vec::new();
        };
        let ((name, line), asked) = (named(element, self.modules), listed(self.names));
        let whether = match element.what {
            What::Call(call) => format!("`{}` calls", as_called(call)),
            _ => format!("a decorator of `{name}` is"),
        };
        let said = format!("whether {whether} {asked} is not known: {why}");
        vec![cause((element.file.named(), line_of(line)), name, &said)]
    }
}

/// `extend(...names)`: the class extends one of `names`, by the bases that the `class` statements write, at any depth.
struct Extending<'r, 'p> {
    names: &'r [String],
    heritage: Heritage<'p>,
    words: &'r Words,
    needed: &'r Needed,
    /// Whether the rule asserts it of the classes it selects, and does not select them by it.
    asserts: bool,
}

impl Extending<'_, '_> {
    fn judge(&self, at: usize, file: &PyFile) -> Extends {
        match self.heritage.of(&file.absolute, at) {
            // What was not asked all of what is asked for is not known (ADR-016).
            Extends::No if self.heritage.ran_out().is_some() => Extends::NotKnown,
            known => known,
        }
    }

    /// The cause that `broken` is: one, whichever class asks.
    fn said(&self, broken: Break) -> Undecided {
        let Break {
            at,
            is_there,
            why,
            name_it,
        } = broken;
        let (path, line, element) = at;
        let asked = or_listed(&self.names.iter().map(String::as_str).collect::<Vec<_>>());
        let said = format!("whether a class extends {asked} is not known: {why}");
        // A condition that named the unread base too would pass the classes under it, whatever they extend.
        let name_it = name_it.filter(|_| !self.asserts);
        let said = name_it.map_or(said.clone(), |name| {
            let name_it = format!("name `{name}` too, and each class under it is selected");
            or_else(&said, &name_it)
        });
        let leave_out = self.words.step("doNotResideIn");
        let said = or_else(
            &said,
            &format!("leave the classes that wait on it out with `{leave_out}(…)`"),
        );
        let said = cause((project::named(&path), line_of(line)), element, &said);
        if !is_there {
            self.needed.borrow_mut().insert(said.message.clone());
        }
        said
    }
}

impl<'p> Predicate<Element<'p>> for Extending<'_, '_> {
    fn test(&self, element: &Element<'p>) -> bool {
        match element.what {
            What::Unread => true,
            What::Class(_, at) => self.judge(at, element.file) == Extends::Yes,
            _ => false,
        }
    }

    fn undecided(&self, element: &Element<'p>) -> Vec<Undecided> {
        let What::Class(def, at) = element.what else {
            return Vec::new();
        };
        if self.judge(at, element.file) != Extends::NotKnown {
            return Vec::new();
        }
        let breaks = self.heritage.breaks(&element.file.absolute, at);
        let breaks = breaks.into_iter().map(|broken| self.said(broken));
        let mut causes: Vec<Undecided> = breaks.collect();
        if causes.is_empty() {
            let why = self.heritage.ran_out();
            let why = why.unwrap_or_else(|| "its bases may be more than one thing".to_owned());
            causes.push(self.said(Break {
                at: (
                    element.file.absolute.clone(),
                    def.line,
                    def.qualname.clone(),
                ),
                is_there: false,
                why,
                name_it: None,
            }));
        }
        causes
    }
}

/// Whether `read`, in `file`, names one of `asked`, by the name it has in the module it is of.
fn named_among(read: NameRead<'_>, file: &PyFile, asked: &Asked, modules: &Modules<'_>) -> Names {
    Meant::of(read, &file.absolute, OfItsOwn::ByItsModule, modules)
        .map_or(Names::No, |meant| meant.is_one_of(asked))
}

/// A call as it is written: `f()`, or `@f` where a decorator that is a name alone is called.
fn as_called(call: &Call) -> String {
    if call.decorator {
        format!("@{}", called(call))
    } else {
        format!("{}()", called(call))
    }
}

/// `satisfy(predicate)`: what the rule's author wrote, by what it said when it was asked ([`PyRule::ask_predicates`]).
struct ByHand<'r, 'p> {
    written: &'r Written,
    answers: &'r Answers,
    modules: &'r Modules<'p>,
}

impl<'p> Predicate<Element<'p>> for ByHand<'_, '_> {
    /// Of a file with no facts, whatever it holds ([`Readable`] says so).
    fn test(&self, element: &Element<'p>) -> bool {
        matches!(element.what, What::Unread)
            || said_of(self.written, element, self.answers) == Some(&Said::Yes)
    }

    fn undecided(&self, element: &Element<'p>) -> Vec<Undecided> {
        if matches!(element.what, What::Unread) {
            return Vec::new();
        }
        match said_of(self.written, element, self.answers) {
            Some(Said::Yes | Said::No) => Vec::new(),
            Some(Said::Unknown(causes)) => at_it(causes, element, self.modules),
            None => vec![not_asked(self.written, element, self.modules)],
        }
    }
}

/// What `written` said of `element`; nothing where it was not asked, and so of one that has no record to be asked by.
fn said_of<'a>(written: &Written, element: &Element<'_>, answers: &'a Answers) -> Option<&'a Said> {
    answers.of(written, element.nth)
}

/// What an author's function cannot judge of `element`, in its own words, where a finding of `element` stands and by its name: the
/// engine knows which it asked about, and the record of a call says no name that a host could give it (plan 1069).
fn at_it(causes: &[Undecided], element: &Element<'_>, modules: &Modules<'_>) -> Vec<Undecided> {
    let (name, line) = named(element, modules);
    let at = |said: &Undecided| Undecided {
        file: element.file.named(),
        line: line_of(line),
        element: name.clone(),
        ..said.clone()
    };
    causes.iter().map(at).collect()
}

/// The cause of an element that `written` was never asked about: one that another filter leaves out, whose cause is said nowhere,
/// for a `no` decides it; or one with no record ([`Element::about`]), which no subject that `satisfy()` is read on has.
fn not_asked(written: &Written, element: &Element<'_>, modules: &Modules<'_>) -> Undecided {
    let (name, line) = named(element, modules);
    let said = format!("\"{}\" was not asked about `{name}`", written.description);
    cause((element.file.named(), line_of(line)), name, &said)
}

fn listed(names: &[String]) -> String {
    let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    quoted.join(" or ")
}

/// `resideIn` and `doNotResideIn`: the file's path from the project's root.
struct Path {
    glob: Glob,
    inside: bool,
}

impl Path {
    /// `step` as a filter of paths, where it is one.
    fn of(step: &PyStep) -> Result<Option<Self>, String> {
        let ("resideIn" | "doNotResideIn", PyArgs::Glob(glob)) = (step.name, &step.args) else {
            return Ok(None);
        };
        Ok(Some(Self {
            glob: Glob::negatable(glob, false)?,
            inside: step.name == "resideIn",
        }))
    }

    fn admits(&self, file: &PyFile) -> bool {
        self.glob.is_match(&file.path) == self.inside
    }
}

impl<'p> Predicate<Element<'p>> for Path {
    fn test(&self, element: &Element<'p>) -> bool {
        self.admits(element.file)
    }

    fn undecided(&self, _: &Element<'p>) -> Vec<Undecided> {
        Vec::new()
    }
}

fn counted(n: usize) -> Result<i64, String> {
    i64::try_from(n).map_err(|error| error.to_string())
}

/// What a call calls, as a finding writes it.
fn called(call: &Call) -> String {
    on_one_line(&call.callee, call.parts.as_deref().unwrap_or_default())
}

/// What a finding names an element by, and its line.
fn named(element: &Element<'_>, modules: &Modules<'_>) -> (String, usize) {
    match element.what {
        What::Function(def, _) | What::Class(def, _) => (def.qualname.clone(), def.first_line),
        What::Variable(variable, _) => (variable.qualname.clone(), variable.line),
        What::Call(call) => (called(call), call.line),
        What::Reference(read) => (on_one_line(&read.name, &read.parts), read.line),
        What::Comment(comment) => (comment.text.clone(), comment.line),
        What::Handler(handler, _) => {
            let within = handler.within.as_ref();
            (modules.held_in(within, element.file), handler.line)
        }
        What::Module(_) | What::Unread => (modules.held_in(None, element.file), 1),
    }
}

/// An element as a finding of `notExist` writes it: what a reader finds on its line, where its name is that of what holds it
/// (a handler's function, a comment's text).
fn shown(element: &Element<'_>, modules: &Modules<'_>) -> String {
    match element.what {
        What::Call(call) => as_called(call),
        What::Handler(handler, _) => handlers::shown(handler),
        _ => named(element, modules).0,
    }
}

/// What a run's filters select of the files it judges, and the subjects they cannot judge. It judges the files it owns, and
/// those of another run that it collects too.
struct Picked<'p> {
    selected: Vec<Element<'p>>,
    undecided: Vec<Undecided>,
    waiting: Waiting,
}

/// The message of each cause that no statement of the project's is, so that it is said at the first class that needs it: which that
/// is, the rule's other filters say too.
type Needed = RefCell<BTreeSet<String>>;

/// The classes that wait on each cause: a cause by its file, its line and its message, or by its message alone where it is said at
/// the first class that needs it.
type Waiting = BTreeMap<(String, u32, String), Waits>;

/// The first class that waits, by its place among the subject's, with where the cause is said for it and what to do about it; and
/// each that does, by the name that finds it.
struct Waits {
    first: (usize, (String, u32, String), Option<String>),
    each: BTreeMap<usize, String>,
}

/// What `cause` is told by among those that wait, and what by where it is said at whichever class needs it first.
fn told_as(cause: &Undecided) -> [(String, u32, String); 2] {
    let message = &cause.message;
    [
        (cause.file.clone(), cause.line, message.clone()),
        (String::new(), 0, message.clone()),
    ]
}

/// Counts `element` among those that wait on each of `causes`.
fn wait_on(
    waiting: &mut Waiting,
    causes: &[Undecided],
    element: &Element<'_>,
    (needed, modules): (&Needed, &Modules<'_>),
) {
    for cause in causes {
        let [here, anywhere] = told_as(cause);
        let is_needed = needed.borrow().contains(&cause.message);
        let told = if is_needed { anywhere } else { here };
        let waits = waiting.entry(told).or_insert_with(|| {
            let place = (cause.file.clone(), cause.line, cause.element.clone());
            Waits {
                first: (element.nth, place, cause.advice.clone()),
                each: BTreeMap::new(),
            }
        });
        let (name, _) = named(element, modules);
        let module = modules.name_of(&element.file.absolute);
        let full = module.map_or(name.clone(), |module| format!("{module}.{name}"));
        waits.each.insert(element.nth, full);
    }
}

/// Takes the classes that wait in another run into those of the runs before it.
fn wait_too(waiting: &mut Waiting, on: Waiting) {
    for (cause, waits) in on {
        match waiting.entry(cause) {
            Entry::Vacant(entry) => {
                entry.insert(waits);
            }
            Entry::Occupied(mut entry) => {
                let known = entry.get_mut();
                known.each.extend(waits.each);
                known.first = waits.first.min(known.first.clone());
            }
        }
    }
}

/// One break is one finding, which says how many wait on it, and names two of them (plan 1235, decision 6).
fn say_who_waits(undecided: &mut [Undecided], waiting: &Waiting) {
    for cause in undecided {
        let waits = told_as(cause)
            .into_iter()
            .find_map(|told| waiting.get(&told));
        if let Some(waits) = waits {
            (cause.file, cause.line, cause.element) = waits.first.1.clone();
            cause.advice.clone_from(&waits.first.2);
            let named = waits.each.values().take(2);
            let named = named.map(|name| format!("`{name}`"));
            let named = named.collect::<Vec<_>>().join(" and ");
            let wait = match waits.each.len() {
                1 => format!("1 class waits on it: {named}"),
                2 => format!("2 classes wait on it: {named}"),
                many => format!("{many} classes wait on it, among them {named}"),
            };
            cause.message = format!("{} ({wait})", cause.message);
        }
    }
}

/// The name that `step` asks for, where it is one: which of several is met, nothing says.
fn the_one_name(step: &PyStep) -> Option<&String> {
    match &step.args {
        PyArgs::Names(names) if names.len() == 1 => names.first(),
        _ => None,
    }
}

/// What a rule says of an element, or of itself: what is wrong, and what it cannot judge.
#[derive(Default)]
struct Judged {
    violations: Vec<Violation>,
    causes: Vec<Undecided>,
    /// The classes that wait on each of the causes that are of several.
    waiting: Waiting,
    /// What no source says of the names it asks for, and the variables it asked for no hint (`rests`): each once, however
    /// many conditions and runs ask.
    not_checked: Vec<Unchecked>,
    none_asked: NoneAsked,
    /// The names it asks for that it found used.
    used: BTreeSet<String>,
    /// What its import conditions met of the names the rule declares missing.
    declared: Declared,
}

/// A line as a finding holds it.
fn line_of(line: usize) -> u32 {
    u32::try_from(line).unwrap_or(u32::MAX)
}

/// The keys of a condition's finding, in order.
const FOUND: [&str; 10] = [
    "rule",
    "ruleId?",
    "element",
    "file",
    "line",
    "message",
    "because?",
    "suggestion?",
    "docs?",
    "codeFrame?",
];

impl PyRule {
    /// The rule's filters as predicates, in the order written: a filter after `.should()` narrows
    /// the selection too, as `recordPredicate` does. Those its author wrote are among them by what they said, `answers`; without
    /// it, the engine's own alone.
    fn predicates<'s, 'p>(
        &'s self,
        modules: &'s Modules<'_>,
        answers: Option<&'s Answers>,
        needed: &'s Needed,
    ) -> Result<Vec<Box<dyn Predicate<Element<'p>> + 's>>, String> {
        let mut predicates: Vec<Box<dyn Predicate<Element<'p>> + 's>> =
            vec![Box::new(Readable(&self.words))];
        for step in self.of_kind(Kind::Filter) {
            if let Some(path) = Path::of(step)? {
                predicates.push(Box::new(path));
                continue;
            }
            predicates.push(match (step.name, &step.args) {
                (_, PyArgs::Written(written)) => match answers {
                    Some(answers) => Box::new(ByHand {
                        written,
                        answers,
                        modules,
                    }),
                    None => continue,
                },
                ("arePublic", _) => Box::new(Is(is_public)),
                ("areMethods", _) => Box::new(Is(is_method)),
                ("areAsync", _) => Box::new(Is(is_async)),
                ("areClassFields", _) => Box::new(Is(is_class_field)),
                ("areTypeIgnores", _) => Box::new(Is(is_a_type_ignore)),
                ("haveNameMatching", PyArgs::Pattern { source, flags }) => {
                    Box::new(NameMatches(JsRegex::new(source, flags)?))
                }
                ("catchBroadly", _) => Box::new(CatchesBroadly {
                    broad: Broad::new(modules),
                    modules,
                    only_if_silent: self.asks_only_of_the_silent(),
                }),
                ("extend", PyArgs::Names(names)) => {
                    Box::new(self.extending(names, false, modules, needed)?)
                }
                ("haveDecorator" | "call", PyArgs::Names(names)) => Box::new(ByName {
                    names,
                    asked: Asked::of(names, self.missing(), Asks::It, modules).of_the_lacked_too(),
                    modules,
                }),
                (name, _) => return Err(format!("{name}() is judged by no filter")),
            });
        }
        Ok(predicates)
    }

    /// `extend(...names)`, by which the rule selects classes, or which it `asserts` of those it selects.
    fn extending<'s, 'm>(
        &'s self,
        names: &'s [String],
        asserts: bool,
        modules: &'s Modules<'m>,
        needed: &'s Needed,
    ) -> Result<Extending<'s, 's>, String> {
        let heritage = Heritage::new(names, self.missing(), modules);
        if heritage.asks_for_every_class() {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            return Err(format!(
                "{} asks for `object`, which every class extends, so it {}: name the class that is meant, or take the step out",
                self.words.called("extend", &names),
                if asserts {
                    "finds none"
                } else {
                    "leaves none out"
                }
            ));
        }
        Ok(Extending {
            names,
            heritage,
            words: &self.words,
            needed,
            asserts,
        })
    }

    /// The subject's elements over `project`, in the walk's order and each file's source order: a
    /// file with no facts as one element of its own.
    fn elements<'p>(&self, project: &'p Project) -> Result<Vec<Element<'p>>, String> {
        let mut elements = Vec::new();
        for (place, file) in project.files.iter().enumerate() {
            let mut add = |what| {
                let nth = elements.len();
                elements.push(Element {
                    nth,
                    file,
                    place,
                    what,
                });
            };
            match (&file.read, self.subject) {
                (Read::Syntax { .. } | Read::Declined(_), _) => add(What::Unread),
                (Read::Facts(facts), "functions") => facts
                    .defs
                    .iter()
                    .filter(|def| matches!(def.kind, DefKind::Function { .. }))
                    .for_each(|def| add(What::Function(def, facts))),
                (Read::Facts(facts), "classes") => facts
                    .defs
                    .iter()
                    .enumerate()
                    .filter(|(_, def)| matches!(def.kind, DefKind::Class { .. }))
                    .for_each(|(at, def)| add(What::Class(def, at))),
                (Read::Facts(facts), "variables") => {
                    let variables = facts.variables.iter();
                    variables.for_each(|variable| add(What::Variable(variable, facts)));
                }
                (Read::Facts(facts), "modules") => add(What::Module(facts)),
                (Read::Facts(facts), "calls") => {
                    facts.calls.iter().for_each(|call| add(What::Call(call)));
                }
                (Read::Facts(facts), "references") => {
                    let reads = facts.references.iter();
                    reads.for_each(|read| add(What::Reference(read)));
                }
                (Read::Facts(facts), "exceptHandlers") => {
                    let handlers = facts.handlers.iter();
                    handlers.for_each(|handler| add(What::Handler(handler, facts)));
                }
                (Read::Facts(facts), "comments") => {
                    // Which of them a rule means, it says (`plan::which_comments`).
                    let comments = facts.comments.iter();
                    comments.for_each(|comment| add(What::Comment(comment)));
                }
                // Never read as another subject's.
                (Read::Facts(_), other) => return Err(format!("{other}() has no elements")),
            }
        }
        Ok(elements)
    }

    /// A condition's finding about `element`.
    fn found<'f>(
        &self,
        name: &str,
        file: &PyFile,
        line: usize,
        message: String,
        fix: impl Into<Option<&'f str>>,
    ) -> Violation {
        let mut violation = Violation {
            rule: self.description(),
            rule_id: self.steps.id.clone(),
            element: name.to_owned(),
            file: file.named(),
            line: line_of(line),
            message,
            because: self.steps.because.clone(),
            suggestion: self
                .steps
                .suggestion
                .clone()
                .or_else(|| fix.into().map(str::to_owned)),
            docs: self.steps.docs.clone(),
            code_frame: file.code_frame(line_of(line)),
            ..Violation::default()
        };
        violation.keys = Some(written_keys(&FOUND, &violation));
        violation
    }

    /// What `condition` says of each of `selected`.
    fn evaluate(
        &self,
        condition: &PyStep,
        selected: &[Element<'_>],
        modules: &Modules<'_>,
    ) -> Result<Judged, String> {
        if let Some(judged) = self.evaluate_classes(condition, selected, modules)? {
            return Ok(judged);
        }
        let mut judged = Judged::default();
        let missing = self.missing().collect();
        let only = match condition.name {
            "onlyImport" => Some(true),
            "notImport" => Some(false),
            _ => None,
        };
        // Its targets are read once, whatever it judges.
        let cycles = (condition.name == "beFreeOfCycles").then(|| {
            let deferred = condition.option("ignoring") == Some("deferred-imports");
            let mend = "Break the cycle: move what its modules share to a module that imports none of them";
            let fix = if deferred {
                format!("{mend}, or import it inside the function that uses it.")
            } else {
                let ignoring = self.words.with_option(condition.name, "ignoring", "deferred-imports");
                format!("{mend}. An import moved into a function still counts, but for a rule that asks `{ignoring}`.")
            };
            (Cycles::new(modules, deferred, &self.words), fix)
        });
        let named = match (condition.name, &condition.args) {
            ("notCall", PyArgs::Names(names)) => Some((names, Asks::It)),
            ("notRead", PyArgs::Names(names)) => Some((names, Asks::WhatItHolds)),
            _ => None,
        };
        let named = named.map(|(names, asks)| {
            Asked::of(names, self.missing(), asks, modules).of_the_lacked_too()
        });
        if let Some(asked) = &named {
            for element in selected {
                self.evaluate_names(asked, element, modules, &mut judged);
            }
            // Running out is one cause for the rule, never a pass (ADR-016).
            self.ran_out(asked.ran_out().into_iter(), &mut judged);
            self.ran_out(modules.imports_by_name_ran_out(), &mut judged);
            return Ok(judged);
        }
        let imports = match (&condition.args, only) {
            (PyArgs::Targets(targets), Some(only)) => {
                Some(Condition::new(only, targets, &missing, modules)?)
            }
            _ => None,
        };
        let hinted = (self.subject == "variables")
            .then(|| Hinted::new(modules, condition.names(ENUMERATIONS)));
        for element in selected {
            if let (What::Module(_), Some((cycles, fix))) = (element.what, &cycles) {
                for said in cycles.judge(element.file) {
                    let (at, line) = (&said.at, said.line);
                    if said.cause {
                        judged.causes.push(cause(
                            (at.named(), line_of(line)),
                            at.element.clone(),
                            &said.message,
                        ));
                    } else {
                        let found =
                            self.found(&at.element, element.file, line, said.message, fix.as_str());
                        judged.violations.push(found);
                    }
                }
                continue;
            }
            match (element.what, &imports) {
                (What::Module(facts), Some(imports)) => {
                    self.evaluate_imports(
                        condition,
                        element,
                        imports.judge(&element.file.absolute, facts),
                        modules,
                        &mut judged,
                    );
                }
                _ => {
                    let found =
                        self.evaluate_alone(condition, element, hinted.as_ref(), modules)?;
                    judged.violations.extend(found);
                }
            }
        }
        if let Some(imports) = &imports {
            judged.declared = imports.declared();
        }
        let ran_out = hinted.iter().flat_map(Hinted::ran_out);
        self.ran_out(
            ran_out.chain(modules.imports_by_name_ran_out()),
            &mut judged,
        );
        judged.none_asked = hinted.map(Hinted::none_asked).unwrap_or_default();
        Ok(judged)
    }

    /// What a condition that only classes have says of each of `selected`; nothing for any other condition.
    fn evaluate_classes(
        &self,
        condition: &PyStep,
        selected: &[Element<'_>],
        modules: &Modules<'_>,
    ) -> Result<Option<Judged>, String> {
        let classes = selected.iter().filter_map(|element| match element.what {
            What::Class(def, at) => Some((element, def, at)),
            _ => None,
        });
        let mut judged = Judged::default();
        match (condition.name, &condition.args) {
            ("haveNameMatching", PyArgs::Pattern { source, flags }) => {
                let pattern = JsRegex::new(source, flags)?;
                for (element, def, _) in classes.filter(|(_, def, _)| !pattern.is_match(&def.name))
                {
                    let shown = self.words.pattern(source, flags);
                    let message =
                        format!("`{}` does not have a name matching `{shown}`", def.qualname);
                    let fix = "Rename the class, or change the pattern where the name is right.";
                    judged
                        .violations
                        .push(self.found_of(element, message, fix, modules));
                }
            }
            ("extend", PyArgs::Names(names)) => {
                let needed = Needed::default();
                let heirs = self.extending(names, true, modules, &needed)?;
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                let asked = or_listed(&names);
                for (element, def, at) in classes {
                    match heirs.judge(at, element.file) {
                        Extends::Yes => judged.used.extend(the_one_name(condition).cloned()),
                        Extends::No => {
                            let message = format!("`{}` does not extend {asked}", def.qualname);
                            let fix = format!(
                                "Write {asked} as a base of the class, or of one that it extends."
                            );
                            judged
                                .violations
                                .push(self.found_of(element, message, &fix, modules));
                        }
                        Extends::NotKnown => {
                            let causes = heirs.undecided(element);
                            wait_on(&mut judged.waiting, &causes, element, (&needed, modules));
                            judged.causes.extend(causes);
                        }
                    }
                }
            }
            _ => return Ok(None),
        }
        self.ran_out(modules.imports_by_name_ran_out(), &mut judged);
        Ok(Some(judged))
    }

    /// What a condition of its author's said of each of `selected`: a finding where it said no, on the element's line and in the
    /// author's words, for eess-py knows of nothing to do about it that the rule does not say itself.
    fn evaluate_written(
        &self,
        written: &Written,
        selected: &[Element<'_>],
        answers: &Answers,
        modules: &Modules<'_>,
    ) -> Judged {
        let mut judged = Judged::default();
        for element in selected {
            match said_of(written, element, answers) {
                Some(Said::Yes) => {}
                Some(Said::No) => {
                    let message = written.each.as_ref().unwrap_or(&written.description);
                    let (name, line) = named(element, modules);
                    let found = self.found(&name, element.file, line, message.clone(), None);
                    judged.violations.push(found);
                }
                Some(Said::Unknown(causes)) => {
                    judged.causes.extend(at_it(causes, element, modules));
                }
                None => judged.causes.push(not_asked(written, element, modules)),
            }
        }
        judged
    }

    /// Asks what the rule's author wrote to select by, once for each element and the rule: the engine's own filters first, in every
    /// run, for they are the cheaper; then each of the author's, of what no filter before it leaves out. One that a filter
    /// cannot judge is asked about too, for a `no` decides it (ADR-021 clause 4).
    fn ask_predicates(
        &self,
        project: &Project,
        runs: &[Modules<'_>],
        owners: &Owners,
        host: &mut Option<&mut Host<'_>>,
    ) -> Result<Answers, Stopped> {
        let mut answers = Answers::default();
        if self.by_hand(Kind::Filter).next().is_none() {
            return Ok(answers);
        }
        let elements = self.elements(project).map_err(Stopped::Refused)?;
        let mut open = vec![false; elements.len()];
        for (at, modules) in runs.iter().enumerate() {
            let run = owners.run(at);
            let needed = Needed::default();
            let filters = self.predicates(modules, None, &needed);
            let filters = filters.map_err(Stopped::Refused)?;
            let filters: Vec<&dyn Predicate<Element<'_>>> =
                filters.iter().map(|p| &**p as _).collect();
            for (element, open) in elements.iter().zip(&mut open) {
                *open = *open
                    || run.judges(element.place)
                        && membership(&filters, Op::All, element) != Membership::No;
            }
        }
        let open = elements
            .iter()
            .zip(open)
            .filter_map(|(e, open)| open.then_some(e));
        let mut about: Vec<About<'_>> = open.filter_map(Element::about).collect();
        for written in self.by_hand(Kind::Filter) {
            answers.ask(host, written, &about, &self.words)?;
            about.retain(|about| answers.of(written, about.nth) != Some(&Said::No));
        }
        Ok(answers)
    }

    /// Asks what the rule's author wrote to hold of each element that a run selected, once however many runs did.
    fn ask_conditions(
        &self,
        picked: &[Picked<'_>],
        answers: &mut Answers,
        host: &mut Option<&mut Host<'_>>,
    ) -> Result<(), Stopped> {
        let selected = picked.iter().flat_map(|run| &run.selected);
        let mut selected: Vec<&Element<'_>> = selected.collect();
        selected.sort_unstable_by_key(|element| element.nth);
        selected.dedup_by_key(|element| element.nth);
        let about = selected.into_iter().filter_map(Element::about);
        let about: Vec<About<'_>> = about.collect();
        for written in self.by_hand(Kind::Condition) {
            answers.ask(host, written, &about, &self.words)?;
        }
        Ok(())
    }

    /// The cause `said` of the rule itself, about no file.
    fn of_itself(&self, said: &str) -> Undecided {
        let element = self.steps.id.clone().unwrap_or_else(|| self.description());
        cause((String::new(), 0), element, said)
    }

    /// Running out of what to look for is one cause for the rule, each way it ran out once, never a pass (ADR-016).
    fn ran_out(&self, why: impl Iterator<Item = String>, judged: &mut Judged) {
        for why in why {
            let why = self.of_itself(&why);
            if !judged.causes.contains(&why) {
                judged.causes.push(why);
            }
        }
    }

    /// What `notCall` or `notRead` says of one call or one read: found where it names one of `asked`, and a cause where it
    /// may. Python loads `os.environ` in `os.environ["A"] = "1"` as it does where the value is read, so a finding says that
    /// the name is used. A call of what no name says (`f()()`, `names[0]()`) is of nothing a rule can ask for by name.
    fn evaluate_names(
        &self,
        asked: &Asked,
        element: &Element<'_>,
        modules: &Modules<'_>,
        judged: &mut Judged,
    ) {
        let (read, written, line, verb) = match element.what {
            What::Call(call) => (NameRead::of_call(call), as_called(call), call.line, "calls"),
            What::Reference(read) => {
                let written = on_one_line(&read.name, &read.parts);
                (Some(read.into()), written, read.line, "uses")
            }
            _ => return,
        };
        let Some(read) = read else {
            return;
        };
        let (file, name) = (
            element.file,
            written.trim_end_matches("()").trim_start_matches('@'),
        );
        match named_among(read, file, asked, modules) {
            Names::No => {}
            Names::Yes(what) => {
                let message = if written == what {
                    format!("`{what}` is used here, which the rule forbids")
                } else {
                    format!("`{written}` {verb} `{what}`, which the rule forbids")
                };
                let fix = if verb == "calls" {
                    "Remove the call, or move what needs it to a module the rule does not select."
                } else {
                    "Remove the use, or move what needs it to a module the rule does not select."
                };
                let found = self.found(name, file, line, message, fix);
                judged.used.insert(what);
                judged.violations.push(found);
            }
            Names::Open(why) => judged.causes.push(cause(
                (file.named(), line_of(line)),
                name.to_owned(),
                &format!("what `{written}` {verb} is not known: {why}"),
            )),
        }
    }

    /// What a condition says of one element that it reads by itself: a function, a variable, a handler or a comment.
    fn evaluate_alone(
        &self,
        condition: &PyStep,
        element: &Element<'_>,
        hinted: Option<&Hinted<'_, '_>>,
        modules: &Modules<'_>,
    ) -> Result<Option<Violation>, String> {
        let file = element.file;
        let of_a_handler;
        let (found, fix) = match (condition.name, element.what, hinted) {
            ("haveTypeHints", What::Function(def, facts), _) => (
                hints::not_hinted(condition, def, facts),
                "Annotate each place named with its type; a function that returns nothing returns `None`.",
            ),
            ("notHaveTypeHints", What::Function(def, _), _) => {
                (hints::hinted(def), "Remove the annotations named.")
            }
            ("haveTypeHints", What::Variable(variable, facts), Some(hinted)) => (
                hinted.lacks(condition, variable, facts, &file.absolute),
                "Annotate the name where it is bound (`name: str = …`), or on a line of its own above a statement that binds several (`name: str`). In a dataclass an annotated name becomes a field: write `ClassVar[…]` for one that is not. An alias of a type is `Name: TypeAlias = …`.",
            ),
            ("notHaveTypeHints", What::Variable(variable, _), _) => {
                (variables::hinted(variable), "Remove the annotation.")
            }
            ("notBeSilent", What::Handler(handler, _), _) => {
                of_a_handler = handlers::fix(self.steps.id.as_deref(), &self.words);
                (handlers::silent(handler), of_a_handler.as_str())
            }
            ("haveAReason", What::Comment(comment), _) => (
                comments::without_a_reason(comment),
                "Say why in the comment itself, after a second `#` (`# type: ignore[code]  # why`), or correct what it silences and remove it.",
            ),
            // Whatever the filters select: the rule is that they select none.
            (NOT_EXIST, _, _) => (
                Some(format!("`{}` should not exist", shown(element, modules))),
                "Remove it, or change it so that the rule's filters no longer select it.",
            ),
            (name, ..) => return Err(format!("{name}() is judged on no such element")),
        };
        Ok(found.map(|message| self.found_of(element, message, fix, modules)))
    }

    /// What a condition finds of `element`, on its line.
    fn found_of(
        &self,
        element: &Element<'_>,
        message: String,
        fix: &str,
        modules: &Modules<'_>,
    ) -> Violation {
        let (name, line) = named(element, modules);
        let mut found = self.found(&name, element.file, line, message, fix);
        // What is decorated is found at its first decorator, and read, and waived, at its `def` or `class` as well.
        if let What::Function(def, _) | What::Class(def, _) = element.what
            && def.line > line
        {
            found.to_line = line_of(def.line);
            found.code_frame = element.file.code_frame_to(found.line, found.to_line);
        }
        found
    }

    /// What an import condition said of one module: a finding for each import, on its line (spike 0695,
    /// point 10), and a cause for each the condition cannot judge.
    fn evaluate_imports(
        &self,
        condition: &PyStep,
        element: &Element<'_>,
        said: Vec<imports::Said>,
        modules: &Modules<'_>,
        judged: &mut Judged,
    ) {
        let file = element.file;
        let name = modules.held_in(None, file);
        let fix = if condition.name == "onlyImport" {
            "Remove the import, or allow what it names."
        } else {
            "Remove the import, or move what needs it to a module the rule does not select."
        };
        for said in said {
            if said.cause {
                judged.causes.push(cause(
                    (file.named(), line_of(said.line)),
                    name.clone(),
                    &said.message,
                ));
                continue;
            }
            let advice = said.advice.as_deref().map(advised);
            let fix = advice.as_deref().unwrap_or(fix);
            judged
                .violations
                .push(self.found(&name, file, said.line, said.message, fix));
        }
    }

    /// Whether the rule passes whatever handler is not silent, so that nothing turns on whether one is selected: it asks
    /// that none be silent and no more, and does not declare that it selects none.
    fn asks_only_of_the_silent(&self) -> bool {
        let mut conditions = self.of_kind(Kind::Condition).peekable();
        conditions.peek().is_some()
            && conditions.all(|condition| condition.name == "notBeSilent")
            && self.steps.expect_empty != Some(true)
    }

    /// What is wrong with the rule's own targets (spike 0695, point 7), each a finding about the rule
    /// and not about a file, or a cause. Each is asked of each of `runs` (bug 0915).
    fn faults(&self, runs: &[&Modules<'_>]) -> Result<Judged, String> {
        let rule = self.terminal();
        let globs: BTreeSet<&str> = self.missing_globs().map(|glob| &*glob.text).collect();
        let missing = (&self.missing().collect(), &globs);
        let mut judged = Judged::default();
        let wanted = self.definitions().flat_map(|(step, names)| {
            names.iter().map(|name| Wanted {
                step: step.name,
                name,
                called: step.name != "notRead",
                extended: step.name == "extend",
                as_written: step.name == "haveDecorator",
                missing: self.missing().any(|missing| missing == name),
                option: None,
            })
        });
        let in_options = self.of_kind(Kind::Condition).flat_map(|step| {
            let names = step.names(ENUMERATIONS);
            names.into_iter().map(move |name| (step.name, name))
        });
        let in_options: Vec<(&str, String)> = in_options.collect();
        let wanted = wanted.chain(in_options.iter().map(|(step, name)| Wanted {
            step,
            name,
            called: true,
            extended: true,
            as_written: false,
            missing: false,
            option: Some(ENUMERATIONS),
        }));
        let named: Vec<Fault> = wanted
            .flat_map(|wanted| {
                imports::of_the_runs(runs, |run| defined::fault(wanted, run, &self.words))
            })
            .collect();
        for fault in imports::faults(self.targets_judged(), missing, runs, &self.words)?
            .into_iter()
            .chain(named)
        {
            let (message, fix) = match fault {
                Fault::Dead { message, fix, .. } => (format!("this rule's target {message}"), fix),
                Fault::Expired(message) => (
                    format!("this rule's {message}"),
                    "Remove the declaration.".to_owned(),
                ),
                Fault::Open(message) => {
                    judged.causes.push(self.of_itself(&message));
                    continue;
                }
                Fault::NotChecked(what) => {
                    judged.not_checked.push(what);
                    continue;
                }
            };
            judged.violations.push(configuration_finding(
                &rule.facts(),
                message,
                Some(format!("{fix} {}", self.words.unsuppressable())),
            ));
        }
        Ok(judged)
    }

    /// A finding of the rule itself for each declaration of it that declares nothing, which nothing suppresses: of a name
    /// that no target and no step names ([`PyRule::stale`]), one that is stale, has expired, is contradicted or cannot be
    /// missing ([`imports::declaration_fault`]).
    fn declared_findings(&self, declared: &Declared, runs: &[&Modules<'_>]) -> Vec<Violation> {
        let rule = self.terminal();
        let finding = |name: &String| {
            let stale = (declared.met.contains(name), self.stale_said(name));
            let (said, fix) = imports::declaration_fault(name, stale, runs, &self.words)?;
            Some(configuration_finding(
                &rule.facts(),
                format!("this rule's {said}"),
                Some(format!("{fix} {}", self.words.unsuppressable())),
            ))
        };
        self.stale().filter_map(finding).collect()
    }

    /// A finding of the rule itself for each glob it declares missing that is not as declared ([`missing::faults`]), which nothing
    /// suppresses.
    fn declared_globs_findings(&self, project: &Project) -> Result<Vec<Violation>, String> {
        let globs: Vec<&str> = self.globs().map(String::as_str).collect();
        let faults = missing::faults(self.missing_globs(), &globs, project, &self.words)?;
        let rule = self.terminal();
        let finding = |fault: eess_kernel::missing::Fault| {
            configuration_finding(
                &rule.facts(),
                format!("this rule's {}", fault.message),
                Some(format!("{} {}", fault.fix, self.words.unsuppressable())),
            )
        };
        Ok(faults.into_iter().map(finding).collect())
    }

    /// What the rule passed because it declares a name missing, said beside its verdict: a pass that rests on a declaration
    /// names it (spike 1048).
    fn passed_as_declared(&self, declared: &Declared) -> Option<Note> {
        let named = self.steps.id.clone().unwrap_or_else(|| self.description());
        rests::passed_as_declared(&named, &declared.passed)
    }

    /// What the rule declares missing and no import was let by on, beside its verdict: the pass of a ban on it says so.
    fn declares(&self, examined: usize, declared: &Declared) -> Option<Note> {
        let texts = self.declared().map(|missing| &missing.text);
        let left = texts.filter(|text| !declared.passed.contains_key(*text));
        let missing: Vec<String> = left.cloned().collect();
        (!missing.is_empty()).then(|| {
            Note::together(&Declares {
                rule: self.description(),
                rule_id: self.steps.id.clone(),
                examined: i64::try_from(examined).unwrap_or(i64::MAX),
                missing,
            })
        })
    }

    /// The kernel's finding for a rule that asserts nothing, where it does and declares nothing of
    /// its selection.
    fn asserts_nothing(&self) -> Option<Violation> {
        let misplaced = self.misplaced();
        let conditions = self.of_kind(Kind::Condition).count();
        if (conditions > 0 && misplaced.is_empty()) || self.steps.expect_empty.is_some() {
            return None;
        }
        let id = self.steps.id.clone().unwrap_or_else(|| self.description());
        let reached = self
            .steps
            .steps
            .iter()
            .any(|step| matches!(step, RuleStep::Should));
        Some(terminal::assertion_less_violation_in(
            &id,
            &terminal::assertion_advice(reached, &misplaced, conditions),
            &self.words,
        ))
    }

    /// What the rule's filters select of `project`, and why each subject they cannot judge is
    /// undecided: a file with no facts, an element a filter cannot judge, and a folder that cannot be
    /// read, where the path filters may select what it holds (ADR-021 clause 4).
    fn select<'p>(
        &self,
        project: &'p Project,
        modules: &Modules<'_>,
        run: Ran<'_>,
        answers: &Answers,
    ) -> Result<Picked<'p>, String> {
        let needed = Needed::default();
        let predicates = self.predicates(modules, Some(answers), &needed)?;
        let predicates: Vec<&dyn Predicate<Element<'_>>> =
            predicates.iter().map(|p| &**p as _).collect();
        let every = self.elements(project)?;
        let judged: Vec<Element<'p>> = every
            .into_iter()
            .filter(|element| run.judges(element.place))
            .collect();
        // A subject two runs leave undecided for one cause is said, and counted, once (`told`).
        let (selected, mut undecided) = partition(&judged, &predicates);
        let mut waiting = Waiting::new();
        if self.of_kind(Kind::Filter).any(|step| step.name == "extend") {
            for element in &judged {
                if let (What::Class(..), Membership::Undecided(causes)) =
                    (element.what, membership(&predicates, Op::All, element))
                {
                    wait_on(&mut waiting, &causes, element, (&needed, modules));
                }
            }
        }
        // A folder that cannot be read is every run's: what it may hold is said once, whichever run says it.
        for folder in &project.unreadable {
            let filters = self.of_kind(Kind::Filter);
            if globs::admit_under(filters, &self.project.ignore, &folder.path)? {
                undecided.push(cause(
                    (project::named(&folder.absolute), 0),
                    folder.file.clone(),
                    &format!(
                        "the folder `{}` cannot be read ({}), and the rule may select what it holds; make it readable, or leave it out with `{}`",
                        folder.file,
                        folder.error,
                        self.words.option_of("project", "ignore")
                    ),
                ));
            }
        }
        Ok(Picked {
            selected,
            undecided,
            waiting,
        })
    }

    /// The files the rule's globs select, each by its place in the walk.
    fn reached(&self, project: &Project) -> Result<Vec<usize>, String> {
        let globs = self.of_kind(Kind::Filter).map(Path::of);
        let globs = globs.collect::<Result<Vec<_>, _>>()?;
        let files = project.files.iter().enumerate();
        let reached =
            files.filter(|(_, file)| globs.iter().flatten().all(|glob| glob.admits(file)));
        Ok(reached.map(|(place, _)| place).collect())
    }

    /// The runs the rule's names are asked of: those that judge a file its globs select, whether or not that file holds what the
    /// rule is of, for another run's say nothing of what it judges. Where they select no file at all, each run is asked.
    fn in_use<'r, 'p>(
        &self,
        project: &Project,
        runs: &'r [Modules<'p>],
        owners: &Owners,
    ) -> Result<Vec<&'r Modules<'p>>, String> {
        let reached = self.reached(project)?;
        let in_use = runs.iter().enumerate();
        let in_use =
            in_use.filter(|(at, _)| reached.iter().any(|&file| owners.run(*at).judges(file)));
        let mut in_use: Vec<&Modules<'_>> = in_use.map(|(_, run)| run).collect();
        if in_use.is_empty() {
            in_use.extend(runs);
        }
        Ok(in_use)
    }

    /// The findings of `causes`, one for each, which nothing suppresses, but for one `already` says: each framed in the file
    /// of `project` it is at, as a condition's are.
    fn told(
        &self,
        causes: &[Undecided],
        already: &[Violation],
        project: &Project,
    ) -> Vec<Violation> {
        let rule = self.description();
        let mut told = undecided_violations(
            causes,
            &RuleOf {
                words: &self.words,
                rule: &rule,
                rule_id: self.steps.id.as_deref(),
                because: self.steps.because.as_deref(),
                docs: self.steps.docs.as_deref(),
            },
            &already.iter().collect::<Vec<_>>(),
        );
        if told.iter().any(|cause| cause.line > 0) {
            let files = project.files.iter().map(|file| (file.named(), file));
            let files: std::collections::HashMap<String, &PyFile> = files.collect();
            for cause in &mut told {
                let file = files.get(&cause.file);
                cause.code_frame = file.and_then(|file| file.code_frame(cause.line));
            }
        }
        told
    }

    /// `RuleBuilder.collectViolations()` over `project`: what is wrong with the rule's own globs and
    /// targets, the selected elements and what the conditions say of each, `examined`, the kernel's
    /// assertion-less finding, and a finding for each cause that leaves a subject or an element
    /// undecided, of which the receipt's `undecided` counts the subjects' (spike 0695, point 8).
    ///
    /// Each run of pytest judges the files it holds with its own roots (`modules`, one for each, in the
    /// request's order; plan 0686, task 97). An element is examined where any of them selects it, and
    /// counted once however many do (bug 0960). What a run says of the rule itself, about no file, is said
    /// once however many runs say it.
    fn collect(
        &self,
        project: &Project,
        runs: &[Modules<'_>],
        owners: &Owners,
        host: &mut Option<&mut Host<'_>>,
    ) -> Result<Collected, Stopped> {
        let mut answers = self.ask_predicates(project, runs, owners, host)?;
        let picked = runs.iter().enumerate();
        let picked = picked
            .map(|(at, modules)| self.select(project, modules, owners.run(at), &answers))
            .collect::<Result<Vec<_>, _>>()
            .map_err(Stopped::Refused)?;
        if self.asserts_nothing().is_none() {
            self.ask_conditions(&picked, &mut answers, host)?;
        }
        self.told_of(project, (runs, owners), picked, &answers)
            .map_err(Stopped::Refused)
    }

    /// [`PyRule::collect`], once what the rule's author wrote has said what it says.
    fn told_of(
        &self,
        project: &Project,
        (runs, owners): (&[Modules<'_>], &Owners),
        picked: Vec<Picked<'_>>,
        answers: &Answers,
    ) -> Result<Collected, String> {
        let reading = reading_of(runs)?;
        let dead = globs::dead(
            reading,
            self.of_kind(Kind::Filter),
            (&self.project.ignore, &self.words),
            project,
        )?;
        let mut violations = self.found_of_globs(&dead);
        // A glob that selects nothing is why a rule examined nothing, which the kernel's terminal says (spike 0695, point 7).
        let selecting: Vec<String> = dead
            .iter()
            .filter(|glob| glob.selects && !glob.half)
            .map(DeadGlob::said)
            .collect();
        let mut causes = Vec::new();
        // A project with no Python file names none: the kernel's zero-loaded finding says that.
        let mut not_checked = Vec::new();
        let in_use = self.in_use(project, runs, owners)?;
        if !project.source_empty() {
            let faults = self.faults(&in_use)?;
            violations.extend(faults.violations);
            causes.extend(faults.causes);
            not_checked = faults.not_checked;
        }
        let (mut undecided, mut waiting) = (Vec::new(), Waiting::new());
        let mut asked_waiting = Waiting::new();
        let (mut examined, mut files) = (Vec::new(), BTreeSet::new());
        let (mut none_asked, mut used) = (NoneAsked::new(), BTreeSet::new());
        let mut declared = Declared::default();
        for (modules, picked) in runs.iter().zip(picked) {
            let selected = picked.selected;
            wait_too(&mut waiting, picked.waiting);
            let said_before = violations.len();
            let mut said = Judged::default();
            if !selected.is_empty() {
                said = self.judge(&selected, answers, modules)?;
                examined.extend(selected.iter().map(|element| element.nth));
                files.extend(selected.iter().map(|element| element.place));
            }
            none_asked.extend(said.none_asked);
            used.extend(said.used);
            declared.merge(said.declared);
            // What an earlier run said is said once: of the rule itself, and of a file two runs collect.
            for violation in said.violations {
                if !violations[..said_before].contains(&violation) {
                    violations.push(violation);
                }
            }
            // A cause is said once however many runs give it (`told`).
            causes.extend(said.causes);
            wait_too(&mut asked_waiting, said.waiting);
            undecided.extend(picked.undecided);
        }
        violations.extend(self.declared_globs_findings(project)?);
        // A declaration that declares nothing is said whatever the project holds, as the refusal it was.
        violations.extend(self.declared_findings(&declared, &in_use));
        // An element is examined where any run selects it, and counted once however many do (bug 0960).
        examined.sort_unstable();
        examined.dedup();
        let examined = examined.len();
        if examined > 0 && violations.is_empty() && causes.is_empty() && undecided.is_empty() {
            violations.extend(self.asks_of_none_kept(runs));
        }
        say_who_waits(&mut undecided, &waiting);
        say_who_waits(&mut causes, &asked_waiting);
        let subjects = self.told(&undecided, &violations, project);
        // What the kernel says of a rule that examined nothing, where nothing else is why (`terminal::evidenced`).
        let unexplained = examined == 0
            && selecting.is_empty()
            && subjects.is_empty()
            && self.steps.expect_empty.is_none();
        let why_nothing = match self.at_fault(project, &dead)? {
            Some(broken) => Some(broken),
            None => self.why_nothing(project, (runs, owners), answers, unexplained)?,
        };
        let evidence = Evidence {
            examined: counted(examined)?,
            source_empty: project.source_empty(),
            undecided: counted(subjects.len())?,
            dead_glob: (examined == 0 && !selecting.is_empty()).then(|| selecting.join("; ")),
            why_nothing: why_nothing.map(Box::new),
            files: Some(Arc::new(project.names_of(&files))),
            ..Evidence::default()
        };
        violations.extend(subjects);
        let elements = self.told(&causes, &violations, project);
        violations.extend(elements);
        // The one name of a filter that selects something is spelt as the code spells it.
        used.extend(self.names_alone().filter(|_| examined > 0).cloned());
        let on_its_word = self.on_its_word(runs, &none_asked);
        let let_by = self.let_by(&declared, &on_its_word);
        let (looked, no_hint) =
            self.looked(project, (examined, files.len(), none_asked.len()), &let_by)?;
        let named = self.steps.id.clone().unwrap_or_else(|| self.description());
        let rests = [looked]
            .into_iter()
            .chain(rests::not_checked(&not_checked, &used))
            .chain(self.passed_as_declared(&declared))
            .chain(self.declares(examined, &declared))
            .chain(no_hint)
            .chain(rests::on_its_word(&named, &on_its_word))
            .collect();
        Ok((CollectResult::new(violations, evidence), rests))
    }

    /// Each text the rule declares, and how often an import was let by on it; and what it is taken at its word for.
    fn let_by(
        &self,
        declared: &Declared,
        on_its_word: &BTreeMap<String, usize>,
    ) -> BTreeMap<String, usize> {
        let mut let_by = declared.passed.clone();
        for missing in self.declared() {
            let_by.entry(missing.text.clone()).or_default();
        }
        let_by.extend(on_its_word.clone());
        let_by
    }

    /// Each class that the rule names and nothing here holds, with how many variables it is taken at its word for.
    fn on_its_word(&self, runs: &[Modules<'_>], none_asked: &NoneAsked) -> BTreeMap<String, usize> {
        let named = self.of_kind(Kind::Condition);
        let named = named.flat_map(|step| step.names(ENUMERATIONS));
        let mut on_its_word: BTreeMap<String, usize> = named
            .filter(|name| {
                let mut runs = runs.iter();
                runs.any(|run| defined::is_taken_at_its_word(name, run))
            })
            .map(|name| (name, 0))
            .collect();
        for name in none_asked.values().flatten() {
            *on_its_word.entry(name.clone()).or_insert(0) += 1;
        }
        on_its_word
    }

    /// The names that stand alone in a filter of the rule.
    fn names_alone(&self) -> impl Iterator<Item = &String> {
        self.of_kind(Kind::Filter).filter_map(the_one_name)
    }

    /// What is found of the dead globs whatever the rule examined: each that leaves nothing out, then each half that selects nothing.
    fn found_of_globs(&self, dead: &[DeadGlob]) -> Vec<Violation> {
        let rule = self.terminal();
        dead.iter()
            .filter(|glob| !glob.selects)
            .map(|glob| dead_exclusion_violation(&rule.facts(), &glob.site, &glob.diagnosis))
            .chain(self.halves_that_select_nothing(dead))
            .collect()
    }

    /// A finding for each half of a selecting glob's braces that matches no file: the rule judges what the others match, and nothing
    /// said that it judges nothing there (bug 1241). Of a rule that is declared to select nothing, and of one of absence, none, as
    /// neither is told of a whole glob: for the second a half at fault is [`PyRule::at_fault`]'s.
    fn halves_that_select_nothing(&self, dead: &[DeadGlob]) -> Vec<Violation> {
        if self.steps.expect_empty == Some(true) || self.asserts_cardinality() {
            return Vec::new();
        }
        let rule = self.terminal();
        let mend = format!("{} {}", globs::MEND_HALF, self.words.unsuppressable());
        dead.iter()
            .filter(|glob| glob.selects && glob.half)
            .map(|glob| {
                let (site, why) = (&glob.site, &glob.diagnosis);
                let said =
                    format!("this rule's {site} matches no file, so it selects nothing — {why}");
                configuration_finding(&rule.facts(), said, Some(mend.clone()))
            })
            .collect()
    }

    /// What each condition says of what one run selects; of a rule that has none, that it asserts nothing.
    fn judge(
        &self,
        selected: &[Element<'_>],
        answers: &Answers,
        modules: &Modules<'_>,
    ) -> Result<Judged, String> {
        let mut said = Judged::default();
        if let Some(finding) = self.asserts_nothing() {
            said.violations.push(finding);
            return Ok(said);
        }
        for condition in self.of_kind(Kind::Condition) {
            let judged = match &condition.args {
                PyArgs::Written(written) => {
                    self.evaluate_written(written, selected, answers, modules)
                }
                _ => self.evaluate(condition, selected, modules)?,
            };
            said.violations.extend(judged.violations);
            said.causes.extend(judged.causes);
            wait_too(&mut said.waiting, judged.waiting);
            said.none_asked.extend(judged.none_asked);
            said.used.extend(judged.used);
            said.declared.merge(judged.declared);
        }
        Ok(said)
    }

    /// Why the rule examined nothing: its source loaded nothing, or, where nothing else says why (`unexplained`), which of its
    /// filters kept nothing.
    fn why_nothing(
        &self,
        project: &Project,
        (runs, owners): (&[Modules<'_>], &Owners),
        answers: &Answers,
        unexplained: bool,
    ) -> Result<Option<WhyNothing>, String> {
        Ok(if project.source_empty() {
            Some(WhyNothing::Loaded(rests::no_python(project)))
        } else if unexplained {
            Some(self.kept_nothing(project, (runs, owners), answers)?)
        } else {
            None
        })
    }

    /// The selector of the rule that is at fault, if one is: why a rule of absence that examined nothing checked no absence.
    fn at_fault(&self, project: &Project, dead: &[DeadGlob]) -> Result<Option<WhyNothing>, String> {
        // A glob at fault is why, and the kernel says it of a rule of absence, which a glob of what is not there
        // leaves green.
        // One half of a brace is why of a rule of absence alone: the others may select.
        let mut selecting = dead
            .iter()
            .filter(|glob| glob.selects && (!glob.half || self.asserts_cardinality()));
        let broken = selecting.find_map(|glob| Some((glob, glob.of_absence?)));
        // So is a filter that leaves out all the rule selects, whatever files there are: such a rule of absence finds
        // nothing ever. Of a rule that asserts something, the kernel's finding names the filter that kept nothing.
        let covered = match self.asserts_cardinality() && !project.source_empty() {
            true => globs::leaves_out_all(self.of_kind(Kind::Filter), &self.words),
            false => None,
        };
        Ok(match (broken, covered) {
            (Some((glob, clears)), _) => Some(self.broken(
                &glob.site,
                &format!("{}{clears}", glob.diagnosis),
                "Correct the glob, so that the rule looks through the files it is about.",
            )),
            (None, Some((site, said))) => Some(self.broken(
                &site,
                &said,
                "Narrow the filter, or take it out, so that the rule has files to look through.",
            )),
            (None, None) => None,
        })
    }

    /// Why a rule of absence that examined nothing checked no absence: the selector `origin` of it is at fault, for `cause`
    /// (`cardinalitySelectorFault()`, ADR-010; ADR-018 clause 3). A glob of what is not there is none: that is what the rule
    /// asserts.
    fn broken(&self, origin: &str, cause: &str, remedy: &str) -> WhyNothing {
        WhyNothing::Broken {
            origin: origin.to_owned(),
            cause: cause.to_owned(),
            remedy: format!("{remedy} {}", self.words.unsuppressable()),
        }
    }

    /// How much the rule looked at: `examined` of all its subjects, in so many `files`; and of how many of the variables it
    /// examined it asks no hint, where there are any.
    fn looked(
        &self,
        project: &Project,
        (examined, files, none_asked): (usize, usize, usize),
        let_by: &std::collections::BTreeMap<String, usize>,
    ) -> Result<(Note, Option<Note>), String> {
        let id = self.steps.id.clone();
        let named = id.clone().unwrap_or_else(|| self.description());
        let is_module = self.subject == "modules";
        let every = self.elements(project)?;
        let of = every.iter().filter(|e| is_module || is_subject(e)).count();
        let subjects = self.subjects(of);
        let of = u64::try_from(of).unwrap_or(u64::MAX);
        let looked = Looked {
            rule: self.description(),
            id,
            examined: u64::try_from(examined).unwrap_or(u64::MAX),
            of: Some(of),
            unit: self.subjects(0),
            sides: Vec::new(),
            project: None,
            declared_missing: let_by
                .iter()
                .map(|(name, count)| (name.clone(), u64::try_from(*count).unwrap_or(u64::MAX)))
                .collect(),
        };
        Ok((
            rests::looked(project, looked, of, &subjects, files),
            rests::asked_no_hint(&named, none_asked, examined),
        ))
    }

    /// Each `notCall` of names that are known, in every run, to be none of those whose calls `call` keeps: it passes however many
    /// calls the rule examined (ADR-009). A name that the project's modules make another's is that one, and what is not known is
    /// not said. Asked where the rule found nothing: code that binds one name to two functions makes a call one of both.
    fn asks_of_none_kept(&self, runs: &[Modules<'_>]) -> Vec<Violation> {
        let named = |step: &'static str| {
            let of_step = move |(each, _): &(&PyStep, &Vec<String>)| each.name == step;
            self.definitions().filter(of_step).map(|(_, names)| names)
        };
        let Some(kept) = named("call").next() else {
            return Vec::new();
        };
        let asked = |names: &[String], modules| Asked::of(names, self.missing(), Asks::It, modules);
        let is_none = |names: &[String], of: &Asked, modules| {
            let mut each = names
                .iter()
                .map(|name| Meant::of_a_name(name, modules).is_one_of(of));
            each.all(|answer| matches!(of.unless_it_ran_out(answer), Names::No))
        };
        let apart = |names: &Vec<String>| {
            // Whichever of the two leads to the other.
            runs.iter().all(|modules| {
                is_none(kept, &asked(names, modules), modules)
                    && is_none(names, &asked(kept, modules), modules)
            })
        };
        let words = &self.words;
        let of_step = |step: &str, names: &[String]| {
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            words.called(step, &names)
        };
        let keeps = of_step("call", kept);
        let finding = |names: &Vec<String>| {
            let forbids = of_step("notCall", names);
            let (asked, called) = (listed(names), listed(kept));
            let non_empty = words.step("expectNonEmpty");
            configuration_finding(
                &self.terminal().facts(),
                format!(
                    "this rule's {forbids} forbids nothing: {keeps} leaves only calls of other names"
                ),
                Some(format!(
                    "To forbid {asked}, take {keeps} out; to say that {called} must be called, end with .{non_empty}() and take {forbids} out. {}",
                    words.unsuppressable()
                )),
            )
        };
        named("notCall")
            .filter(|names| apart(names))
            .map(finding)
            .collect()
    }

    /// `.select()`: the elements the filters hold of, each by its name and its file written from the working directory,
    /// where a finding names its file absolute (bug 0788; the selection follows it in plan 0686's task 103). It hands no
    /// finding back, so it refuses what a rule would report of its selection: a subject left undecided
    /// (ADR-021 clause 6), and a glob that matches no file, but for a selector the rule declares empty.
    fn selection(
        &self,
        project: &Project,
        runs: &[Modules<'_>],
        owners: &Owners,
        answers: &Answers,
    ) -> Result<Value, String> {
        if let Some(name) = self.stale().next() {
            return Err(format!(
                "select() cannot answer: a declaration of the rule names no target and no step of it, so what it declares is asked of the imports the rule judges, and select() hands back no findings to report it: {}. Use the rule's check(), warn() or violations(), which report it.",
                self.words.called("expectMissing", &[name])
            ));
        }
        if let Some(finding) = self.declared_globs_findings(project)?.first() {
            return Err(format!(
                "select() cannot answer: {}. select() hands back no findings to report it: correct the declaration, or use the rule's check(), warn() or violations(), which report it.",
                finding.message
            ));
        }
        let (mut selected, mut undecided) = (Vec::new(), Vec::new());
        for (at, modules) in runs.iter().enumerate() {
            let picked = self.select(project, modules, owners.run(at), answers)?;
            selected.extend(picked.selected.into_iter().map(|element| (element, at)));
            undecided.extend(picked.undecided);
        }
        refuse_undecided(&undecided, Door::named("select()")).map_err(|error| error.message)?;
        let declared = self.steps.expect_empty == Some(true);
        let reading = reading_of(runs)?;
        let dead = globs::dead(
            reading,
            self.of_kind(Kind::Filter),
            (&self.project.ignore, &self.words),
            project,
        )?;
        if let Some(glob) = dead.iter().find(|glob| !(glob.selects && declared)) {
            return Err(format!(
                "select() cannot answer: a glob of the rule matches no file, and select() hands back no findings to report it. {}. Correct the glob, or use the rule's check(), warn() or violations(), which report it.",
                glob.said()
            ));
        }
        // In the walk's order, as one run of everything selects them.
        selected.sort_by_key(|(element, _)| owners.position(&element.file.absolute));
        let mut elements: Vec<Value> = Vec::new();
        for (element, at) in &selected {
            let (name, line) = named(element, &runs[*at]);
            let said = json!({ "element": name, "file": element.file.named(), "line": line });
            // An element two runs select is one element.
            if !elements.contains(&said) {
                elements.push(said);
            }
        }
        Ok(json!({
            "judged": true,
            "elements": elements,
            "sourceEmpty": project.source_empty(),
        }))
    }
}

/// Whether every `scriptDirs` entry of `call` is among the request's `roots` (spike 0695, point 2):
/// the host derived the roots from the call, so the two must agree.
fn script_dirs_in_roots(call: &ProjectCall, roots: &[Root], cwd: &str) -> Result<(), String> {
    // Compared as `project::load` compares a folder the rule names: `.` and `..` applied.
    let normal = crate::project::normal;
    for dir in &call.script_dirs {
        let wanted = normal(&std::path::Path::new(cwd).join(&call.root).join(dir));
        if !roots.iter().any(|root| normal(&root.path) == wanted) {
            return Err(format!(
                "{} names `{dir}`, which is not among the request's roots: the host derives the roots from project(), so the two must agree",
                call.words.option_of("project", "scriptDirs")
            ));
        }
    }
    Ok(())
}

/// The project's read, which every run's resolver shares (plan 0795).
fn reading_of<'r>(runs: &[Modules<'r>]) -> Result<&'r Reading, String> {
    let first = runs.first().ok_or("a rule judged in no run")?;
    Ok(first.resolver.reading())
}

/// One run of pytest as a rule is judged in it (plan 0686, task 97): its folder, and the resolver of
/// the roots every run shares and its own. A request that names no runs is one run of every file.
pub(crate) struct Judging {
    /// Its folder, `.` and `..` applied; `None`: it holds every file.
    folder: Option<std::path::PathBuf>,
    /// Its folder as the request spells it.
    pub(crate) shown: String,
    pub(crate) resolver: Resolver,
    /// The roots it adds to those every run shares, `.` and `..` applied: what it puts on the path for
    /// the files it collects, which a deeper run's folder may hold too.
    own: Vec<std::path::PathBuf>,
}

/// Which runs each file of a project is judged in (plan 0686, task 97): the one whose folder is the
/// longest that holds it, which owns it, and every other run one of whose own roots holds it, for that
/// run collects it too (pytest run from a member's folder collects a member nested in it, and puts its
/// test folders on the path: the enforcement review of task 97, its B1).
pub(crate) struct Owners {
    /// Each file's run, and its place in the walk, by its path as it is read (`.` and `..` applied).
    files: std::collections::BTreeMap<std::path::PathBuf, (usize, usize)>,
    /// Each run's own roots.
    own: Vec<Vec<std::path::PathBuf>>,
    /// Each run's folder (`None` for a request with no `runs`).
    folders: Vec<Option<std::path::PathBuf>>,
    /// By each file's place among the project's files: the run that owns it, and those that collect it
    /// too, decided once for the runs (spike 0800).
    places: Vec<(usize, Vec<usize>)>,
}

/// One run, as the files it holds are asked of.
#[derive(Clone, Copy)]
pub(crate) struct Ran<'o> {
    at: usize,
    owners: &'o Owners,
}

impl Ran<'_> {
    /// Whether the run judges the file at `place`: it owns it or collects it.
    fn judges(&self, place: usize) -> bool {
        self.owners
            .places
            .get(place)
            .is_some_and(|(owner, also)| *owner == self.at || also.contains(&self.at))
    }

    /// Whether the run judges the file at `path` that another run owns: one of its own roots lies in that
    /// run's folder and holds the file. That is how the host says a run collects a member nested in its
    /// folder: pytest run there puts the member's test folder on its path. A root that merely holds the
    /// member's folder, as the project's folder does, collects none of it: pytest leaves it to its own run.
    fn collects(&self, path: &std::path::Path) -> bool {
        let path = project::normal(path);
        let owner = self.owners.files.get(&path).map(|&(owner, _)| owner);
        let folder = owner
            .filter(|&owner| owner != self.at)
            .and_then(|owner| self.owners.folders.get(owner).cloned().flatten());
        folder.is_some_and(|folder| {
            self.owners.own[self.at]
                .iter()
                .any(|root| root.starts_with(&folder) && path.starts_with(root))
        })
    }
}

impl Owners {
    /// The runs of `project`'s files; `Err` names a file no run holds, which no run would judge.
    fn of(project: &Project, runs: &[Judging]) -> Result<Owners, String> {
        let folders: Vec<Option<std::path::PathBuf>> =
            runs.iter().map(|run| run.folder.clone()).collect();
        let mut files = std::collections::BTreeMap::new();
        for (place, file) in project.files.iter().enumerate() {
            let path = project::normal(&file.absolute);
            let Some(run) = Self::owner(&folders, &path) else {
                return Err(format!(
                    "no run of the request's `runs` holds `{}`, so none would judge it: give a run of a folder that holds it, such as the project's",
                    file.file
                ));
            };
            files.insert(path, (run, place));
        }
        let own = runs.iter().map(|run| run.own.clone()).collect();
        let mut owners = Owners {
            files,
            own,
            folders,
            places: Vec::new(),
        };
        owners.places = project
            .files
            .iter()
            .map(|file| {
                let path = project::normal(&file.absolute);
                let owner = owners.files.get(&path).map_or(usize::MAX, |&(run, _)| run);
                let also = (0..runs.len())
                    .filter(|&at| at != owner && owners.run(at).collects(&path))
                    .collect();
                (owner, also)
            })
            .collect();
        Ok(owners)
    }

    /// The run whose folder is the longest that holds `path`.
    fn owner(folders: &[Option<std::path::PathBuf>], path: &std::path::Path) -> Option<usize> {
        folders
            .iter()
            .enumerate()
            .filter_map(|(at, folder)| match folder {
                None => Some((0, at)),
                Some(folder) => path
                    .starts_with(folder)
                    .then(|| (folder.components().count(), at)),
            })
            .max_by_key(|&(depth, at)| (depth, std::cmp::Reverse(at)))
            .map(|(_, at)| at)
    }

    pub(crate) fn run(&self, at: usize) -> Ran<'_> {
        Ran { at, owners: self }
    }

    /// A file's place in the walk.
    fn position(&self, path: &std::path::Path) -> usize {
        self.files
            .get(&project::normal(path))
            .map_or(usize::MAX, |&(_, place)| place)
    }
}

/// The projects a handle has read, each with its read, by what it was read with, so that the rules of one
/// project read it once (plan 0686, task 56; plan 0795): every rule and run judged on it shares the read.
/// A read is handed out again only while it holds, checked once for each rule (bug 0796, as eess-ts's
/// kept reads are since bug 0720): a file changed, made or removed since is read again. They are kept
/// in the kernel's [`BoundedMap`], by weight (bug 0718): over the bound, the earliest-read go first, and
/// one let go is read again when asked, never answered stale. `clear()` forgets them all. With each read it
/// keeps the runs the last rule judged on it ([`KeptRuns`], spike 0800), weighed with the read and let go with it.
pub struct Held {
    kept: BoundedMap<HeldRead>,
    /// Each key that has been kept, to find what the map still holds ([`Held::asked`]).
    keys: std::collections::BTreeSet<String>,
    /// What the reads may weigh between requests.
    bound: usize,
    /// How much of a folder a walk leaves out is read.
    bounds: project::Bounds,
    /// How many times this handle read a project.
    reads: u64,
    /// How many times this handle made a set of runs (their resolvers and what they keep of the modules).
    runs_made: u64,
}

/// What a handle keeps crosses to the thread each of its requests is judged on (`eess-seam`'s `py.rs`).
const _: fn() = || {
    fn sent<T: Send>() {}
    sent::<Held>();
};

/// A project as one read found it, the read, and the runs the last rule judged on it.
struct HeldRead {
    project: std::sync::Arc<Project>,
    reading: std::sync::Arc<Reading>,
    /// Taken out for a request and put back after it, whether it answered or stopped: every answer they keep is
    /// made whole, so a request that stops leaves none half made. Only a panic leaves none, and the next request
    /// makes them again.
    runs: std::cell::RefCell<Option<KeptRuns>>,
}

impl HeldRead {
    fn weight(&self) -> usize {
        let runs = self
            .runs
            .try_borrow()
            .map_or(0, |runs| runs.as_ref().map_or(0, KeptRuns::weight));
        self.reading.weight() + runs
    }
}

/// The runs of pytest of a request as the rules judged on one read share them (spike 0800): each run's
/// resolver, what each run keeps of the project's modules ([`Memo`]), and which runs judge each file. They
/// are what the runs were made from, and nothing a rule asks for itself (that stays in the rule's `Asked`),
/// so a rule handed them answers as one that made them; they are kept by everything they were made from
/// (`key`), and only with the read they were made on, which is checked before they are handed out.
pub(crate) struct KeptRuns {
    /// The environment (but what one rule's names need of the standard library), the roots every run
    /// shares, every run with its roots in order, the Python version, and the words of the rule's host, in which
    /// what a run keeps of a reason is said.
    key: String,
    runs: Vec<Judging>,
    owners: Owners,
    memos: Vec<Memo>,
    /// What the interpreter said of the classes of its compiled modules when a rule last asked what a class extends: what the
    /// memos keep beside by it is let go where another says otherwise.
    compiled_classes: std::collections::BTreeMap<String, crate::compiled::Compiled>,
    /// What the environment holds nothing for, said beside every rule's verdict and found once.
    environment: OnceCell<Option<Note>>,
}

impl KeptRuns {
    /// What a verdict judged in these runs, whose `modules` these are, over `project` rests on, whatever its rule asks.
    fn rests(
        &self,
        project: &Project,
        modules: &[Modules<'_>],
        environment: &Environment,
        (version, install): (PyVersion, Option<&str>),
    ) -> Vec<Note> {
        let environment = || rests::environment(project, modules, environment, version, install);
        let environment = self.environment.get_or_init(environment);
        let roots: Vec<&[Root]> = self.runs.iter().map(|run| run.resolver.roots()).collect();
        [rests::walked(project)]
            .into_iter()
            .chain(environment.clone())
            .chain([rests::roots(project, &roots)])
            .collect()
    }

    /// The modules of each run, as a request asks them: what its `environment` says for the names of its rule is the request's own.
    pub(crate) fn modules<'k>(
        &'k self,
        project: &'k Project,
        (version, words): (PyVersion, &'k Words),
        environment: &'k Environment,
    ) -> Vec<Modules<'k>> {
        let mut modules: Vec<Modules<'k>> = self
            .runs
            .iter()
            .zip(&self.memos)
            .map(|(run, memo)| Modules::new(project, &run.resolver, (version, words), memo))
            .collect();
        for (at, of_the_run) in modules.iter_mut().enumerate() {
            of_the_run.named_stdlib_modules = &environment.named_stdlib_modules;
            of_the_run.compiled_classes = &environment.compiled_classes;
            of_the_run.run.clone_from(&self.runs[at].shown);
            // A name only another run's folder holds is said to be that run's (plan 0686, task 97).
            of_the_run.elsewhere = self
                .runs
                .iter()
                .enumerate()
                .filter(|&(other, _)| other != at)
                .map(|(_, run)| (run.shown.clone(), &run.resolver))
                .collect();
        }
        modules
    }

    /// What they weigh, from what each run has kept so far.
    fn weight(&self) -> usize {
        let runs: usize = self.runs.iter().map(|run| run.resolver.weight()).sum();
        let memos: usize = self.memos.iter().map(Memo::weight).sum();
        self.key.len() + runs + memos
    }
}

/// What the reads a handle keeps may weigh between requests ([`Reading::weight`]): 256 MB, about 16 MB of
/// source (a large workspace's, with what it imports of what is installed) held with its facts.
pub const HELD_AT_MOST: usize = 256 << 20;

impl Default for Held {
    fn default() -> Held {
        Held::bounded(HELD_AT_MOST)
    }
}

impl Held {
    /// A handle's reads, kept while they weigh at most `bound` between requests.
    pub fn bounded(bound: usize) -> Held {
        Held {
            kept: BoundedMap::new(HeldRead::weight),
            keys: std::collections::BTreeSet::new(),
            bound,
            bounds: project::Bounds::default(),
            reads: 0,
            runs_made: 0,
        }
    }

    /// This handle, reading the folders its walks leave out up to `bounds`: its own tests set them, as
    /// eess-ts's set the budget of its disk walk, for no fixture holds half a million entries.
    #[must_use]
    pub fn reading_left_out_up_to(mut self, bounds: project::Bounds) -> Held {
        self.bounds = bounds;
        self
    }

    /// How many times this handle read a project: once for each rule while its files are unchanged.
    pub fn reads(&self) -> u64 {
        self.reads
    }

    /// How many times this handle made the runs of a request: once for the rules of one set of runs while
    /// the project's read holds (spike 0800).
    pub fn runs_made(&self) -> u64 {
        self.runs_made
    }

    /// The runs kept with the read `key` for `runs`, taken out for a request; `None` where none are, or
    /// they were made for other runs (those are let go: a read keeps the runs of its last rule).
    fn take_runs(&self, key: &str, runs: &str) -> Option<KeptRuns> {
        let kept = self.kept.get(key)?.runs.borrow_mut().take()?;
        (kept.key == runs).then_some(kept)
    }

    /// Puts the runs a request judged back with the read `key`, for the next rule, without what that rule asked for
    /// itself.
    fn keep_runs(&self, key: &str, mut runs: KeptRuns) {
        runs.memos.iter_mut().for_each(Memo::forget_the_rule);
        if let Some(held) = self.kept.get(key) {
            *held.runs.borrow_mut() = Some(runs);
        }
    }

    /// Every path the reads this handle keeps asked of the disk, what was asked of it, and how many
    /// times (plan 0795): each once, however many rules and runs judged on the read.
    pub fn asked(&self) -> Vec<(std::path::PathBuf, crate::disk::Asked, u32)> {
        self.keys
            .iter()
            .filter_map(|key| self.kept.get(key))
            .flat_map(|held| held.reading.asked())
            .collect()
    }

    /// Lets the earliest reads go while they weigh more than the bound, never one the last request
    /// read: what it asked of the disk is read again the next time a rule asks for it.
    pub fn trim(&mut self) -> usize {
        let removed = self.kept.trim(self.bound);
        let kept = &self.kept;
        self.keys.retain(|key| kept.get(key).is_some());
        removed
    }
}

/// What a project is read with: the working directory, the `project()` call, every root, and the
/// Python that reads its files.
#[derive(Clone, Debug, PartialEq, Eq)]
struct HeldKey {
    cwd: String,
    root: String,
    script_dirs: Vec<String>,
    ignore: Vec<String>,
    roots: Vec<std::path::PathBuf>,
    version: PyVersion,
}

impl Held {
    /// The project `call` names, as [`project::load`] reads it, and its read: the one kept for what it
    /// is read with while every path it touched is as it was, else read again.
    fn project(
        &mut self,
        cwd: &str,
        call: &ProjectCall,
        roots: &[Root],
        version: PyVersion,
    ) -> Result<(std::sync::Arc<Project>, std::sync::Arc<Reading>, String), String> {
        let mut paths: Vec<std::path::PathBuf> = roots
            .iter()
            .map(|root| project::normal(&root.path))
            .collect();
        paths.sort();
        paths.dedup();
        let key = HeldKey {
            cwd: cwd.to_owned(),
            root: call.root.clone(),
            script_dirs: call.script_dirs.clone(),
            ignore: call.ignore.clone(),
            roots: paths,
            version,
        };
        let key = format!("{key:?}");
        if let Some(held) = self.kept.get(&key)
            && held.reading.holds()
        {
            let read = (
                std::sync::Arc::clone(&held.project),
                std::sync::Arc::clone(&held.reading),
                key.clone(),
            );
            // The read goes on as this rule asks of it, and so do the runs kept with it: weighed anew at the next
            // trim (bug 0718's rule).
            self.kept.grew(&key);
            return Ok(read);
        }
        // A read that does not hold is never handed out again: let go before the next is made, so that two reads of one
        // project are never held at once (bug 1085). Nothing is trusted by it that was not: it only ends what is kept.
        self.kept.let_go(&key);
        #[expect(
            clippy::disallowed_methods,
            reason = "the handle's own read: kept by its fingerprint in this map (plan 0795)"
        )]
        let reading = std::sync::Arc::new(Reading::new());
        self.reads += 1;
        let bounds = self.bounds;
        let project = std::sync::Arc::new(project::load_within(
            &reading, cwd, call, roots, version, bounds,
        )?);
        let held = HeldRead {
            project: std::sync::Arc::clone(&project),
            reading: std::sync::Arc::clone(&reading),
            runs: std::cell::RefCell::new(None),
        };
        self.kept.replace(key.clone(), held);
        self.keys.insert(key.clone());
        Ok((project, reading, key))
    }
}

/// `roots`, each once, `.` and `..` applied to its path, as the files' paths are compared with them.
fn each_once<'r>(roots: impl Iterator<Item = &'r Root>) -> Vec<Root> {
    let mut out: Vec<Root> = Vec::new();
    for root in roots {
        let path = project::normal(&root.path);
        if !out.iter().any(|seen| seen.path == path) {
            out.push(Root {
                path,
                reason: root.reason.clone(),
            });
        }
    }
    out
}

/// The rule a plan writes, and the project it reads in `cwd` as Python `version` reads it, the
/// request's `roots` (every run's, `shared`) and `runs` and its `environment` beside them; with a
/// resolver for each run (plan 0686, task 97), kept with the read for the rules after it (spike 0800),
/// and the read's key to put them back under; or why the rule is refused.
pub(crate) fn loaded(
    plan: &Value,
    cwd: &str,
    version: PyVersion,
    environment: &Environment,
    given: &Given<'_>,
    held: &mut Held,
) -> Result<(PyRule, std::sync::Arc<Project>, KeptRuns, String), String> {
    let &Given {
        words,
        shared,
        runs,
        install,
        ..
    } = given;
    let chain = plan["chain"].as_array().ok_or("a plan with no chain")?;
    let rule = read(chain, words)?;
    script_dirs_in_roots(&rule.project, shared, cwd)?;
    // The walk reads under every root of every run.
    let every: Vec<Root> = shared
        .iter()
        .chain(runs.into_iter().flatten().flat_map(|run| &run.roots))
        .cloned()
        .collect();
    let (project, reading, at) = held.project(cwd, &rule.project, &every, version)?;
    let root = project::normal(&project.root_path);
    // A run's folder is read as the files' paths are, so it is spelled as the working directory spells them.
    let real_root = reading.real_path(&root).unwrap_or_else(|| root.clone());
    for run in runs.into_iter().flatten() {
        // Through a link, or from outside the root to a folder under it: the files the walk keeps lie elsewhere.
        let real = reading.real_path(&run.folder);
        let by_another_path = match run.folder.strip_prefix(&root) {
            Ok(under) => real.is_some_and(|real| real != real_root.join(under)),
            Err(_) => real.is_some_and(|real| real.starts_with(&real_root)),
        };
        if !reading.is_dir(&run.folder) {
            return Err(format!(
                "the request's run of `{}` ({}) is no folder: the host derives the runs from folders that are there",
                run.shown, run.reason
            ));
        }
        if by_another_path {
            return Err(format!(
                "the request's run of `{}` ({}) lies under the project's root by another path: send it as the working directory spells it",
                run.shown, run.reason
            ));
        }
    }
    // What one rule's names need of the standard library is the rule's ([`KeptRuns::modules`]): no run
    // keeps it, so the runs of rules of other names are one.
    // So is what the interpreter says of its classes, by which the runs keep what they keep beside (`Reads::Python`).
    let compiled_classes = &environment.compiled_classes;
    let environment = Environment {
        named_stdlib_modules: std::collections::BTreeMap::new(),
        compiled_classes: std::collections::BTreeMap::new(),
        ..environment.clone()
    };
    let key = format!("{environment:?} {shared:?} {runs:?} {version:?} {words:?} {install:?}");
    if let Some(mut kept) = held.take_runs(&at, &key) {
        if !compiled_classes.is_empty() && kept.compiled_classes != *compiled_classes {
            kept.memos.iter_mut().for_each(Memo::forget_the_compiled);
            kept.compiled_classes.clone_from(compiled_classes);
        }
        return Ok((rule, project, kept, at));
    }
    let real = |path: &String| {
        let path = root.join(path);
        reading.real_path(&path).unwrap_or(path)
    };
    let files = project.files.iter().map(|file| &file.path);
    let walked = files.chain(&project.ignored).chain(&project.others);
    let walked: std::collections::BTreeSet<_> = walked.map(real).collect();
    // Compared with the files' paths, so `.` and `..` are applied to both.
    let resolver = |roots: Vec<Root>| {
        let reading = std::sync::Arc::clone(&reading);
        Resolver::new(reading, environment.clone(), roots, version).of_the_project(walked.clone())
    };
    let judging = match runs {
        None => vec![Judging {
            folder: None,
            shown: ".".to_owned(),
            resolver: resolver(each_once(shared.iter())),
            own: Vec::new(),
        }],
        Some(runs) => runs
            .iter()
            .map(|run| Judging {
                folder: Some(run.folder.clone()),
                shown: run.shown.clone(),
                resolver: resolver(each_once(shared.iter().chain(&run.roots))),
                own: run
                    .roots
                    .iter()
                    .map(|root| project::normal(&root.path))
                    .collect(),
            })
            .collect(),
    };
    let owners = Owners::of(&project, &judging)?;
    let memos = judging
        .iter()
        .map(|run| Memo::new(&project, &run.resolver))
        .collect();
    held.runs_made += 1;
    let kept = KeptRuns {
        key,
        runs: judging,
        owners,
        memos,
        compiled_classes: compiled_classes.clone(),
        environment: OnceCell::new(),
    };
    Ok((rule, project, kept, at))
}

/// What the seam answers for an eess-py rule, and, where it judged the rule, the rule and its receipt
/// as collected: the rule cases hand those to the kernel's terminal for the verdict, so they replay
/// the request the seam reads and rebuild nothing of its answer.
#[derive(Debug)]
pub struct RuleAnswer {
    /// The answer line: `eess-dialect-rule-said`, or `{"judged": false, "reason"}`.
    pub said: Value,
    /// The rule, its receipt before the filters, and the project it was judged on, whose read the terminal's waivers
    /// are read from (task 44).
    pub judged: Option<(PyRule, CollectResult, std::sync::Arc<Project>)>,
    /// What a rule's verdict rests on (plan 0686, task 42), for its terminal and its run to say; none of a selection.
    pub notes: Vec<Note>,
}

/// What a rule request gives beside its plan and its environment: the roots every run shares, the
/// runs of pytest (plan 0686, task 97), and what the caller declared of them.
pub(crate) struct Given<'r> {
    /// The words its findings are said in, its host's (plan 0686, task 43).
    pub(crate) words: &'r Words,
    pub(crate) shared: &'r [Root],
    pub(crate) runs: Option<&'r [Run]>,
    pub(crate) declared: Option<&'r Value>,
    /// The command that installs every package of the project, where its host knows one.
    pub(crate) install: Option<&'r str>,
}

/// The seam's answer to `{"op": "rule", "plan": {"chain"}, "environment", "roots", "runs"?}` in the working
/// directory `cwd`: the environment, its Python and the roots read as `request` reads them, then the
/// plan judged. `Err`: a request whose environment or roots are not one, which the seam turns away
/// for its shape; a Python eess-py does not read is an answer, refused by name.
pub fn rule_request(
    request: &serde_json::Map<String, Value>,
    select: bool,
    cwd: &str,
) -> Result<RuleAnswer, String> {
    rule_request_held(request, select, cwd, &mut Held::default())
}

/// [`rule_request`] on a handle that keeps the projects it read in `held` (plan 0686, task 56).
pub fn rule_request_held(
    request: &serde_json::Map<String, Value>,
    select: bool,
    cwd: &str,
    held: &mut Held,
) -> Result<RuleAnswer, String> {
    rule_request_with(request, select, cwd, held, &mut None)
}

/// [`rule_request_held`] with the `host` that what the rule's author wrote is called back on (task 58).
pub fn rule_request_with(
    request: &serde_json::Map<String, Value>,
    select: bool,
    cwd: &str,
    held: &mut Held,
    host: &mut Option<&mut Host<'_>>,
) -> Result<RuleAnswer, String> {
    let plan = request.get("plan").unwrap_or(&Value::Null);
    let sent = request.get("environment");
    let environment = crate::request::environment_of_a_rule(sent, plan, cwd)?;
    let roots = crate::request::roots(request.get("roots"), std::path::Path::new(cwd))?;
    let runs = crate::request::runs(request.get("runs"), std::path::Path::new(cwd))?;
    let declared = crate::request::declared(request.get("declared"))?;
    let words = crate::plan::words_of(request.get("host"))?;
    let given = Given {
        words: &words,
        shared: &roots,
        runs: runs.as_deref(),
        declared: declared.as_ref(),
        install: crate::request::install(request.get("install"))?,
    };
    let answer = match crate::request::version(request.get("environment"))? {
        Ok(version) => {
            let on = (&mut *held, host);
            answered(plan, select, cwd, version, &environment, &given, on)
        }
        Err(refused) => RuleAnswer {
            said: stopped_answer(Stopped::Refused(refused)),
            judged: None,
            notes: Vec::new(),
        },
    };
    // Between requests, the reads kept weigh at most the bound: the earliest go first, never one this
    // request read or asked of (it arrived again, `BoundedMap::grew`).
    held.trim();
    Ok(answer)
}

/// The answer to a plan judged in `cwd` as Python `version` reads it, the request's `roots` beside
/// it: `{"judged": true, …}`, the evidenced receipt before the filters, or with `select` the elements
/// selected, with `leftOut` beside either; or `{"judged": false, "reason"}` for a rule it does not read,
/// and a selection `.select()` cannot hand back (ADR-021 clause 6).
fn answered(
    plan: &Value,
    select: bool,
    cwd: &str,
    version: PyVersion,
    environment: &Environment,
    given: &Given<'_>,
    (held, host): (&mut Held, &mut Option<&mut Host<'_>>),
) -> RuleAnswer {
    let mut answer = || -> Result<RuleAnswer, Stopped> {
        let (rule, project, kept, at) =
            loaded(plan, cwd, version, environment, given, held).map_err(Stopped::Refused)?;
        let of = (select, &mut *host);
        let with = (version, given.install);
        let said = judged_on(&rule, &project, &kept, of, with, environment);
        held.keep_runs(&at, kept);
        let (mut said, judged) = said?;
        let mut notes = Vec::new();
        let judged = judged.map(|(collected, rests)| {
            let contradicted = given.declared.and_then(crate::request::contradicted);
            notes.extend(contradicted.map(|text| Note {
                warns: true,
                ..Note::says(text)
            }));
            notes.extend(rests);
            (rule, collected, std::sync::Arc::clone(&project))
        });
        if !project.left_out.is_empty() {
            said["leftOut"] = json!(project.left_out);
        }
        if let Some(declared) = given.declared {
            said["declared"] = declared.clone();
        }
        Ok(RuleAnswer {
            said,
            judged,
            notes,
        })
    };
    answer().unwrap_or_else(|stopped| RuleAnswer {
        said: stopped_answer(match stopped {
            Stopped::Refused(why) => Stopped::Refused(why_refused(plan, given.words, why)),
            threw @ Stopped::Threw(_) => threw,
        }),
        judged: None,
        notes: Vec::new(),
    })
}

/// What `rule` says of `project` in the runs `kept`, with `environment`'s names of the standard library: the
/// evidenced receipt and what was collected, or with `select` the elements selected.
fn judged_on(
    rule: &PyRule,
    project: &Project,
    kept: &KeptRuns,
    (select, host): (bool, &mut Option<&mut Host<'_>>),
    (version, install): (PyVersion, Option<&str>),
    environment: &Environment,
) -> Result<(Value, Option<Collected>), Stopped> {
    let modules = kept.modules(project, (version, &rule.words), environment);
    if select {
        let answers = rule.ask_predicates(project, &modules, &kept.owners, host)?;
        let selected = rule.selection(project, &modules, &kept.owners, &answers);
        return Ok((selected.map_err(Stopped::Refused)?, None));
    }
    let (collected, of_the_rule) = rule.collect(project, &modules, &kept.owners, host)?;
    let receipt = terminal::evidenced(&rule.terminal(), collected.clone());
    let mut rests = kept.rests(project, &modules, environment, (version, install));
    rests.extend(of_the_rule);
    Ok((receipt_answer(&receipt), Some((collected, rests))))
}

/// The folder a report shows its paths from: where its reader stands (`reportFrom`), where that is another folder than
/// `cwd`, which the request is read from. A project is of the folder it was made in, and its process may have moved (bug 0965).
pub fn report_from<'r>(
    request: &'r serde_json::Map<String, Value>,
    cwd: &'r str,
) -> Result<&'r str, String> {
    match request.get("reportFrom") {
        None => Ok(cwd),
        Some(Value::String(from)) if std::path::Path::new(from).is_absolute() => Ok(from),
        Some(other) => Err(format!(
            "a `reportFrom` that is not an absolute path: {other}"
        )),
    }
}

/// What the kernel's terminal `terminal` (`check`, `warn` or `violations`) says of a rule eess-py judged
/// (plan 0686, task 56): the receipt evidenced and filtered by the rule's own `.excluding()`, each write
/// the terminal made in order, and either what it returned (`violations`: the findings left, and the
/// evidence; `check` and `warn`: no finding, as the kernel's own `terminal` answers them) or what it threw
/// (`check` and `warn`: the findings and the reason, and the evidence where what it throws is the receipt
/// itself). One of the two is there, so a host takes no answer that lacks both for a pass. It raises what is
/// thrown and writes nothing of its own: the report is the kernel's. `Err`: a terminal that is none of the three.
///
/// The waivers are the project's, read from the comments its read holds ([`crate::waivers`], task 44): the file a
/// finding is judged on is the file that waives it, and the disk is not read again. The report shows a path from `from`
/// ([`report_from`]).
pub fn terminal_answer(
    rule: &PyRule,
    collected: CollectResult,
    (terminal, project, notes): (&str, &Project, &[Note]),
    format: eess_kernel::report::OutputFormat,
    from: &str,
) -> Result<Value, String> {
    use eess_kernel::filters::{Flavor, Sight, apply_filters_with};
    use eess_kernel::session::Session;
    use eess_kernel::violation::host_answer;
    let facts = rule.terminal();
    let ctx = terminal::filter_context(&facts, rule.steps.exclusions.clone());
    // An exclusion that waives nothing is the kernel's notice, as in every dialect (`filters.rs`), and no finding of
    // eess-py's own: the same rule gives the same verdict in each. Whether it should fail is ADR-018's question.
    let receipt = terminal::evidenced(&facts, collected);
    let options = terminal::CheckOptions::format(format);
    let mut session = Session::new(from.to_owned());
    session.writes_only();
    // What a waiver is written in, as each suppression the run's notice counts names it (plan 0686, task 43).
    session.words = rule.words.clone();
    // What the verdict rests on: in a JSON report, and beside any other that shows a finding (task 42).
    notes.iter().for_each(|note| session.note(note.clone()));
    let mut waivers = crate::waivers::HeldWaivers::of(project);
    let ended = match terminal {
        "violations" => {
            let evidence = receipt.evidence;
            let sight = Sight::of(evidence.as_ref());
            let filtered = apply_filters_with(
                &mut session,
                receipt.violations,
                &ctx,
                &mut waivers,
                (Flavor::KERNEL, &sight),
                None,
            );
            Ok((filtered.kept, Some(evidence)))
        }
        "check" => terminal::execute_check(&mut session, receipt, &ctx, &mut waivers, &options)
            .map(|()| (Vec::new(), None)),
        "warn" => {
            terminal::execute_warn_receipt(&mut session, receipt, &ctx, &mut waivers, &options)
                .map(|()| (Vec::new(), None))
        }
        other => {
            return Err(format!(
                "`terminal` is {other:?}: a rule's terminal is \"check\", \"warn\" or \"violations\""
            ));
        }
    };
    let mut writes = session.take_writes();
    if ended.is_err() || terminal == "warn" && !writes.is_empty() {
        session.say_notes(format);
        // With what was found, for a host warns each write by itself.
        for (stream, text) in session.take_writes() {
            match writes.last_mut() {
                Some((of, report)) if *of == stream => report.push_str(&text),
                _ => writes.push((stream, text)),
            }
        }
    }
    let writes: Vec<Value> = writes
        .into_iter()
        .map(|(stream, text)| json!([stream, text]))
        .collect();
    let listed = |found: &[Violation]| found.iter().map(host_answer).collect::<Vec<_>>();
    // What comments waived, each `{ruleId, file}`, for the run that ends a command to take in (the seam's `state` op,
    // `record`), as eess-ts's terminals record theirs on the run's handle: its report counts them (task 44).
    Ok(json!({
        "judged": true,
        "terminal": terminal,
        "writes": writes,
        // Each with the waivers that made it, for the run to fold what another rule of the id says of them (ADR-028).
        // What its comments waived, and the entries of `.excluding()` it used: the run folds another rule of its id by them.
        "suppressions": session.comment_suppressions().iter().map(eess_kernel::session::Suppression::relayed)
            .chain(session.used_exclusions_relayed()).collect::<Vec<_>>(),
        "result": ended.as_ref().ok().map(|(found, evidence)| json!({ "violations": listed(found), "evidence": evidence })),
        "threw": ended.as_ref().err().map(|error| json!({ "violations": listed(&error.violations), "reason": error.reason, "evidence": error.evidence })),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiled::Compiled;
    use crate::plan::tests::{chain, step};
    use crate::request::tests::bare_environment;
    use eess_kernel::words::TYPESCRIPT;

    /// Plan 0795 (the architecture review of #396, its F1): a held read grows after it is kept, as
    /// rules ask more of it; each hit announces it to the bounded map, so the next trim weighs it anew
    /// and lets the earlier read go, never the one the request asked of. Unannounced, the map would
    /// stay over its bound until another project arrived (bug 0718's rule).
    #[test]
    fn a_held_read_that_grew_is_weighed_anew_and_the_earlier_let_go() {
        let dir = two_projects("held-grew");
        let cwd = dir.to_string_lossy().into_owned();
        let call = |root: &str| ProjectCall {
            root: root.to_owned(),
            script_dirs: Vec::new(),
            ignore: Vec::new(),
            words: TYPESCRIPT,
        };
        let (one, two) = (call("one"), call("two"));
        let weigh = |c: &ProjectCall| {
            let mut held = Held::default();
            held.project(&cwd, c, &[], PyVersion::Py312)
                .unwrap()
                .1
                .weight()
        };
        let mut held = Held::bounded(weigh(&one) + weigh(&two) + 1_000);
        let kept = |held: &Held, root: &str| reads_under(held, &dir.join(root));
        held.project(&cwd, &one, &[], PyVersion::Py312).unwrap();
        held.trim();
        held.project(&cwd, &two, &[], PyVersion::Py312).unwrap();
        held.trim();
        assert!(
            kept(&held, "one") && kept(&held, "two"),
            "both within the bound"
        );
        // A rule asks more of the first project's read: it grows past the bound.
        let (_, reading, _) = held.project(&cwd, &one, &[], PyVersion::Py312).unwrap();
        for at in 0..200 {
            // Under a folder the read never listed, so each is asked of the door and recorded.
            let _ = reading.kind(&dir.join("unlisted").join(format!("asked_{at}.py")));
        }
        assert_eq!(
            held.trim(),
            1,
            "the map is walked, and the earlier read let go"
        );
        assert!(kept(&held, "one") && !kept(&held, "two"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The runs kept with a held read weigh with it (spike 0800, and the enforcement review of its build, F3): a rule that
    /// makes the runs of one project keep more answers, its read unchanged, is weighed anew at the next trim through the
    /// read's own announcement (`BoundedMap::grew`), and the earlier project is let go, never the one the rule asked of.
    #[test]
    fn runs_that_grew_with_a_held_read_are_weighed_with_it_and_the_earlier_let_go() {
        let dir = two_projects("runs-grew");
        let environment = with_os();
        let rule = |names: Vec<String>| {
            let targets = json!([{ "chain": [step("modulesNamed", json!(names))] }]);
            let steps = [step("should", json!([])), step("notImport", targets)];
            json!({ "chain": chain("modules", json!(steps)) })
        };
        let ask = |held: &mut Held, root: &str, plan: &Value| {
            let roots = [Root {
                path: dir.join(root),
                reason: "the test's".to_owned(),
            }];
            let cwd = dir.join(root).to_string_lossy().into_owned();
            let said = answered(
                plan,
                false,
                &cwd,
                PyVersion::Py312,
                &environment,
                &given(&roots),
                (held, &mut None),
            );
            assert_eq!(said.said["judged"], true, "{}", said.said);
            held.trim()
        };
        let weight = |held: &Held| -> usize {
            let kept = held.keys.iter().filter_map(|key| held.kept.get(key));
            kept.map(HeldRead::weight).sum()
        };
        let few = rule(vec!["n0".to_owned()]);
        let many = rule((0..300).map(|at| format!("n{at}")).collect());
        let alone = |root: &str| {
            let mut held = Held::default();
            ask(&mut held, root, &few);
            weight(&held)
        };
        let mut held = Held::bounded(alone("one") + alone("two") + 1_000);
        let read = |held: &Held, root: &str| reads_under(held, &dir.join(root));
        assert_eq!(ask(&mut held, "one", &few) + ask(&mut held, "two", &few), 0);
        assert!(
            read(&held, "one") && read(&held, "two"),
            "both within the bound"
        );
        let read_weighs = |held: &Held| -> usize {
            let one = format!("{:?}", dir.join("one").to_string_lossy());
            let kept = held.keys.iter().filter(|key| key.contains(&one));
            kept.filter_map(|key| held.kept.get(key))
                .map(|held| held.reading.weight())
                .sum()
        };
        let before = read_weighs(&held);
        // The first project's runs find 300 names more, and its read weighs what it did.
        assert_eq!(ask(&mut held, "one", &many), 1, "the earlier read let go");
        assert_eq!(
            read_weighs(&held),
            before,
            "the read grew: the runs' share is not what is weighed"
        );
        assert!(read(&held, "one") && !read(&held, "two"));
        assert_eq!(held.runs_made(), 2, "the runs of each project made once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What an author's function was not asked about is not known, as a predicate and as a condition, of a function and of a call: nothing
    /// here leaves one unasked, and what did would be red, never passed over (plan 0686, task 58). So is an element that has no record to
    /// be asked by, a module here, should `satisfy()` ever be read on its subject.
    #[test]
    fn what_an_authors_function_was_not_asked_about_is_not_known() {
        let dir = two_projects("not-asked");
        std::fs::write(dir.join("one/a.py"), "def one(): ...\n\n\none()\n").unwrap();
        let steps = json!([
            step(
                "satisfy",
                json!([{ "host": 0, "as": "predicate", "description": "are short" }])
            ),
            step("should", json!([])),
            step(
                "satisfy",
                json!([{ "host": 1, "as": "condition", "description": "be new", "each": "is old" }])
            ),
        ]);
        let cwd = dir.join("one").to_string_lossy().into_owned();
        let environment = crate::request::environment(Some(&bare_environment()), &cwd).unwrap();
        let mut held = Held::default();
        let mut load = |plan: Vec<Value>| {
            let plan = json!({ "chain": plan });
            let version = PyVersion::Py312;
            loaded(&plan, &cwd, version, &environment, &given(&[]), &mut held).unwrap()
        };
        let (rule, project, kept, _) = load(chain("functions", steps));
        let holds = json!([step("should", json!([])), step("notCall", json!(["eval"]))]);
        let (of_calls, ..) = load(chain("calls", holds));
        let holds = json!([step("should", json!([])), step("beFreeOfCycles", json!([]))]);
        let (of_modules, ..) = load(chain("modules", holds));
        let _ = std::fs::remove_dir_all(&dir);
        let modules = kept.modules(&project, (PyVersion::Py312, &TYPESCRIPT), &environment);
        let answers = Answers::default();
        let by_hand = ByHand {
            written: rule.by_hand(Kind::Filter).next().unwrap(),
            answers: &answers,
            modules: &modules[0],
        };
        let said = |causes: Vec<Undecided>| -> Vec<(String, u32, String)> {
            let causes = causes.into_iter();
            causes
                .map(|cause| (cause.element, cause.line, cause.message))
                .collect()
        };
        let condition = rule.by_hand(Kind::Condition).next().unwrap();
        for (of, name, line) in [
            (&rule, "one", 1),
            (&of_calls, "one", 4),
            (&of_modules, "a.py", 1),
        ] {
            let elements = of.elements(&project).unwrap();
            assert_eq!(elements.len(), 1);
            let not_asked = |description: &str| {
                let said = format!("\"{description}\" was not asked about `{name}`");
                vec![(name.to_owned(), line, said)]
            };
            assert!(!by_hand.test(&elements[0]));
            assert_eq!(
                said(by_hand.undecided(&elements[0])),
                not_asked("are short")
            );
            let judged = rule.evaluate_written(condition, &elements, &answers, &modules[0]);
            assert!(judged.violations.is_empty());
            assert_eq!(said(judged.causes), not_asked("be new"));
        }
    }

    /// Bug 0934: which root a file is of is asked for each of its imports and each name taken of it, and what holds a module is
    /// asked for each name. Both were looked for in every root, of which pytest makes one for each test folder without an
    /// `__init__.py`, so a project cost its imports and its names times its roots. A rule asks as many folders with sixty
    /// roots as with one, where the others hold nothing of what it asks for.
    #[test]
    fn a_root_that_holds_nothing_of_what_a_rule_asks_for_costs_it_nothing() {
        let dir = std::env::temp_dir().join(format!("eess-py-many-roots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        let each = |line: fn(usize) -> String| (0..40).map(line).collect::<String>();
        let core = each(|at| format!("def f{at}(x):\n    return len(x)\n"));
        std::fs::write(dir.join("app/core.py"), core).unwrap();
        let api = each(|at| format!("from app.core import f{at}\n"));
        std::fs::write(dir.join("app/api.py"), api).unwrap();
        let folders: Vec<String> = (0..60).map(|at| format!("tests/t{at}")).collect();
        for folder in &folders {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        let named = json!([{ "chain": [step("modulesNamed", json!(["app.core"]))] }]);
        let steps = [step("should", json!([])), step("notImport", named)];
        let plan = json!({ "chain": chain("modules", json!(steps)) });
        let ask = |folders: &[String]| {
            let given = folders.iter().map(String::as_str);
            let roots: Vec<Root> = std::iter::once("")
                .chain(given)
                .flat_map(|folder| root_at(&dir.join(folder)))
                .collect();
            let before = crate::resolve::FOLDERS_ASKED.get();
            let said = findings(&plan, &dir, &roots, &of_os(true));
            (said, crate::resolve::FOLDERS_ASKED.get() - before)
        };
        let (few, many) = (ask(&folders[..1]), ask(&folders));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(few.0["findings"].as_array().map(Vec::len), Some(40));
        assert_eq!(few.0, many.0);
        assert!(few.1 > 40, "asked for each import, or this counts nothing");
        assert_eq!(few.1, many.1, "more roots, and more to compare");
    }

    /// Two projects, `one` and `two`, each a module that imports `os`, in a folder of the test's `name`, settled so that a
    /// read of either is kept.
    fn two_projects(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("eess-py-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for file in ["one/a.py", "two/b.py"] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), "import os\n").unwrap();
        }
        std::thread::sleep(eess_kernel::stamp::RACY + std::time::Duration::from_millis(200));
        dir
    }

    /// Whether `held` keeps a read that asked of what lies under `folder`.
    fn reads_under(held: &Held, folder: &std::path::Path) -> bool {
        held.asked()
            .iter()
            .any(|(path, _, _)| path.starts_with(folder))
    }

    /// The test's one root, `dir`.
    fn root_at(dir: &std::path::Path) -> [Root; 1] {
        [Root {
            path: dir.to_path_buf(),
            reason: "the test's".to_owned(),
        }]
    }

    /// An environment whose standard library is `os`, built in where `built_in`.
    fn of_os(built_in: bool) -> Environment {
        let os = || ["os".to_owned()].into();
        Environment {
            stdlib_module_names: os(),
            builtin_module_names: if built_in { os() } else { Default::default() },
            ..Environment::default()
        }
    }

    /// A request's roots, and no runs: one run of every file.
    fn given(roots: &[Root]) -> Given<'_> {
        Given {
            words: &TYPESCRIPT,
            shared: roots,
            runs: None,
            declared: None,
            install: None,
        }
    }

    /// Python's `os`, a module of the standard library built in, with its `getenv` named.
    fn with_os() -> Environment {
        Environment {
            stdlib_module_names: ["os".to_owned()].into(),
            builtin_module_names: ["os".to_owned()].into(),
            named_stdlib_modules: [("os".to_owned(), Some(["getenv".to_owned()].into()))].into(),
            ..Environment::default()
        }
    }

    /// The findings of `plan` over `roots` in the folder `dir`, as Python 3.12 reads it in `environment`.
    fn findings(
        plan: &Value,
        dir: &std::path::Path,
        roots: &[Root],
        environment: &Environment,
    ) -> Value {
        let cwd = dir.to_string_lossy();
        answered(
            plan,
            false,
            &cwd,
            PyVersion::Py312,
            environment,
            &given(roots),
            (&mut Held::default(), &mut None),
        )
        .said
    }

    /// A finding's file from `dir`, where it lies in it: a finding names its file by its absolute path (bug 0788).
    fn from_dir(dir: &std::path::Path, finding: &Value) -> String {
        let file = finding["file"].as_str().unwrap();
        let dir = format!("{}/", dir.to_string_lossy());
        file.strip_prefix(&dir).unwrap_or(file).to_owned()
    }

    /// Whether `finding`'s message has `words` in it.
    fn says(finding: &Value, words: &str) -> bool {
        finding["message"].as_str().unwrap().contains(words)
    }

    /// A rule over a project of `files` in a folder of its own, `locked` unreadable while it is judged.
    /// Run as root, a folder of mode 000 can be read, so this fails rather than pass unseen.
    #[cfg(unix)]
    fn over_a_locked_folder(name: &str, options: Value, steps: Value, select: bool) -> Value {
        over_a_folder(name, true, &[], options, steps, select)
    }

    /// [`over_a_locked_folder`], with `more` files in the project, its folder unreadable where `locked`.
    #[cfg(unix)]
    fn over_a_folder(
        name: &str,
        locked: bool,
        more: &[(&str, &str)],
        options: Value,
        steps: Value,
        select: bool,
    ) -> Value {
        use std::os::unix::fs::PermissionsExt;
        let dir =
            std::env::temp_dir().join(format!("eess-py-locked-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let own = [("app/a.py", "import os\n"), ("app/locked/b.py", "")];
        for (file, text) in own.iter().chain(more) {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
        let folder = dir.join("app/locked");
        let mode = if locked { 0o000 } else { 0o755 };
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).unwrap();
        let readable_anyway = locked && std::fs::read_dir(&folder).is_ok();
        let mut chain = chain("modules", steps);
        chain[0]["args"][0]["chain"][0]["args"][0] = options;
        let roots = root_at(&dir);
        let environment = of_os(false);
        let plan = json!({ "chain": chain });
        let cwd = dir.to_string_lossy();
        let answer = answered(
            &plan,
            select,
            &cwd,
            PyVersion::Py312,
            &environment,
            &given(&roots),
            (&mut Held::default(), &mut None),
        );
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            !readable_anyway,
            "a folder of mode 000 can be read here (run as root?): this test cannot see the cause"
        );
        answer.said
    }

    /// A finding names its file by its absolute path, as eess-md's and eess-ts's do, so the kernel's diff filter, which
    /// reads the changed files as absolute paths (`diff_aware.rs`), keeps a finding of a file that changed: named from the
    /// working directory, every eess-py finding was dropped from a `--changed` run, which then went green (bug 0788).
    #[test]
    fn the_kernels_diff_filter_keeps_a_finding_of_a_file_that_changed() {
        use eess_kernel::diff_aware::DiffFilter;
        let dir = std::env::temp_dir().join(format!("eess-py-diff-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::write(dir.join("app/a.py"), "import os\n").unwrap();
        std::fs::write(dir.join("app/b.py"), "import os\n").unwrap();
        let os = json!({ "chain": [step("modulesNamed", json!(["os"]))] });
        let steps = json!(app_should_not_import(os));
        let plan = json!({ "chain": chain("modules", steps) });
        let roots = [Root {
            path: dir.clone(),
            reason: "the test's".to_owned(),
        }];
        let cwd = dir.to_string_lossy().into_owned();
        let answer = answered(
            &plan,
            false,
            &cwd,
            PyVersion::Py312,
            &with_os(),
            &given(&roots),
            (&mut Held::default(), &mut None),
        );
        let _ = std::fs::remove_dir_all(&dir);
        let (_, collected, _) = answer.judged.unwrap();
        assert_eq!(collected.violations.len(), 2, "{}", answer.said);
        // `git diff` names `app/a.py` changed; the kernel reads it from the working directory.
        let changed = [eess_kernel::paths::resolve(&cwd, "app/a.py")].into();
        let kept = DiffFilter::new(Some(changed), "main").filter_to_changed(collected.violations);
        let files: Vec<&str> = kept.iter().map(|v| v.file.as_str()).collect();
        let a = format!("{cwd}/app/a.py");
        assert_eq!(files, [a.as_str()], "{}", answer.said);
    }

    /// The steps that ask `condition` of `gone_user.py`.
    fn of_the_user(condition: &str, args: Value) -> Value {
        let user = step("resideIn", json!(["gone_user.py"]));
        json!([user, step("should", json!([])), step(condition, args)])
    }

    /// The steps that forbid `gone_user.py` the standard library and declare `gone` missing.
    fn no_stdlib_with_gone_declared() -> Value {
        let stdlib = json!({ "chain": [step("stdlib", json!([]))] });
        let mut declared = of_the_user("notImport", json!([stdlib]));
        let steps = declared.as_array_mut().unwrap();
        steps.push(step("expectMissing", json!(["gone"])));
        declared
    }

    /// Asks `steps` of a module that imports `gone`, which nothing holds, in a project read whole and in one with a folder
    /// that cannot be read: nothing is found in the first, and the import's cause alone in the second.
    #[cfg(unix)]
    fn a_cause_only_where_a_folder_is_not_read(projects: [&str; 2], steps: &Value) {
        let more = [("gone_user.py", "import gone\n")];
        for (name, locked, causes) in [(projects[0], false, 0), (projects[1], true, 1)] {
            let said = over_a_folder(name, locked, &more, json!({}), steps.clone(), false);
            let found = said["findings"].as_array().unwrap();
            assert_eq!(found.len(), causes, "{name}: {said}");
            let gone = |finding: &Value| {
                let message = finding["message"].as_str().unwrap();
                message.starts_with("what `import gone` imports is not known")
            };
            assert!(found.iter().all(gone), "{name}: {said}");
        }
    }

    /// An import that nothing holds is settled by its name only where every folder of the project was read: one
    /// that was not may hold a file of that name (question 1 of plan 0686's task 37, its third condition).
    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_read_may_hold_what_an_import_names() {
        let os = json!({ "chain": [step("modulesNamed", json!(["os"]))] });
        let forbids_os = of_the_user("notImport", json!([os]));
        a_cause_only_where_a_folder_is_not_read(["settled", "not-settled"], &forbids_os);
    }

    /// A declaration that an import is missing rests on nothing of the project's bearing the name, which is known only where
    /// every folder was read: over one that was not, it settles nothing, and the import's cause stays (plan 0686, task 92;
    /// spike 1048). No fixture can hold a folder that cannot be read.
    #[cfg(unix)]
    #[test]
    fn a_declared_import_is_not_settled_over_a_folder_that_cannot_be_read() {
        let declared = no_stdlib_with_gone_declared();
        a_cause_only_where_a_folder_is_not_read(["declared", "declared-not-read"], &declared);
    }

    /// A file in a folder of packages is none of the project's, so it does not contradict a declaration that its name is missing:
    /// the import is settled by the declaration. No fixture can hold this: git stores no `node_modules`.
    #[cfg(unix)]
    #[test]
    fn what_is_installed_in_the_tree_does_not_contradict_a_declaration() {
        let declared = no_stdlib_with_gone_declared();
        let more = [
            ("gone_user.py", "import gone\n"),
            ("app/node_modules/x/gone.py", ""),
        ];
        let said = over_a_folder("declared-store", false, &more, json!({}), declared, false);
        assert_eq!(said["findings"], json!([]), "{said}");
    }

    /// What lies in a folder of packages, or among a version control's own files, is none of the project's, so an import that
    /// nothing holds is settled whatever is there, for a rule of imports and one of cycles; what Python compiled is of a
    /// module the project has, or had. No fixture can hold these: git stores none of them.
    #[cfg(unix)]
    #[test]
    fn what_is_installed_in_the_tree_or_a_version_controls_says_nothing_of_an_import() {
        let os = json!({ "chain": [step("modulesNamed", json!(["os"]))] });
        let forbids_os = of_the_user("notImport", json!([os]));
        let no_cycle = of_the_user("beFreeOfCycles", json!([]));
        for (name, path, causes) in [
            ("store", "app/node_modules/x/gone.py", [0, 0]),
            ("inner-store", ".tools/node_modules/x/gone.py", [0, 0]),
            ("git", ".git/refs/heads/gone.py", [0, 0]),
            ("hg", ".hg/gone.py", [0, 0]),
            ("jj", ".jj/gone.py", [0, 0]),
            ("svn", "app/.svn/gone.py", [0, 0]),
            ("hook", ".githooks/gone.py", [1, 1]),
            // A package's module is imported by its full name, so no cycle goes by it.
            (
                "package",
                "app/node_modules/__init__.py|app/node_modules/gone.py",
                [1, 0],
            ),
        ] {
            let mut more = vec![
                ("gone_user.py", "import gone\n"),
                ("back.py", "import gone_user\n"),
            ];
            more.extend(path.split('|').map(|path| (path, "import back\n")));
            let rules = [("imports", &forbids_os), ("cycles", &no_cycle)];
            for ((rule, steps), causes) in rules.into_iter().zip(causes) {
                let project = format!("{name}-{rule}");
                let said = over_a_folder(&project, false, &more, json!({}), steps.clone(), false);
                let found = said["findings"].as_array().unwrap().len();
                assert_eq!(found, causes, "{project}: {said}");
            }
        }
        let compiled = [
            ("gone_user.py", "import gone\n"),
            ("app/__pycache__/gone.cpython-312.pyc", ""),
        ];
        let said = over_a_folder("compiled", false, &compiled, json!({}), forbids_os, false);
        assert_eq!(said["findings"].as_array().unwrap().len(), 1, "{said}");
    }

    /// A module that nothing finds may lie in a folder that cannot be read, and may then be on a cycle.
    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_read_may_hold_what_closes_a_cycle() {
        let no_cycle = of_the_user("beFreeOfCycles", json!([]));
        let more = [
            ("gone_user.py", "import gone\n"),
            ("back.py", "import gone_user\n"),
        ];
        for (name, locked, causes) in [("shut-read", false, 0), ("shut", true, 1)] {
            let said = over_a_folder(name, locked, &more, json!({}), no_cycle.clone(), false);
            assert_eq!(
                said["findings"].as_array().unwrap().len(),
                causes,
                "{name}: {said}"
            );
        }
    }

    /// Where an answer turns on more names than the orders of the roots are tried for, each condition says so: running
    /// out is a finding, never a pass (ADR-016).
    #[test]
    fn what_turns_on_too_many_orders_of_the_roots_is_a_cause_of_each_condition() {
        let dir = std::env::temp_dir().join(format!("eess-py-many-roots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut roots = Vec::new();
        for root in ["a", "b", "c", "d"] {
            let write = |file: &str, text: &str| {
                std::fs::create_dir_all(dir.join(root)).unwrap();
                std::fs::write(dir.join(root).join(file), text).unwrap();
            };
            write("x.py", "from y import *\n");
            write("y.py", "from z import *\n");
            write("z.py", "import back\n");
            roots.push(Root {
                path: dir.join(root),
                reason: "the test's".to_owned(),
            });
        }
        std::fs::write(
            dir.join("a/uses.py"),
            "from x import getenv as g\n\ng('A')\n",
        )
        .unwrap();
        std::fs::write(dir.join("a/back.py"), "import uses\n").unwrap();
        let nothing = json!([{ "chain": [step("modulesNamed", json!(["os"]))] }]);
        for (subject, condition, args) in [
            ("modules", "notImport", nothing),
            ("modules", "beFreeOfCycles", json!([])),
            ("calls", "notCall", json!(["os.getenv"])),
        ] {
            let steps = json!([
                step("resideIn", json!(["a/uses.py"])),
                step("should", json!([])),
                step(condition, args)
            ]);
            let plan = json!({ "chain": chain(subject, steps) });
            let answer = findings(&plan, &dir, &roots, &with_os());
            let found = answer["findings"].as_array().unwrap();
            let cut = |finding: &Value| says(finding, "too many roots hold modules of one name");
            assert!(found.first().is_some_and(cut), "{condition}: {answer}");
            // A name cut short may be `import_module` too: of the read of it, and of no more.
            let most = if subject == "modules" { 2 } else { 1 };
            assert!(found.len() <= most, "{condition}: {answer}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A module whose name a loop of its own takes apart two ways, each step: what is left of a name asked for there doubles at
    /// each step (`s1 = s2.a`, `s1 = s2.b`, …).
    fn subsets(module: &str, first: &str) -> String {
        let n = 14;
        let mut lines = vec![
            "class Q:\n    pass".to_owned(),
            format!("{first} = s0"),
            "s0 = Q".to_owned(),
            "s0 = s0.a".to_owned(),
            "s0 = s0.b".to_owned(),
            "s0 = s1.a".to_owned(),
        ];
        lines.extend(
            (1..n).flat_map(|i| ["a", "b"].map(|part| format!("s{i} = s{}.{part}", i + 1))),
        );
        lines.push(format!("s{n} = Q"));
        let _ = module;
        lines.join("\n") + "\n"
    }

    /// Running out of what to look for is a cause wherever a name is asked, never a pass (ADR-016; the architect's re-check of
    /// task 93, N2): of `notCall` and `notRead`, of `haveDecorator`, of the enumerations that `haveTypeHints` asks for, and of
    /// the functions that import by name. `catchBroadly` asks for the builtins' `Exception`, which no project shadows, so
    /// it cannot run out (`handlers.rs`).
    #[test]
    fn running_out_of_what_to_look_for_is_a_cause_wherever_a_name_is_asked() {
        let dir = std::env::temp_dir().join(format!("eess-py-ran-out-{}", std::process::id()));
        ran_out_files(&dir);
        let roots = root_at(&dir);
        let environment = of_os(true);
        let nothing = json!([{ "chain": [step("modulesNamed", json!(["os"]))] }]);
        for (subject, file, filters, condition, args) in [
            (
                "calls",
                "calls.py",
                json!([]),
                "notCall",
                json!(["app.run"]),
            ),
            (
                "references",
                "calls.py",
                json!([]),
                "notRead",
                json!(["app.run"]),
            ),
            (
                "functions",
                "decorated.py",
                json!([step("haveDecorator", json!(["app.run"]))]),
                "haveTypeHints",
                json!([]),
            ),
            (
                "variables",
                "enumerated.py",
                json!([]),
                "haveTypeHints",
                json!([]),
            ),
            (
                "modules",
                "imported.py",
                json!([]),
                "notImport",
                nothing.clone(),
            ),
            (
                "modules",
                "imported.py",
                json!([]),
                "beFreeOfCycles",
                json!([]),
            ),
            (
                "classes",
                "enumerated.py",
                json!([step("extend", json!(["enum.Enum"]))]),
                "notExist",
                json!([]),
            ),
            // With no condition after it: the filter says it itself.
            (
                "calls",
                "calls.py",
                json!([step("call", json!(["app.run"]))]),
                "expectEmpty",
                json!([]),
            ),
        ] {
            let mut steps = vec![step("resideIn", json!([file]))];
            steps.extend(filters.as_array().unwrap().iter().cloned());
            steps.extend([step("should", json!([])), step(condition, args)]);
            let plan = json!({ "chain": chain(subject, json!(steps)) });
            let answer = findings(&plan, &dir, &roots, &environment);
            let found = answer["findings"].as_array().unwrap();
            let ran_out = |finding: &Value| says(finding, "4096 sets of names to look for");
            assert!(found.iter().any(ran_out), "{subject} {condition}: {answer}");
            // The filter may have dropped each call that it was asked of once it ran out.
            if condition == "expectEmpty" {
                assert_eq!(answer["undecided"], 2, "{answer}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A rule asked on a handle after others, and the answer a fresh handle gives it: each in `dir`, with `roots`, on one
    /// handle that keeps the project's read and runs (spike 0800). Asked after the files have settled, so the read is kept.
    fn kept_and_fresh(
        dir: &std::path::Path,
        roots: &[Root],
        asks: &[(Value, bool, Environment)],
    ) -> (Vec<(Value, Value)>, u64) {
        std::thread::sleep(std::time::Duration::from_millis(2200));
        let cwd = dir.to_string_lossy();
        let mut held = Held::default();
        let mut answers = Vec::new();
        for (plan, select, environment) in asks {
            let ask = |held: &mut Held| {
                answered(
                    plan,
                    *select,
                    &cwd,
                    PyVersion::Py312,
                    environment,
                    &given(roots),
                    (held, &mut None),
                )
                .said
            };
            let kept = ask(&mut held);
            answers.push((kept, ask(&mut Held::default())));
        }
        (answers, held.runs_made())
    }

    /// The words of a rule's host are part of what the runs are kept by: a name that a package with a path of its own may hold
    /// is kept with why it is not known, which says what to do in them. A Python host that asks after a TypeScript one on the
    /// same handle would be told of `scriptDirs`.
    #[test]
    fn a_rule_of_another_host_is_told_in_its_own_words() {
        let dir = std::env::temp_dir().join(format!("eess-py-kept-host-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("pack")).unwrap();
        let extends = "__path__ = __import__('pkgutil').extend_path(__path__, __name__)\n";
        std::fs::write(dir.join("pack/__init__.py"), extends).unwrap();
        std::fs::write(dir.join("use.py"), "from pack import f\nf.getenv()\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2200));
        let steps = json!([
            step("should", json!([])),
            step("notCall", json!(["os.getenv"]))
        ]);
        let plan = json!({ "chain": chain("calls", steps) });
        let spelling = json!({ "notCall": "not_call", "scriptDirs": "script_dirs" });
        let python = json!({ "language": "python", "spelling": spelling });
        let python = crate::plan::words_of(Some(&python)).unwrap();
        let (roots, environment, cwd) = (root_at(&dir), with_os(), dir.to_string_lossy());
        let mut held = Held::default();
        for (words, option) in [(&TYPESCRIPT, "scriptDirs"), (&python, "script_dirs")] {
            let given = Given {
                words,
                ..given(&roots)
            };
            let ask = |held: &mut Held| {
                let version = PyVersion::Py312;
                let on = (held, &mut None);
                answered(&plan, false, &cwd, version, &environment, &given, on).said
            };
            let kept = ask(&mut held);
            assert!(kept["findings"].to_string().contains(option), "{kept}");
            assert_eq!(kept, ask(&mut Held::default()), "on the kept handle");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A module that is no package has no `__path__`, whatever its text says: a name that it serves by a `__getattr__`, and that another
    /// file of the project bears, is the project's, and a rule about third parties passes over it. Read as a package that extends its
    /// path, it could be anyone's.
    #[test]
    fn a_module_that_is_no_package_extends_no_path() {
        let dir = std::env::temp_dir().join(format!("eess-py-plain-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("lib/m")).unwrap();
        let plain = "from pkgutil import extend_path\n__path__ = extend_path(__path__, __name__)\ndef __getattr__(name): ...\n";
        std::fs::write(dir.join("m.py"), plain).unwrap();
        std::fs::write(dir.join("lib/m/x.py"), "").unwrap();
        std::fs::write(dir.join("a.py"), "from m import x\n").unwrap();
        let third = json!([{ "chain": [step("thirdParty", json!([]))] }]);
        let steps = json!([
            step("that", json!([])),
            step("resideIn", json!(["a.py"])),
            step("should", json!([])),
            step("notImport", third)
        ]);
        let plan = json!({ "chain": chain("modules", steps) });
        let (roots, environment, cwd) = (root_at(&dir), with_os(), dir.to_string_lossy());
        let on = (&mut Held::default(), &mut None);
        let version = PyVersion::Py312;
        let said = answered(
            &plan,
            false,
            &cwd,
            version,
            &environment,
            &given(&roots),
            on,
        )
        .said;
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(said["findings"], json!([]), "{said}");
    }

    /// The command that installs a project's packages is of the request that gives it, on a kept handle too.
    #[test]
    fn a_kept_handle_names_the_command_that_the_request_gives() {
        let dir = std::env::temp_dir().join(format!("eess-py-kept-install-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.py"), "import gone\n").unwrap();
        std::thread::sleep(std::time::Duration::from_millis(2200));
        let steps = json!([step("should", json!([])), step("beFreeOfCycles", json!([]))]);
        let plan = json!({ "chain": chain("modules", steps) });
        let (roots, cwd) = (root_at(&dir), dir.to_string_lossy());
        let mut held = Held::default();
        let said = [None, Some("uv sync"), None].map(|install| {
            let given = Given {
                install,
                ..given(&roots)
            };
            let version = PyVersion::Py312;
            let on = (&mut held, &mut None);
            let answer = answered(&plan, false, &cwd, version, &with_os(), &given, on);
            answer.notes[1].text.contains("(`uv sync`)")
        });
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(said, [false, true, false]);
    }

    /// What a rule asks for itself is never kept for the rules after it (the enforcement review of spike 0800's build,
    /// B1): the functions that import by name are asked of with a budget of names to look for, and a rule that ran it out
    /// leaves the next rule, which asks nothing of them or of fewer files, nothing of that. Each answers as on a fresh handle.
    #[test]
    fn a_rule_after_one_that_ran_out_answers_as_on_a_fresh_handle() {
        let dir = std::env::temp_dir().join(format!("eess-py-kept-ran-out-{}", std::process::id()));
        ran_out_files(&dir);
        std::fs::write(dir.join("plain.py"), "import os\n").unwrap();
        let roots = root_at(&dir);
        let environment = of_os(true);
        let os = json!([{ "chain": [step("modulesNamed", json!(["os"]))] }]);
        let rule = |subject: &str, file: &str, condition: &str, args: Value| {
            let steps = [
                step("resideIn", json!([file])),
                step("should", json!([])),
                step(condition, args),
            ];
            (
                json!({ "chain": chain(subject, json!(steps)) }),
                false,
                environment.clone(),
            )
        };
        let asks = [
            rule("modules", "imported.py", "beFreeOfCycles", json!([])),
            rule("calls", "calls.py", "notCall", json!(["x.y"])),
            rule("modules", "plain.py", "notImport", os),
        ];
        let (answers, made) = kept_and_fresh(&dir, &roots, &asks);
        let _ = std::fs::remove_dir_all(&dir);
        let ran_out = |answer: &Value| {
            answer["findings"]
                .to_string()
                .contains("4096 sets of names")
        };
        assert!(
            ran_out(&answers[0].1),
            "the first rule runs the budget out: {}",
            answers[0].1
        );
        for (at, (kept, fresh)) in answers.iter().enumerate() {
            assert_eq!(kept, fresh, "rule {at} on the kept handle");
        }
        assert_eq!(made, 1, "the three rules judged on one set of runs");
    }

    /// The environment is part of what the runs are kept by (spike 0800): the same rule asked in another, with the
    /// interpreter's path or its builtins' names changed, answers as on a fresh handle (the enforcement review, F1), and
    /// the two environments answer otherwise, so the kept runs of the first would be wrong for the second.
    #[test]
    fn a_rule_asked_in_another_environment_answers_as_on_a_fresh_handle() {
        let dir =
            std::env::temp_dir().join(format!("eess-py-kept-environment-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("project");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::create_dir_all(dir.join("site")).unwrap();
        std::fs::write(project.join("use.py"), "import ext\next.f()\nlen([])\n").unwrap();
        std::fs::write(dir.join("site/ext.py"), "def f(): ...\n").unwrap();
        let roots = [Root {
            path: project.clone(),
            reason: "the test's".to_owned(),
        }];
        let with = Environment {
            sys_path: vec![dir.join("site")],
            builtin_names: ["len".to_owned()].into(),
            ..Environment::default()
        };
        let rule = |name: &str, environment: &Environment| {
            let steps = [
                step("resideIn", json!(["use.py"])),
                step("should", json!([])),
                step("notCall", json!([name])),
            ];
            (
                json!({ "chain": chain("calls", json!(steps)) }),
                false,
                environment.clone(),
            )
        };
        let no_site = Environment {
            sys_path: Vec::new(),
            ..with.clone()
        };
        let no_len = Environment {
            builtin_names: std::collections::BTreeSet::new(),
            ..with.clone()
        };
        let asks = [
            rule("ext.f", &with),
            rule("ext.f", &no_site),
            rule("len", &with),
            rule("len", &no_len),
        ];
        let (answers, made) = std::thread::scope(|scope| {
            std::thread::Builder::new()
                .stack_size(2 << 20)
                .spawn_scoped(scope, || kept_and_fresh(&project, &roots, &asks))
                .unwrap()
                .join()
                .unwrap()
        });
        let _ = std::fs::remove_dir_all(&dir);
        for (at, (kept, fresh)) in answers.iter().enumerate() {
            assert_eq!(kept, fresh, "ask {at} on the kept handle");
        }
        assert_ne!(
            answers[0].1, answers[1].1,
            "the interpreter's path changes nothing here"
        );
        assert_ne!(
            answers[2].1, answers[3].1,
            "the builtins' names change nothing here"
        );
        assert_eq!(made, 4, "each environment made its own runs");
    }

    /// What the interpreter says of its classes is no part of what the runs are kept by, for only a rule with `extend` has it: such
    /// a rule is judged by what its own request says, and one without it as if none had been before.
    #[test]
    fn what_the_interpreter_says_of_its_classes_is_the_rules_own_on_kept_runs() {
        let dir = std::env::temp_dir().join(format!("eess-py-kept-classes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = "from _struct import *\nclass Base: ...\nclass Refused(ValueError): ...\nclass Torn(error): ...\n";
        std::fs::write(dir.join("use.py"), source).unwrap();
        let roots = root_at(&dir);
        let plain = Environment {
            builtin_module_names: ["_struct".to_owned()].into(),
            stdlib_module_names: ["_struct".to_owned()].into(),
            builtin_names: ["ValueError".to_owned(), "LookupError".to_owned()].into(),
            ..Environment::default()
        };
        let says = |of_value_error: &[&str], of_struct: &[&str]| {
            let class = |names: &[&str]| -> Vec<String> {
                names.iter().map(|name| (*name).to_owned()).collect()
            };
            let builtins = [
                ("ValueError".to_owned(), class(of_value_error)),
                ("LookupError".to_owned(), class(&["LookupError", "object"])),
            ];
            let of_struct = of_struct.iter().map(|name| {
                let names = class(&["_struct.error", "LookupError", "object"]);
                ((*name).to_owned(), names)
            });
            let modules = [
                ("builtins", builtins.into()),
                ("_struct", of_struct.collect()),
            ];
            let modules =
                modules.map(|(module, classes)| (module.to_owned(), Compiled::Classes(classes)));
            Environment {
                compiled_classes: modules.into(),
                ..plain.clone()
            }
        };
        let rule = |subject: &str, steps: &[Value], environment: &Environment| {
            (
                json!({ "chain": chain(subject, json!(steps)) }),
                false,
                environment.clone(),
            )
        };
        let extend = |name: &str, environment: &Environment| {
            let steps = [
                step("extend", json!([name])),
                step("should", json!([])),
                step("notExist", json!([])),
            ];
            rule("classes", &steps, environment)
        };
        let not_read = [
            step("should", json!([])),
            step("notRead", json!(["_struct.error"])),
        ];
        let is_none = says(&["ValueError", "object"], &["error"]);
        let is_one = says(&["ValueError", "LookupError", "object"], &["error"]);
        // One whose `*` gives a class of a builtin's name.
        let gives_it = says(&["ValueError", "object"], &["ValueError"]);
        let asks = [
            extend("LookupError", &is_none),
            extend("LookupError", &is_one),
            extend("LookupError", &is_none),
            extend("ValueError", &is_none),
            extend("ValueError", &gives_it),
            extend("use.Base", &is_one),
            rule("references", &not_read, &plain),
        ];
        let (answers, made) = kept_and_fresh(&dir, &roots, &asks);
        let _ = std::fs::remove_dir_all(&dir);
        let (kept, fresh): (Vec<_>, Vec<_>) = answers.into_iter().unzip();
        assert_eq!(kept, fresh, "on the kept handle and on a fresh one");
        for (one, next) in [(0, 1), (3, 4)] {
            assert_ne!(
                fresh[one], fresh[next],
                "what the interpreter says changes nothing here"
            );
        }
        assert_eq!(made, 1, "every rule judged on one set of runs");
    }

    /// A request that stops on the way, after the runs were taken out, hands them back: the next rule is judged on them and
    /// answers as on a fresh handle (the enforcement review of spike 0800's build, R1). `select()` over a glob that matches no
    /// file stops after the runs are taken.
    #[test]
    fn a_stopped_request_hands_its_runs_back_for_the_next_rule() {
        let dir = std::env::temp_dir().join(format!("eess-py-kept-stopped-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::write(dir.join("app/a.py"), "import os\nimport app.b\n").unwrap();
        std::fs::write(dir.join("app/b.py"), "").unwrap();
        let roots = root_at(&dir);
        let environment = of_os(false);
        let rule = |glob: &str, select: bool| {
            let files = json!([{ "chain": [step("files", json!(["app/b.py"]))] }]);
            let steps = [
                step("resideIn", json!([glob])),
                step("should", json!([])),
                step("notImport", files),
            ];
            (
                json!({ "chain": chain("modules", json!(steps)) }),
                select,
                environment.clone(),
            )
        };
        let asks = [
            rule("app/**", false),
            rule("nothing/**", true),
            rule("app/a.py", false),
        ];
        let (answers, made) = kept_and_fresh(&dir, &roots, &asks);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            answers[1].0["judged"], false,
            "the select() stops: {}",
            answers[1].0
        );
        for (at, (kept, fresh)) in answers.iter().enumerate() {
            assert_eq!(kept, fresh, "ask {at} on the kept handle");
        }
        assert_eq!(made, 1, "the runs handed back after the stop");
    }

    /// `call()` over one file of calls, with `asks` for its names and `after` for the steps past `should()`: the answer.
    fn filtered_calls(dir: &std::path::Path, asks: Value, after: &[Value]) -> Value {
        let mut steps = vec![
            step("resideIn", json!(["uses.py"])),
            step("call", asks),
            step("should", json!([])),
        ];
        steps.extend(after.iter().cloned());
        let plan = json!({ "chain": chain("calls", json!(steps)) });
        let held = ["getenv", "putenv", "name"];
        let mut environment = with_os();
        environment
            .named_stdlib_modules
            .insert("os".to_owned(), Some(held.map(str::to_owned).into()));
        findings(&plan, dir, &root_at(dir), &environment)
    }

    /// `call()` keeps the calls of what a name names, however the file reaches it, and no other; a call whose name is not
    /// known is a cause, and a callee that is no dotted name is dropped (plan 0686, task 105).
    #[test]
    fn a_call_filter_keeps_the_calls_of_what_its_names_name() {
        let dir = std::env::temp_dir().join(format!("eess-py-call-filter-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("tools.py"), "from os import getenv as read\n").unwrap();
        let uses = "import os\nimport os as o\nfrom os import getenv\nfrom os import getenv as g\nfrom tools import read\n\nos.getenv('A')\no.getenv('A')\ngetenv('A')\ng('A')\nread('A')\nos.putenv('A', '1')\nprint()\nos.getenv('A')()\n[g][0]('A')\n";
        std::fs::write(dir.join("uses.py"), uses).unwrap();
        let forbids = |name: &str| step("notCall", json!([name]));
        let lines = |answer: &Value| -> Vec<u64> {
            let found = answer["findings"].as_array().unwrap();
            found.iter().filter_map(|f| f["line"].as_u64()).collect()
        };
        // Each call it keeps is one the same names forbid, and nothing else is examined.
        let kept = filtered_calls(&dir, json!(["os.getenv"]), &[forbids("os.getenv")]);
        assert_eq!(lines(&kept), [7, 8, 9, 10, 11, 14], "{kept}");
        assert_eq!(kept["examined"], 6, "{kept}");
        let either = json!(["os.putenv", "os.getenv"]);
        let kept = filtered_calls(&dir, either, &[forbids("os.putenv")]);
        assert_eq!((lines(&kept), &kept["examined"]), (vec![12], &json!(7)));
        // One that may be of the name is a cause, in the filter's words, whatever the rule asks of it; and not where every
        // way is asked for.
        let either_way = "import os\n\nif os.name == 'nt':\n    f = os.getenv\nelse:\n    f = os.putenv\n\n\nf('A')\n";
        std::fs::write(dir.join("uses.py"), either_way).unwrap();
        for after in [forbids("os.getenv"), step("expectEmpty", json!([]))] {
            let open = filtered_calls(&dir, json!(["os.getenv"]), &[after]);
            let says_it = |finding: &Value| {
                says(finding, "whether `f()` calls `os.getenv` is not known: ")
                    && finding["line"] == 9
                    && finding["bypassFilters"] == true
            };
            let found = open["findings"].as_array().unwrap();
            assert_eq!(found.iter().filter(|f| says_it(f)).count(), 1, "{open}");
            assert_eq!(open["undecided"], 1, "{open}");
        }
        let both = json!(["os.getenv", "os.putenv"]);
        let known = filtered_calls(&dir, both, &[step("expectNonEmpty", json!([]))]);
        assert_eq!(known["findings"], json!([]), "{known}");
        // A decorator that is a name alone is a call, and is said as it is written.
        let decorated = either_way.replace("\n\n\nf('A')", "\n\n\n@f\ndef g(): ...");
        std::fs::write(dir.join("uses.py"), decorated).unwrap();
        let open = filtered_calls(
            &dir,
            json!(["os.getenv"]),
            &[step("expectEmpty", json!([]))],
        );
        assert!(
            says(
                &open["findings"][0],
                "whether `@f` calls `os.getenv` is not known: "
            ),
            "{open}"
        );
        // A name that names nothing would keep nothing, and pass for ever.
        let dead = filtered_calls(
            &dir,
            json!(["os.getenvv"]),
            &[step("expectEmpty", json!([]))],
        );
        assert!(
            says(
                &dead["findings"][0],
                "this rule's target call('os.getenvv') names nothing: "
            ),
            "{dead}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A module is no name to filter by, and what the rule declares missing the filter is told: a call that may be of it is left
    /// out, as `notCall` of it passes over it.
    #[test]
    fn a_call_filter_is_told_what_the_condition_is_told() {
        let dir = std::env::temp_dir().join(format!("eess-py-call-told-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("uses.py"),
            "import os\nimport other\n\nother.get('a')\n",
        )
        .unwrap();
        let none = step("expectEmpty", json!([]));
        let of_a_module = filtered_calls(&dir, json!(["os"]), std::slice::from_ref(&none));
        let said =
            "this rule's target call('os') names nothing: `os` is a module, which nothing calls";
        assert!(says(&of_a_module["findings"][0], said), "{of_a_module}");
        let missing = step("expectMissing", json!(["requests.get"]));
        let declared = filtered_calls(&dir, json!(["requests.get"]), &[missing, none]);
        assert_eq!(declared["findings"], json!([]), "{declared}");
        assert!(declared.get("undecided").is_none(), "{declared}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What a rule forbids beside a `call()` of other names is a finding of the rule where it found nothing: not where a name
    /// of the project's is the other, whichever of the two is kept, nor where some of the names are kept, nor where nothing is.
    #[test]
    fn a_not_call_of_other_names_than_those_kept_forbids_nothing() {
        let dir = std::env::temp_dir().join(format!("eess-py-call-apart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let tools = "import os\nfrom os import getenv as read\n\nif os.name == 'nt':\n    either = os.getenv\nelse:\n    either = os.putenv\n";
        std::fs::write(dir.join("tools.py"), tools).unwrap();
        std::fs::write(dir.join("uses.py"), "import os\n\nos.getenv('A')\n").unwrap();
        let ask = |kept: Value, forbidden: Value, more: &[Value]| {
            let mut after = vec![step("notCall", forbidden)];
            after.extend(more.iter().cloned());
            let answer = filtered_calls(&dir, kept, &after);
            let found = answer["findings"].as_array().unwrap().clone();
            found
                .iter()
                .map(|f| f["message"].as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let never = |forbidden: &str, kept: &str| {
            format!(
                "this rule's notCall({forbidden}) forbids nothing: call({kept}) leaves only calls of other names"
            )
        };
        assert_eq!(
            ask(json!(["os.getenv"]), json!(["os.putenv"]), &[]),
            [never("'os.putenv'", "'os.getenv'")]
        );
        assert_eq!(
            ask(json!(["os.getenv"]), json!(["os.putenv", "os.name"]), &[]),
            [never("'os.putenv', 'os.name'", "'os.getenv'")]
        );
        assert_eq!(
            ask(json!(["os.name", "os.getenv"]), json!(["os.putenv"]), &[]),
            [never("'os.putenv'", "'os.name', 'os.getenv'")]
        );
        let none = Vec::<String>::new();
        // Some of the names are kept, though no call here is of them.
        assert_eq!(
            ask(json!(["os.putenv", "os.getenv"]), json!(["os.putenv"]), &[]),
            none
        );
        // What the rule found is said, and not that beside it.
        let found = ask(
            json!(["os.getenv"]),
            json!(["os.putenv"]),
            &[
                step("andShould", json!([])),
                step("notCall", json!(["os.getenv"])),
            ],
        );
        assert_eq!(
            found,
            ["`os.getenv()` calls `os.getenv`, which the rule forbids"]
        );
        // Nothing is kept, which is the kernel's to say.
        assert_eq!(
            ask(
                json!(["os.putenv"]),
                json!(["os.getenv"]),
                &[step("expectEmpty", json!([]))]
            ),
            none
        );
        // No call here is of the two that are, or may be, one; but another may be.
        std::fs::write(dir.join("uses.py"), "import os\n\nos.name('A')\n").unwrap();
        for (one, other) in [("os.getenv", "tools.read"), ("os.putenv", "tools.either")] {
            for (kept, forbidden) in [(one, other), (other, one)] {
                let found = ask(json!([kept, "os.name"]), json!([forbidden]), &[]);
                assert_eq!(found, none, "{kept}, {forbidden}");
            }
        }
        // One that is not known to be another, for there is too much to look for, is not said to be none (ADR-016).
        ran_out_files(&dir);
        let loops = "import app\nr = app.s3\nwhile r:\n    r = r.a\n    r = r.b\n";
        std::fs::write(dir.join("loops.py"), loops).unwrap();
        std::fs::write(dir.join("uses.py"), "import os\n\nos.getenv('A')\n").unwrap();
        let kept = || json!(["os.getenv", "app.run"]);
        assert_eq!(ask(kept(), json!(["loops.r"]), &[]), none);
        assert_eq!(ask(kept(), json!(["os.putenv"]), &[]).len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// It is said where the names are apart in every run: one that is the other in one run alone can be found there.
    #[test]
    fn a_not_call_that_one_run_can_find_is_not_said_to_forbid_nothing() {
        let dir = std::env::temp_dir().join(format!("eess-py-call-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for run in ["a", "b"] {
            std::fs::create_dir_all(dir.join(run)).unwrap();
        }
        let write = |file: &str, text: &str| std::fs::write(dir.join(file), text).unwrap();
        write("a/tools.py", "from os import getenv as read\n");
        write("b/tools.py", "def read(name): ...\n");
        write("b/uses.py", "import os\n\nos.getenv('A')\n");
        let plan = json!({ "chain": chain("calls", json!([
            step("call", json!(["os.getenv"])), step("should", json!([])), step("notCall", json!(["tools.read"])),
        ])) });
        let run = |folder: &str, root: &str| {
            let root = json!({ "path": root, "reason": "the test's" });
            json!({ "folder": folder, "reason": "a run of its own", "roots": [root] })
        };
        let ask = |runs: Value| {
            let mut environment = bare_environment();
            environment["stdlib_module_names"] = json!(["os"]);
            environment["builtin_module_names"] = json!(["os"]);
            environment["named_stdlib_modules"] = json!({ "os": ["getenv"] });
            let request =
                json!({ "plan": plan, "environment": environment, "roots": [], "runs": runs });
            said_in(&dir, &request)
        };
        let alone = ask(json!([run(".", "b")]));
        let said = "this rule's notCall('tools.read') forbids nothing: ";
        assert!(says(&alone["findings"][0], said), "{alone}");
        let both = ask(json!([run(".", "b"), run("a", "a")]));
        assert_eq!(both["examined"], 1, "{both}");
        assert_eq!(both["findings"], json!([]), "{both}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The files of the ran-out cases: modules whose loops take apart a name asked for, more ways than there are names to
    /// look for (`subsets`).
    fn ran_out_files(dir: &std::path::Path) {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).unwrap();
        let walk = "r = {module}.s3\nwhile r:\n    r = r.a\n    r = r.b\n";
        let files = [
            ("app.py", subsets("app", "run")),
            ("enum.py", subsets("enum", "Enum")),
            ("importlib.py", subsets("importlib", "import_module")),
            ("calls.py", format!("import app\n{}r()\nprint()\n", walk.replace("{module}", "app"))),
            (
                "decorated.py",
                format!("import app\n{}@r\ndef f(): ...\n", walk.replace("{module}", "app")),
            ),
            (
                "enumerated.py",
                format!("import enum\n{}class C(r):\n    A = 1\n\n\nclass Plain: ...\n", walk.replace("{module}", "enum")),
            ),
            (
                "imported.py",
                "import importlib\nimport_module = importlib.s3\nwhile import_module:\n    import_module = import_module.a\n    import_module = import_module.b\nimport_module('x')\n"
                    .to_owned(),
            ),
        ];
        for (file, text) in &files {
            std::fs::write(dir.join(file), text).unwrap();
        }
    }

    /// A name that one order of six roots alone takes to `os.getenv`, through three modules each held by two roots: too
    /// many orders to try, and the last-part filter trusts no order that was not tried (the enforcement review, F3).
    #[test]
    fn a_name_that_only_an_order_not_tried_reaches_is_a_cause() {
        let dir = std::env::temp_dir().join(format!("eess-py-six-roots-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let texts = [
            "def f(x): ...\n",
            "from m1 import f\n",
            "def f(x): ...\n",
            "from m2 import f\n",
            "def f(x): ...\n",
            "from os import getenv as f\n",
        ];
        let mut roots = Vec::new();
        for (at, text) in texts.iter().enumerate() {
            let root = dir.join(format!("r{at}"));
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(root.join(format!("m{}.py", at / 2)), text).unwrap();
            roots.push(Root {
                path: root,
                reason: "the test's".to_owned(),
            });
        }
        std::fs::write(dir.join("r0/u.py"), "from m0 import f\n\nf('A')\n").unwrap();
        let steps = json!([
            step("resideIn", json!(["r0/u.py"])),
            step("should", json!([])),
            step("notCall", json!(["os.getenv"]))
        ]);
        let plan = json!({ "chain": chain("calls", steps) });
        let answer = findings(&plan, &dir, &roots, &with_os());
        let found = answer["findings"].as_array().unwrap();
        let cut = |finding: &Value| {
            says(finding, "too many roots hold modules of one name") && finding["line"] == 3
        };
        assert!(found.iter().any(cut), "{answer}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A rule that asks for what an object of a class has finds it on none, and says so (bug 0898); so does one that declares the
    /// name missing, for it is there.
    #[test]
    fn what_an_object_has_is_a_finding_of_the_rule_that_asks_for_it() {
        let dir = std::env::temp_dir().join(format!("eess-py-objects-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let m = "class A:\n    def go(self): ...\n    @classmethod\n    def make(cls): ...\n\na = A()\na.go()\nA.make()\n";
        std::fs::write(dir.join("m.py"), m).unwrap();
        let over = "passes over every object: `m.A.go` is a method of `m.A`'s objects";
        let expired =
            ".expectMissing('m.A.go') has expired: `m.A.go` is a method of `m.A`'s objects";
        let nothing = "names nothing: the source of `m.A` gives it no `goo`";
        for (name, missing, line, words) in [
            ("m.A.go", false, 0, over),
            ("m.A.go", true, 0, expired),
            ("m.A.goo", false, 0, nothing),
            ("m.A.make", false, 8, "`m.A.make`"),
            // What the finding says to write.
            ("m.a.go", false, 7, "`m.a.go`"),
        ] {
            let mut steps = vec![step("should", json!([])), step("notCall", json!([name]))];
            steps.extend(missing.then(|| step("expectMissing", json!([name]))));
            let plan = json!({ "chain": chain("calls", Value::from(steps)) });
            let answer = findings(&plan, &dir, &root_at(&dir), &with_os());
            let [found] = answer["findings"].as_array().unwrap().as_slice() else {
                panic!("{name}: {answer}")
            };
            assert!(
                says(found, words) && found["line"] == line,
                "{name}: {answer}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A folder the walk cannot read is a cause where the path filters may select a file in it, and
    /// only there (spike 0695, point 3), disclosed either way; a target that may name a file in it is
    /// not known to name nothing, and a glob that may match one is not dead.
    #[cfg(unix)]
    #[test]
    fn a_folder_the_walk_cannot_read_is_a_cause_where_the_filters_admit_it() {
        let no_yaml = |target: Value| {
            json!([
                step("should", json!([])),
                step("notImport", json!([{ "chain": [target] }]))
            ])
        };
        let rule = |filters: Value, target: Value| {
            let mut steps = filters.as_array().cloned().unwrap();
            steps.extend(no_yaml(target).as_array().cloned().unwrap());
            Value::from(steps)
        };
        let third = || step("thirdParty", json!([]));
        let reside = |glob: &str| step("resideIn", json!([glob]));
        let not_reside = |glob: &str| step("doNotResideIn", json!([glob]));
        for (name, options, filters, admitted) in [
            ("all", json!({}), json!([]), true),
            ("under", json!({}), json!([reside("app/**")]), true),
            (
                "files",
                json!({}),
                json!([reside("app/*/*.py"), reside("app/**")]),
                true,
            ),
            ("beside", json!({}), json!([reside("app/*.py")]), false),
            (
                "out",
                json!({}),
                json!([not_reside("app/locked/**")]),
                false,
            ),
            (
                "negated",
                json!({}),
                json!([reside("!app/locked/**")]),
                false,
            ),
            (
                "some",
                json!({}),
                json!([not_reside("app/locked/b*.py")]),
                true,
            ),
            (
                "ignored",
                json!({ "ignore": ["app/locked/**"] }),
                json!([]),
                false,
            ),
        ] {
            let said = over_a_locked_folder(name, options, rule(filters, third()), false);
            let causes: Vec<&Value> = said["findings"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|finding| {
                    finding["message"]
                        .as_str()
                        .unwrap()
                        .starts_with("the folder `app/locked` cannot be read")
                })
                .collect();
            assert_eq!(causes.len(), usize::from(admitted), "{name}: {said}");
            assert!(causes.iter().all(|cause| cause["bypassFilters"] == true));
            assert_eq!(
                said["undecided"],
                if admitted { json!(1) } else { Value::Null },
                "{name}: {said}"
            );
            // The walk says so whatever the rule selects, and no glob that may match there is dead.
            assert!(
                said["leftOut"][0]["path"] == "app/locked"
                    && said["leftOut"][0]["reason"]
                        .as_str()
                        .unwrap()
                        .starts_with("a folder that cannot be read"),
                "{name}: {said}"
            );
            assert_eq!(
                said["findings"].as_array().unwrap().len(),
                causes.len(),
                "{name}: {said}"
            );
        }
        let target = over_a_locked_folder(
            "target",
            json!({}),
            rule(
                json!([reside("app/*.py")]),
                step("files", json!(["app/locked/c.py"])),
            ),
            false,
        );
        let message = target["findings"][0]["message"].as_str().unwrap();
        assert!(
            message.starts_with("what the target files('app/locked/c.py') names is not known"),
            "{target}"
        );
        assert!(target.get("undecided").is_none(), "{target}");
        let selected = over_a_locked_folder("select", json!({}), json!([]), true);
        assert!(
            selected["reason"]
                .as_str()
                .unwrap()
                .starts_with("select() cannot answer: a predicate cannot judge a subject"),
            "{selected}"
        );
    }

    /// Whether a half of a glob's braces that may match in a folder that cannot be read matches a file is not known: it is not told
    /// as one that matches none, and the half beside it that cannot is (bug 1241).
    #[cfg(unix)]
    #[test]
    fn a_half_that_may_be_in_a_folder_that_cannot_be_read_is_not_told() {
        let steps = |glob: &str| {
            let os = json!({ "chain": [step("modulesNamed", json!(["os"]))] });
            let filter = step("resideIn", json!([glob]));
            json!([
                filter,
                step("should", json!([])),
                step("onlyImport", json!([os]))
            ])
        };
        let glob = "app/{a.py,locked/**,gone/**}";
        let said = over_a_locked_folder("braces", json!({}), steps(glob), false);
        let findings = said["findings"].as_array().unwrap();
        let halves: Vec<&str> = findings
            .iter()
            .filter_map(|finding| finding["message"].as_str())
            .filter(|message| message.contains("from the braces of"))
            .collect();
        assert!(
            halves.len() == 1 && halves[0].starts_with("this rule's 'app/gone/**'"),
            "{said}"
        );
    }

    /// A uv workspace of two members whose tests run apart (plan 0686, task 97): each member's
    /// `conftest.py` is its own run's, and `only_b` is a module of `apps/b`'s tests alone, which
    /// `apps/a/tests/test_c.py` imports.
    fn two_members(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("eess-py-runs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, text) in [
            ("apps/a/src/a/__init__.py", ""),
            ("apps/a/tests/conftest.py", "X = 1\n"),
            ("apps/a/tests/test_a.py", "from conftest import X\n"),
            ("apps/a/tests/test_c.py", "import only_b\n"),
            ("apps/b/src/b/__init__.py", ""),
            ("apps/b/tests/conftest.py", "Y = 1\n"),
            (
                "apps/b/tests/test_b.py",
                "from conftest import Y\nimport only_b\n",
            ),
            ("apps/b/tests/only_b.py", ""),
            ("tools/check.py", "import a\n"),
        ] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
        dir
    }

    /// The rule request over [`two_members`]: `modules` under `apps` and `tools` may not import `apps/b/src`.
    fn over_two_members(dir: &std::path::Path, runs: Option<Value>, select: bool) -> Value {
        let files = json!({ "chain": [step("files", json!(["apps/b/src/**"]))] });
        let plan = json!({ "chain": chain("modules", json!([
            step("that", json!([])), step("resideIn", json!(["{apps,tools}/**"])),
            step("should", json!([])), step("notImport", json!([files])),
        ])) });
        let root = |path: &str| json!({ "path": path, "reason": "the test's" });
        let mut request = json!({
            "plan": plan, "environment": bare_environment(),
            "roots": [root("apps/a/src"), root("apps/b/src")],
            "declared": { "runs": "members", "contradicts": "the test's word" },
        });
        match runs {
            Some(runs) => request["runs"] = runs,
            None => {
                let roots = request["roots"].as_array_mut().unwrap();
                roots.extend([root("apps/a/tests"), root("apps/b/tests")]);
            }
        }
        let cwd = dir.to_string_lossy();
        rule_request(request.as_object().unwrap(), select, &cwd)
            .unwrap()
            .said
    }

    /// What is taken of a module that another run of pytest alone finds is not known, by whatever name (bug 0969): `mark` may be
    /// `functools.cache`. The filter says so too, so what is expected empty is not. In its own run it is what the module gives. So it
    /// is where a library has the first part of the module's name, whose the module would be but for the other run.
    #[test]
    fn a_name_that_another_run_has_the_module_of_is_not_known() {
        let dir = two_members("taken");
        let uses = "from marks_x import mark\n\n\n@mark\ndef kept(): ...\n";
        std::fs::write(dir.join("apps/a/tests/test_a.py"), uses).unwrap();
        std::fs::write(dir.join("apps/b/tests/test_b.py"), uses).unwrap();
        let marks = "from functools import cache as mark\n";
        std::fs::write(dir.join("apps/b/tests/marks_x.py"), marks).unwrap();
        // The library lies outside the project, as an installed one is another's.
        let site = dir.with_extension("site");
        std::fs::create_dir_all(site.join("extra")).unwrap();
        std::fs::write(site.join("extra/__init__.py"), "").unwrap();
        for (file, text) in [
            ("apps/b/tests/extra/__init__.py", ""),
            ("apps/b/tests/extra/marks.py", marks),
            (
                "apps/a/tests/test_d.py",
                &uses.replace("marks_x", "extra.marks"),
            ),
        ] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
        let mut environment = bare_environment();
        environment["sys_path"] = json!([site]);
        let root = |path: &str| json!({ "path": path, "reason": "the test's" });
        let expect = |file: &str, subject: &str, asks: &[Value]| {
            let mut steps = vec![step("that", json!([])), step("resideIn", json!([file]))];
            steps.extend_from_slice(asks);
            let said = said_in(
                &dir,
                &json!({
                    "plan": { "chain": chain(subject, json!(steps)) }, "environment": environment,
                    "roots": [root("apps/a/src"), root("apps/b/src")], "runs": members(),
                    "declared": { "runs": "members" },
                }),
            );
            let findings = said["findings"].as_array().unwrap().clone();
            let of_the_file = findings.into_iter().filter(|f| f["line"] == 4);
            let words = |f: Value| f["message"].as_str().unwrap_or_default().to_owned();
            of_the_file.map(words).collect::<Vec<String>>()
        };
        let (should, name) = (step("should", json!([])), json!(["functools.cache"]));
        let decorated = [
            step("haveDecorator", name.clone()),
            should.clone(),
            step("notHaveTypeHints", json!([])),
            step("expectEmpty", json!([])),
        ];
        for (subject, asks) in [
            ("functions", decorated.to_vec()),
            ("calls", vec![should.clone(), step("notCall", name.clone())]),
            ("references", vec![should, step("notRead", name)]),
        ] {
            for (file, module) in [("test_a", "marks_x"), ("test_d", "extra.marks")] {
                let there = expect(&format!("apps/a/tests/{file}.py"), subject, &asks);
                let why = format!(
                    "is not known: it comes from `{module}`, and only another run of pytest finds `{module}` (the run from `apps/b`)"
                );
                assert!(
                    there.len() == 1 && there[0].contains(&why),
                    "{subject}: {there:?}"
                );
            }
            let here = expect("apps/b/tests/test_b.py", subject, &asks);
            assert!(
                here.iter().all(|said| !said.contains("not known")),
                "{subject}: {here:?}"
            );
            let judged = here
                .iter()
                .filter(|said| said.contains("`functools.cache`, which the rule forbids"));
            assert_eq!(
                judged.count(),
                usize::from(subject != "functions"),
                "{subject}: {here:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&site);
    }

    /// A name of the rule's is asked of each run whose files the rule selects, and answered once (bug 0915): `only_b` is a module
    /// of `apps/b`'s run alone, `plug` says itself in `apps/a` where its modules lie, so that run cannot say whether `plug.part`
    /// is there, and `pkg` is each member's own.
    #[test]
    fn a_name_that_one_run_alone_has_is_the_rules_name() {
        let dir = two_members("names");
        let write = |file: &str, text: &str| {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        };
        let plug = "import pkgutil\n\n__path__ = pkgutil.extend_path(__path__, __name__)\n";
        let store = "def go(): ...\n\n\nclass Store:\n    def commit(self): ...\n";
        for (file, text) in [
            // A call in each run.
            ("tools/check.py", "len([])\n"),
            ("apps/a/tests/test_a.py", "len([])\n"),
            ("apps/b/tests/test_b.py", "import only_b\n\nonly_b.go()\n"),
            ("apps/b/tests/only_b.py", store),
            ("apps/a/more/plug/__init__.py", plug),
            ("apps/a/more/pkg/__init__.py", ""),
            ("apps/a/more/pkg/first.py", ""),
            ("apps/b/more/pkg/__init__.py", ""),
            ("apps/b/more/pkg/second.py", ""),
        ] {
            write(file, text);
        }
        let root = |path: &str| json!({ "path": path, "reason": "the test's" });
        let mut runs = members();
        for (run, more) in [(1, "apps/a/more"), (2, "apps/b/more")] {
            runs[run]["roots"].as_array_mut().unwrap().push(root(more));
        }
        // What a rule over the files `over` says of itself: each finding, and what to do.
        let of_itself = |over: &str, subject: &str, asks: &[Value], missing: &[&str]| {
            let mut steps = vec![step("that", json!([])), step("resideIn", json!([over]))];
            steps.extend_from_slice(asks);
            let missing = missing.iter();
            steps.extend(missing.map(|name| step("expectMissing", json!([name]))));
            let request = json!({
                "plan": { "chain": chain(subject, json!(steps)) }, "environment": bare_environment(),
                "roots": [root("apps/a/src"), root("apps/b/src")], "runs": runs,
                "declared": { "runs": "members", "contradicts": "the test's word" },
            });
            let said = said_in(&dir, &request);
            assert_eq!(said["judged"], true, "{said}");
            let findings = said["findings"].as_array().unwrap().iter();
            let of_itself = findings.filter(|f| f["file"].as_str().unwrap().is_empty());
            let words = |f: &Value, key: &str| f[key].as_str().unwrap_or_default().to_owned();
            of_itself
                .map(|f| words(f, "message") + " Fix: " + &words(f, "suggestion"))
                .collect::<Vec<String>>()
        };
        let should = step("should", json!([]));
        let calls = |over: &str, name: &str, missing: &[&str]| {
            let asks = [should.clone(), step("notCall", json!([name]))];
            of_itself(over, "calls", &asks, missing)
        };
        let imports = |over: &str, name: &str, missing: &[&str]| {
            let target = json!({ "chain": [step("modulesNamed", json!([name]))] });
            let asks = [should.clone(), step("notImport", json!([target]))];
            of_itself(over, "modules", &asks, missing)
        };
        let (every, a, b) = ("{apps,tools}/**", "apps/a/**", "apps/b/**");
        // A file with no call, of the run that has `only_b`; and no file.
        let (no_call, none) = ("{apps/a/**,apps/b/more/pkg/second.py}", "gone/**");
        let asked: Vec<(&str, Vec<String>, &[&str])> = vec![
            (
                "a run has the function",
                calls(every, "only_b.go", &[]),
                &[],
            ),
            ("a run has the module", imports(every, "only_b", &[]), &[]),
            (
                "declared missing, a run has it",
                calls(every, "only_b.go", &["only_b.go"]),
                &["has expired: `only_b.go` is"],
            ),
            (
                "a module declared missing, a run has it",
                imports(every, "only_b", &["only_b"]),
                &["has expired: `only_b` is"],
            ),
            (
                "a module declared missing, each run has it",
                imports(every, "a", &["a"]),
                &["has expired: `a` is"],
            ),
            (
                "no run has it, and one has its module",
                calls(every, "only_b.gone", &[]),
                &["names nothing: ", "`only_b` binds no `gone`"],
            ),
            (
                "no run has the module, and one has the package",
                imports(every, "only_b.gone", &[]),
                &["names no module: `only_b` has no module `gone`"],
            ),
            (
                "no run has any of it",
                calls(every, "nowhere.go", &[]),
                &[
                    "names nothing: `nowhere` is neither a module of the project nor",
                    " Fix: Install the package",
                ],
            ),
            (
                "a run has it, a method of objects",
                calls(every, "only_b.Store.commit", &[]),
                &["passes over every object: ", "a method of `only_b.Store`"],
            ),
            (
                "a run cannot say of a module, and no other has it",
                imports(every, "plug.part", &[]),
                &["names a module is not known: ", "`plug`"],
            ),
            (
                "two runs have as much of it, each other names",
                imports(every, "pkg.part", &[]),
                &[
                    "names no module: `pkg` has no module `part` Fix: In the run of pytest from `apps/a`: ",
                    "`first`",
                    " In the run of pytest from `apps/b`: ",
                    "`second`",
                ],
            ),
            (
                "the run that has the function holds no call",
                calls(no_call, "only_b.go", &[]),
                &[],
            ),
            (
                "declared missing, and the run that has it holds no call",
                calls(no_call, "only_b.go", &["only_b.go"]),
                &["has expired: `only_b.go` is"],
            ),
            (
                "the rule selects no file where the function is",
                calls(a, "only_b.go", &[]),
                &[
                    "names nothing: only another run of pytest finds `only_b` (the run from `apps/b`), and this rule selects no file there Fix: Correct the name, or select files of that run too.",
                ],
            ),
            (
                "the rule selects no file where the module is",
                imports(a, "only_b", &[]),
                &["names no module: only another run of pytest finds `only_b`"],
            ),
            (
                "the rule selects no file where it is, and declares it missing",
                calls(a, "only_b.go", &["only_b.go"]),
                &[],
            ),
            (
                "the rule selects files where it is alone",
                imports(b, "only_b", &[]),
                &[],
            ),
            (
                "each member has the package, and the one that is asked no such module",
                imports(a, "pkg.second", &[]),
                &["names no module: `pkg` has no module `second` Fix: Correct the name: "],
            ),
            (
                "the rule selects no file anywhere, and a run has it",
                calls(none, "only_b.go", &[]),
                &[],
            ),
            (
                "the rule selects no file anywhere, and no run has it",
                calls(none, "nowhere.go", &[]),
                &["names nothing: `nowhere` is neither"],
            ),
        ];
        // What a run cannot say is no matter where another has the name.
        write("apps/b/more/plug/__init__.py", "");
        write("apps/b/more/plug/part.py", "def go(): ...\n");
        let had = imports(every, "plug.part", &[]);
        let _ = std::fs::remove_dir_all(&dir);
        let mut wrong = Vec::new();
        for (what, said, wanted) in
            asked
                .into_iter()
                .chain([("one cannot say, and another has it", had, &[][..])])
        {
            // Where nothing is selected the kernel says so, beside the name.
            let said: Vec<String> = said
                .into_iter()
                .filter(|said| {
                    !said.contains("so this rule checked nothing")
                        && !said.contains("this rule examined zero units")
                })
                .collect();
            let right = match &said[..] {
                [] => wanted.is_empty(),
                [said] => !wanted.is_empty() && wanted.iter().all(|words| said.contains(words)),
                _ => false,
            };
            if !right {
                wrong.push(format!("{what}: {said:#?}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    /// What the engine answers a rule request judged in `dir`.
    fn said_in(dir: &std::path::Path, request: &Value) -> Value {
        let cwd = dir.to_string_lossy().into_owned();
        rule_request(request.as_object().unwrap(), false, &cwd)
            .unwrap()
            .said
    }

    /// The runs of [`two_members`]: the project's, and one for each member with its tests.
    fn members() -> Value {
        let run = |folder: &str, roots: &[&str]| {
            let roots: Vec<Value> = roots
                .iter()
                .map(|path| json!({ "path": path, "reason": "pytest's prepend rule" }))
                .collect();
            json!({ "folder": folder, "reason": "the test's", "roots": roots })
        };
        json!([
            run(".", &[]),
            run("apps/a", &["apps/a/tests"]),
            run("apps/b", &["apps/b/tests"])
        ])
    }

    #[test]
    fn each_file_is_judged_with_the_roots_of_its_own_run_and_examined_once() {
        let dir = two_members("own");
        let apart = over_two_members(&dir, Some(members()), false);
        let together = over_two_members(&dir, None, false);
        let selected = over_two_members(&dir, Some(members()), true);
        let _ = std::fs::remove_dir_all(&dir);
        // Nine modules, each examined once: the project's run holds `tools/check.py`.
        assert_eq!(apart["examined"], 9, "{apart}");
        assert_eq!(together["examined"], 9, "{together}");
        let findings = apart["findings"].as_array().unwrap();
        let places: Vec<(String, i64)> = findings
            .iter()
            .map(|f| (from_dir(&dir, f), f["line"].as_i64().unwrap()))
            .collect();
        // Each `from conftest import …` is its own member's: no cause. Only `apps/a`'s `import only_b` is one.
        assert_eq!(
            places,
            [("apps/a/tests/test_c.py".to_owned(), 1)],
            "{apart}"
        );
        let message = findings[0]["message"].as_str().unwrap();
        assert!(
            message.contains("only another run of pytest finds `only_b` (the run from `apps/b`)")
                && !findings[0]["suggestion"]
                    .as_str()
                    .unwrap()
                    .contains("scriptDirs"),
            "{message}"
        );
        // Run together, the two `conftest.py` are one name in two roots: the order decides.
        let conftest = together["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["message"].as_str().unwrap().contains("conftest"))
            .count();
        assert!(conftest >= 2, "{together}");
        // The caller's declaration is carried beside the receipt.
        assert_eq!(
            apart["declared"],
            json!({ "runs": "members", "contradicts": "the test's word" })
        );
        // Selected in the walk's order, each once, each named by its whole path, as a finding names its file.
        let whole = format!("{}/", dir.to_string_lossy());
        let files: Vec<&str> = selected["elements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["file"].as_str().unwrap().strip_prefix(&whole).unwrap())
            .collect();
        assert_eq!(
            files,
            [
                "apps/a/src/a/__init__.py",
                "apps/a/tests/conftest.py",
                "apps/a/tests/test_a.py",
                "apps/a/tests/test_c.py",
                "apps/b/src/b/__init__.py",
                "apps/b/tests/conftest.py",
                "apps/b/tests/only_b.py",
                "apps/b/tests/test_b.py",
                "tools/check.py",
            ],
            "{selected}"
        );
    }

    #[test]
    fn a_file_is_its_longest_runs_and_one_no_run_holds_refuses_the_rule() {
        let dir = two_members("longest");
        // `apps/a/tests` is a run of its own inside `apps/a`'s: its files are judged there, where no root
        // holds `conftest`'s folder but the shared ones.
        let mut runs = members();
        runs.as_array_mut()
            .unwrap()
            .push(json!({ "folder": "apps/a/tests", "reason": "the test's", "roots": [] }));
        let deeper = over_two_members(&dir, Some(runs), false);
        let unheld = over_two_members(&dir, Some(json!([members()[1].clone()])), false);
        let _ = std::fs::remove_dir_all(&dir);
        let at_a: Vec<&str> = deeper["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| from_dir(&dir, f) == "apps/a/tests/test_a.py")
            .map(|f| f["message"].as_str().unwrap())
            .collect();
        assert!(
            at_a.iter()
                .any(|m| m.contains("only another run of pytest finds `conftest`")),
            "{deeper}"
        );
        assert_eq!(deeper["examined"], 9, "{deeper}");
        assert_eq!(
            unheld["reason"],
            "no run of the request's `runs` holds `apps/b/src/b/__init__.py`, so none would judge it: give a run of a folder that holds it, such as the project's",
            "{unheld}"
        );
    }

    #[test]
    fn runs_that_are_not_runs_are_no_request() {
        let dir = two_members("shape");
        let cwd = dir.to_string_lossy().into_owned();
        let asked = |runs: Value, declared: Value| {
            let mut request = json!({
                "plan": { "chain": chain("modules", json!([step("should", json!([])), step("haveAReason", json!([]))])) },
                "environment": bare_environment(),
                "roots": [], "runs": runs,
            });
            if !declared.is_null() {
                request["declared"] = declared;
            }
            rule_request(request.as_object().unwrap(), false, &cwd).unwrap_err()
        };
        let one = json!({ "folder": ".", "reason": "r", "roots": [] });
        let cases = [
            (json!([]), Value::Null, "`runs` that names no run"),
            (json!({}), Value::Null, "`runs` that is not a list of runs"),
            (json!([one, one]), Value::Null, "two runs of the folder `.`"),
            (json!([{ "folder": "." }]), Value::Null, "a run that is not"),
            (
                json!([one]),
                json!({ "runs": "both" }),
                "`declared` holds `runs`",
            ),
            (
                json!([one]),
                json!({ "contradicts": "x" }),
                "`declared` with no `runs`",
            ),
        ];
        let _ = std::fs::remove_dir_all(&dir);
        for (runs, declared, words) in cases {
            let refused = asked(runs.clone(), declared.clone());
            assert!(refused.contains(words), "{runs} {declared}: {refused}");
        }
    }

    #[test]
    fn the_walk_enters_a_folder_any_runs_root_lies_in() {
        let dir = std::env::temp_dir().join(format!("eess-py-runs-hidden-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, text) in [("app/a.py", ""), (".checks/c.py", "import a\n")] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
        let plan = json!({ "chain": chain("modules", json!([
            step("that", json!([])), step("resideIn", json!([".checks/**"])),
            step("should", json!([])), step("beFreeOfCycles", json!([])),
        ])) });
        let root = |path: &str| json!({ "path": path, "reason": "the test's" });
        let request = json!({
            "plan": plan, "environment": bare_environment(), "roots": [root("app")],
            "runs": [
                { "folder": ".", "reason": "the project's", "roots": [] },
                { "folder": ".checks", "reason": "a run of its own", "roots": [root(".checks")] },
            ],
        });
        let said = said_in(&dir, &request);
        let _ = std::fs::remove_dir_all(&dir);
        // The hidden folder is walked for the run whose root lies in it, and its file judged there.
        assert_eq!(said["examined"], 1, "{said}");
        assert!(said.get("leftOut").is_none(), "{said}");
    }

    #[cfg(unix)]
    #[test]
    fn a_run_of_no_folder_or_of_another_path_is_refused() {
        let dir = two_members("spelled");
        std::os::unix::fs::symlink(dir.join("apps"), dir.join("linked")).unwrap();
        let run = |folder: &str| json!([members()[0].clone(), { "folder": folder, "reason": "the test's", "roots": [] }]);
        let gone = over_two_members(&dir, Some(run("apps/gone")), false);
        let linked = over_two_members(&dir, Some(run("linked/a")), false);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            gone["reason"],
            "the request's run of `apps/gone` (the test's) is no folder: the host derives the runs from folders that are there",
            "{gone}"
        );
        assert_eq!(
            linked["reason"],
            "the request's run of `linked/a` (the test's) lies under the project's root by another path: send it as the working directory spells it",
            "{linked}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_run_from_outside_the_root_to_a_folder_under_it_is_refused() {
        let dir = two_members("outside");
        std::os::unix::fs::symlink(dir.join("apps/a"), dir.join("a_link")).unwrap();
        let mut plan = json!({ "chain": chain("modules", json!([step("should", json!([])), step("beFreeOfCycles", json!([]))])) });
        plan["chain"][0]["args"][0]["chain"][0]["args"][0] = json!({ "root": "apps" });
        let request = json!({
            "plan": plan, "environment": bare_environment(), "roots": [],
            "runs": [
                { "folder": "apps", "reason": "the project's", "roots": [] },
                { "folder": "a_link", "reason": "a link", "roots": [] },
            ],
        });
        let said = said_in(&dir, &request);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(
            said["reason"],
            "the request's run of `a_link` (a link) lies under the project's root by another path: send it as the working directory spells it",
            "{said}"
        );
    }

    /// The kernel's terminals over an eess-py rule's receipt (plan 0686, task 56): `.excluding()` waives what it
    /// names, as eess-ts's does, and what is left fails `check` and is handed back by `violations`.
    #[test]
    fn the_terminals_are_the_kernels_with_the_rules_exclusions() {
        let dir = two_members("terminal");
        let files = json!({ "chain": [step("files", json!(["apps/b/src/**"]))] });
        let cwd = dir.to_string_lossy().into_owned();
        let answered = |more: Value| {
            let mut steps = vec![
                step("that", json!([])),
                step("resideIn", json!(["tools/**"])),
                step("should", json!([])),
                step("notImport", json!([files.clone()])),
            ];
            steps.extend(more.as_array().cloned().unwrap_or_default());
            let request = json!({
                "plan": { "chain": chain("modules", json!(steps)) }, "environment": bare_environment(),
                "roots": [{ "path": "apps/a/src", "reason": "r" }, { "path": "apps/b/src", "reason": "r" }],
            });
            rule_request(request.as_object().unwrap(), false, &cwd).unwrap()
        };
        let asked = |more: Value| {
            let (rule, collected, project) = answered(more).judged.unwrap();
            let format = eess_kernel::report::OutputFormat::Terminal;
            let at = |terminal| (terminal, &*project, &[] as &[Note]);
            let check =
                terminal_answer(&rule, collected.clone(), at("check"), format, &cwd).unwrap();
            let violations =
                terminal_answer(&rule, collected.clone(), at("violations"), format, &cwd).unwrap();
            let none = terminal_answer(&rule, collected, at("select"), format, &cwd).unwrap_err();
            (check, violations, none)
        };
        // `tools/check.py` imports `a`: no finding, so make one by forbidding what it imports.
        std::fs::write(dir.join("tools/check.py"), "import b\n").unwrap();
        let (red, found, none) = asked(json!([]));
        let excluding = step("excluding", json!(["tools/check.py"]));
        let (all_waived, _, _) = asked(json!([excluding.clone()]));
        let (waived, left, _) = asked(json!([excluding, step("expectAllExcluded", json!([]))]));
        // An exclusion that waives nothing is the kernel's finding, so the rule fails, as it does in every dialect
        // (`filters.rs`, ADR-028 clause 6).
        let unused = step("excluding", json!(["tools/check.py", "tools/gone.py"]));
        let (stale, stale_left, _) = asked(json!([unused, step("expectAllExcluded", json!([]))]));
        assert!(stale["result"].is_null(), "{stale}");
        for found in [
            &stale["threw"]["violations"],
            &stale_left["result"]["violations"],
        ] {
            let [one] = found.as_array().unwrap().as_slice() else {
                panic!("not the one finding of the exclusion: {found}");
            };
            let message = one["message"].as_str().unwrap();
            assert!(
                message.starts_with("This exclusion excludes nothing: 'tools/gone.py'"),
                "{one}"
            );
        }
        assert!(
            !stale["writes"].to_string().contains("Unused exclusion"),
            "{stale}"
        );
        // The entry in use goes to the run with what comments waived, for another rule of its id.
        let nameless = json!([]);
        assert_eq!(
            waived["suppressions"], nameless,
            "a rule with no id shares it with none"
        );
        let named = asked(json!([
            step("excluding", json!(["tools/check.py"])),
            step("expectAllExcluded", json!([])),
            step("rule", json!([{ "id": "t/r" }])),
        ]))
        .0;
        let used = json!([{ "ruleId": "t/r", "excluded": "'tools/check.py'" }]);
        assert_eq!(named["suppressions"], used, "{named}");
        // A rule that passed returned, and its answer says so: a host takes none that says neither for a pass (task 82).
        assert!(waived["threw"].is_null(), "{waived}");
        assert_eq!(
            waived["result"],
            json!({ "violations": [], "evidence": null })
        );
        assert!(all_waived["result"].is_null(), "{all_waived}");
        // A pattern waives as a text does (task 112), by its flag too; one that is not read is refused by its text and its step.
        let pattern = |regex: &str, flags: &str| {
            step("excluding", json!([{ "regex": regex, "flags": flags }]))
        };
        let declared = |given: Value| asked(json!([given, step("expectAllExcluded", json!([]))])).1;
        // The pattern without its flag matches nothing, which is a finding beside the one that stays (ADR-028 clause 6).
        for (flags, left) in [("i", 0), ("", 2)] {
            let said = declared(pattern("^TOOLS/check", flags));
            let found = said["result"]["violations"].as_array().unwrap();
            assert_eq!(found.len(), left, "{said}");
        }
        assert_eq!(
            answered(json!([pattern("(?P<x>a)", "")])).said["reason"],
            "excluding(): pattern /(?P<x>a)/ is not read by the native engine: Invalid group modifier"
        );
        // Every finding waived is itself a finding unless declared (eess bug 0233), as eess-ts's terminal says.
        let message = all_waived["threw"]["violations"][0]["message"]
            .as_str()
            .unwrap_or_default();
        assert!(message.contains("suppressed every one"), "{all_waived}");
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            red["threw"]["violations"]
                .as_array()
                .is_some_and(|v| v.len() == 1),
            "{red}"
        );
        assert_eq!(
            from_dir(&dir, &found["result"]["violations"][0]),
            "tools/check.py",
            "{found}"
        );
        assert!(waived["threw"].is_null(), "{waived}");
        assert_eq!(left["result"]["violations"], json!([]), "{left}");
        assert!(none.contains("\"select\""), "{none}");
    }

    /// A report's path leads to its file from where the reader stands, and not to another project's file of that place.
    #[test]
    fn a_report_shows_a_path_from_where_its_reader_stands() {
        let dir = two_members("report-from");
        std::fs::write(dir.join("tools/check.py"), "import b\n").unwrap();
        let cwd = dir.to_string_lossy().into_owned();
        let files = json!({ "chain": [step("files", json!(["apps/b/src/**"]))] });
        let steps = json!([
            step("that", json!([])),
            step("resideIn", json!(["tools/**"])),
            step("should", json!([])),
            step("notImport", json!([files])),
        ]);
        let mut request = json!({
            "plan": { "chain": chain("modules", steps) }, "environment": bare_environment(),
            "roots": [{ "path": "apps/b/src", "reason": "r" }],
        });
        let mut shown = |from: Option<Value>| {
            if let Some(from) = from {
                request["reportFrom"] = from;
            }
            let request = request.as_object().unwrap();
            let from = report_from(request, &cwd)?;
            let (rule, collected, project) =
                rule_request(request, false, &cwd).unwrap().judged.unwrap();
            let format = eess_kernel::report::OutputFormat::Terminal;
            terminal_answer(&rule, collected, ("check", &project, &[]), format, from)
        };
        let shows = |said: Value, path: &str| {
            let wrote = said["writes"].to_string();
            assert!(wrote.contains(&format!(" {path}:1")), "{path}: {wrote}");
        };
        shows(shown(None).unwrap(), "tools/check.py");
        let away = dir.join("apps").to_string_lossy().into_owned();
        shows(shown(Some(json!(away))).unwrap(), "../tools/check.py");
        for none in [json!("apps"), Value::Null] {
            assert!(shown(Some(none)).unwrap_err().contains("`reportFrom`"));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// What `violations` answers in `cwd` of the rule `app/no-lib`: modules of `app/**` import nothing of `lib/**`.
    fn no_lib_violations(cwd: &str) -> Value {
        no_lib_ended(cwd, "violations")
    }

    /// What `terminal` answers in `cwd` of that rule.
    fn no_lib_ended(cwd: &str, terminal: &str) -> Value {
        let files = json!({ "chain": [step("files", json!(["lib/**"]))] });
        let mut steps = app_should_not_import(files);
        steps.push(step("rule", json!([{ "id": "app/no-lib" }])));
        let request = json!({
            "plan": { "chain": chain("modules", json!(steps)) }, "environment": bare_environment(),
            "roots": [{ "path": ".", "reason": "r" }],
        });
        let answered = rule_request(request.as_object().unwrap(), false, cwd).unwrap();
        let (rule, collected, project) = answered.judged.unwrap();
        let format = eess_kernel::report::OutputFormat::Terminal;
        terminal_answer(&rule, collected, (terminal, &project, &[]), format, cwd).unwrap()
    }

    /// ADR-028 clause 7: `check` and `warn` end the rule alone, which speaks of the waivers in files that hold a module it
    /// examined; `violations`, whose findings a run may take in, of each.
    #[test]
    fn a_rule_ended_alone_speaks_of_the_waivers_in_the_files_it_examined() {
        let dir = std::env::temp_dir().join(format!("eess-py-alone-{}", std::process::id()));
        let left_over = "# eess-exclude app/no-lib: lib.c was imported here once\nX = 1\n";
        let files = [
            ("lib/c.py", "X = 1\n"),
            ("app/a.py", left_over),
            ("app/b.py", left_over),
            ("tools/d.py", left_over),
        ];
        write_files(&dir, &files);
        let cwd = dir.to_string_lossy().into_owned();
        for (terminal, elsewhere) in [("check", false), ("warn", false), ("violations", true)] {
            let said = no_lib_ended(&cwd, terminal).to_string();
            for (file, there) in [
                ("app/a.py", true),
                ("app/b.py", true),
                ("tools/d.py", elsewhere),
            ] {
                assert_eq!(said.contains(file), there, "{terminal} {file}: {said}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The steps of `modules` that reside in `app/**` and should not import `target`.
    fn app_should_not_import(target: Value) -> Vec<Value> {
        vec![
            step("that", json!([])),
            step("resideIn", json!(["app/**"])),
            step("should", json!([])),
            step("notImport", json!([target])),
        ]
    }

    /// `files` written under `dir`, the folders they stand in made.
    fn write_files(dir: &std::path::Path, files: &[(&str, &str)]) {
        for (file, text) in files {
            let at = dir.join(file);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        }
    }

    /// What `no_lib_violations` says over a project of `files`, and the folder it was in, gone since.
    fn no_lib_over(name: &str, files: &[(&str, &str)]) -> (std::path::PathBuf, Value) {
        let dir =
            std::env::temp_dir().join(format!("eess-py-waivers-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_files(&dir, files);
        let said = no_lib_violations(&dir.to_string_lossy());
        let _ = std::fs::remove_dir_all(&dir);
        (dir, said)
    }

    /// ADR-028 clauses 1 to 3: a waiver of the rule that waives nothing is a finding of it in every file of the project
    /// that holds one, a file the rule's selection does not choose among them: an error among the findings, which
    /// `check` throws for. A comment that waives a finding is none.
    #[test]
    fn a_waiver_that_waives_nothing_fails_the_rule_in_every_file_of_the_project() {
        let left_over = "# eess-exclude app/no-lib: lib.c was imported here once\nX = 1\n";
        let (dir, said) = no_lib_over(
            "stale",
            &[
                ("lib/c.py", "X = 1\n"),
                ("app/a.py", left_over),
                (
                    "app/b.py",
                    "# eess-exclude app/no-lib: b's own import\nimport lib.c\n",
                ),
                ("app/c.py", left_over),
                (
                    "tools/d.py",
                    "# eess-exclude app/no-lib: the tools may\nimport lib.c\n",
                ),
            ],
        );
        let found = said["result"]["violations"].as_array().unwrap();
        let places: Vec<(String, u64)> = found
            .iter()
            .map(|v| (from_dir(&dir, v), v["line"].as_u64().unwrap()))
            .collect();
        let every = [
            ("app/a.py".to_owned(), 1),
            ("app/c.py".to_owned(), 1),
            ("tools/d.py".to_owned(), 1),
        ];
        assert_eq!(places, every, "{said}");
        for stale in found {
            assert_eq!(
                (&stale["bypassFilters"], &stale["ruleId"]),
                (&json!(true), &json!("app/no-lib")),
                "{stale}"
            );
            assert!(
                stale["message"]
                    .as_str()
                    .unwrap()
                    .starts_with("This waiver waives nothing"),
                "{stale}"
            );
            assert!(
                stale["suggestion"]
                    .as_str()
                    .unwrap()
                    .starts_with("Remove the comment"),
                "{stale}"
            );
        }
    }

    /// A file's waivers are its own (the enforcement review of #398, its 1): `a.py`'s waiver leaves `b.py`'s finding, and
    /// `c.py`'s own waiver is read. Each held file's comments are named by that file, so the kernel's file check holds
    /// whatever finds the file.
    #[test]
    fn a_waiver_in_one_file_waives_nothing_in_another() {
        let (dir, said) = no_lib_over(
            "files",
            &[
                ("lib/c.py", "X = 1\n"),
                (
                    "app/a.py",
                    "# eess-exclude app/no-lib: a's own import\nimport lib.c\n",
                ),
                ("app/b.py", "X = 1\nimport lib.c\n"),
                (
                    "app/c.py",
                    "# eess-exclude app/no-lib: c's own import\nimport lib.c\n",
                ),
            ],
        );
        let left: Vec<(String, u64)> = said["result"]["violations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| (from_dir(&dir, v), v["line"].as_u64().unwrap()))
            .collect();
        assert_eq!(left, [("app/b.py".to_owned(), 2)], "{said}");
        // What comments waived is handed back, for the run that ends the command to count (its 2).
        let suppressions = said["suppressions"].as_array().unwrap();
        let waived: Vec<&str> = suppressions
            .iter()
            .map(|s| s["file"].as_str().unwrap())
            .collect();
        assert_eq!(waived.len(), 2, "{said}");
        assert!(
            waived[0].ends_with("app/a.py") && waived[1].ends_with("app/c.py"),
            "{said}"
        );
        // Each with the finding's line, which the run's notice names: not the waiver's.
        assert!(
            suppressions
                .iter()
                .all(|s| s["ruleId"] == "app/no-lib" && s["line"] == 2),
            "{said}"
        );
        // And with the waiver that did it, by its id and its line, for the run to know it is in use (ADR-028 clause 7).
        assert_eq!(
            suppressions[0]["waivers"],
            json!([["app/no-lib", 1]]),
            "{said}"
        );
    }

    /// Task 44: the terminals read `# eess-exclude` from the comments the project's read holds, through the kernel's one
    /// parser: a waiver above a finding waives it, one inside a literal waives nothing, one for another rule is not this
    /// one's, and one with no reason is the kernel's finding, whose remedy is written as Python writes a comment.
    #[test]
    fn the_terminals_read_the_waivers_from_the_projects_comments() {
        let dir = std::env::temp_dir().join(format!("eess-py-waivers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("app")).unwrap();
        std::fs::create_dir_all(dir.join("lib")).unwrap();
        std::fs::write(dir.join("lib/b.py"), "X = 1\n").unwrap();
        let cwd = dir.to_string_lossy().into_owned();
        // The lines `violations` leaves of `app/a.py`, each with its suggestion, on a handle of its own.
        let left = |text: &str| {
            std::fs::write(dir.join("app/a.py"), text).unwrap();
            no_lib_violations(&cwd)["result"]["violations"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| {
                    let suggestion = v["suggestion"].as_str().unwrap_or_default();
                    (v["line"].as_u64().unwrap(), suggestion.to_owned())
                })
                .collect::<Vec<_>>()
        };
        let lines = |text: &str| {
            left(text)
                .into_iter()
                .map(|(line, _)| line)
                .collect::<Vec<_>>()
        };
        assert_eq!(lines("import lib.b\nimport lib.b as c\n"), [1, 2]);
        assert_eq!(
            lines(
                "# eess-exclude app/no-lib: the one import it may make\nimport lib.b\nimport lib.b as c\n"
            ),
            [3]
        );
        assert_eq!(
            lines(
                "# eess-exclude-start app/no-lib: a region\nimport lib.b\nimport lib.b as c\n# eess-exclude-end\n"
            ),
            [0_u64; 0]
        );
        // What a literal holds is no comment, and a waiver of another rule is not this one's: the import stays found.
        for (held, line) in [
            (
                "X = '# eess-exclude app/no-lib: a string'\nimport lib.b\n",
                2,
            ),
            (
                "'''\n# eess-exclude app/no-lib: a docstring'''\nimport lib.b\n",
                3,
            ),
            (
                "Y = f'''{1}\n# eess-exclude app/no-lib: an f-string'''\nimport lib.b\n",
                3,
            ),
            (
                "Z = b'''\n# eess-exclude app/no-lib: bytes'''\nimport lib.b\n",
                3,
            ),
            (
                "# eess-exclude other/rule: another rule's\nimport lib.b\n",
                2,
            ),
        ] {
            assert_eq!(lines(held), [line], "{held}");
        }
        let undocumented = left("# eess-exclude app/no-lib\nimport lib.b\n");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(undocumented.len(), 1, "{undocumented:?}");
        assert_eq!(undocumented[0].0, 1);
        assert!(
            undocumented[0]
                .1
                .starts_with("Add a reason: # eess-exclude app/no-lib: <why>."),
            "{undocumented:?}"
        );
    }

    /// A member nested in another (the enforcement review of task 97, its B1): pytest run from `apps/a`
    /// collects `apps/a/zplugins/p`'s tests too, and puts their folder on its path beside `apps/a/tests`, so
    /// the plugin's `from helpers_x import Y` may be the host's helper there. Judged in every run that
    /// collects it, the file is red; in its own run alone, it was green. Each module is examined once.
    #[test]
    fn a_file_is_judged_in_every_run_that_collects_it() {
        let dir = std::env::temp_dir().join(format!("eess-py-runs-nested-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, text) in [
            ("apps/a/tests/helpers_x.py", "Y = 'a'\n"),
            ("apps/a/tests/test_a.py", "from helpers_x import Y\n"),
            ("apps/a/zplugins/p/tests/helpers_x.py", "Y = 'p'\n"),
            (
                "apps/a/zplugins/p/tests/test_p.py",
                "from helpers_x import Y\n",
            ),
            ("apps/a/zplugins/p/tests/broken.py", "def f(:\n"),
            ("apps/ab/x.py", ""),
        ] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
        let files = json!({ "chain": [step("files", json!(["apps/a/tests/**"]))] });
        let plan = json!({ "chain": chain("modules", json!([
            step("that", json!([])), step("resideIn", json!(["apps/a/zplugins/**"])),
            step("should", json!([])), step("notImport", json!([files])),
        ])) });
        let root = |path: &str| json!({ "path": path, "reason": "pytest's prepend rule" });
        let run = |folder: &str, roots: Value| json!({ "folder": folder, "reason": "the test's", "roots": roots });
        let asked = |runs: Value| {
            let request = json!({ "plan": plan, "environment": bare_environment(), "roots": [], "runs": runs });
            said_in(&dir, &request)
        };
        let nested = asked(json!([
            run(".", json!([])),
            run(
                "apps/a",
                json!([root("apps/a/tests"), root("apps/a/zplugins/p/tests")])
            ),
            run(
                "apps/a/zplugins/p",
                json!([root("apps/a/zplugins/p/tests")])
            ),
        ]));
        // A folder that shares the start of another's name is not in it: `apps/ab` is no part of `apps/a`.
        let prefix = asked(json!([run("apps/a", json!([root("apps/a/tests")]))]));
        let _ = std::fs::remove_dir_all(&dir);
        // Each subject examined once, and one that has no facts undecided once, though two runs judge it.
        assert_eq!(nested["examined"], 2, "{nested}");
        assert_eq!(nested["undecided"], 1, "{nested}");
        let at_p: Vec<&str> = nested["findings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| from_dir(&dir, f) == "apps/a/zplugins/p/tests/test_p.py")
            .map(|f| f["message"].as_str().unwrap())
            .collect();
        assert!(
            at_p.iter().any(|m| m.contains("apps/a/tests/helpers_x.py")),
            "{nested}"
        );
        assert_eq!(
            prefix["reason"],
            "no run of the request's `runs` holds `apps/ab/x.py`, so none would judge it: give a run of a folder that holds it, such as the project's",
            "{prefix}"
        );
    }

    #[test]
    fn a_run_collects_no_members_file_that_only_its_root_holds() {
        // The project's run whose root is the project's folder (its `tests/` a package) holds every member's
        // files, and collects none of them: pytest leaves the members to their own runs, and the host puts
        // no folder of theirs among its roots (the enforcement re-check of tasks 97, 56 and 57: N1).
        let dir = std::env::temp_dir().join(format!("eess-py-runs-root-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (file, text) in [
            ("tests/__init__.py", ""),
            ("tests/test_root.py", ""),
            ("apps/a/tests/conftest.py", "A = 1\n"),
            ("apps/b/tests/conftest.py", "B = 1\n"),
            ("apps/b/tests/test_b.py", "from conftest import *\n"),
        ] {
            std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            std::fs::write(dir.join(file), text).unwrap();
        }
        let files = json!({ "chain": [step("files", json!(["apps/a/**"]))] });
        let plan = json!({ "chain": chain("modules", json!([
            step("that", json!([])), step("resideIn", json!(["apps/b/**"])),
            step("should", json!([])), step("notImport", json!([files])),
        ])) });
        let root = |path: &str| json!({ "path": path, "reason": "pytest's prepend rule" });
        let run = |folder: &str, roots: Value| json!({ "folder": folder, "reason": "the test's", "roots": roots });
        let request = json!({ "plan": plan, "environment": bare_environment(), "roots": [], "runs": [
            run(".", json!([root(".")])),
            run("apps/a", json!([root("apps/a/tests")])),
            run("apps/b", json!([root("apps/b/tests")])),
        ] });
        let answer = said_in(&dir, &request);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(answer["examined"], 2, "{answer}");
        assert_eq!(answer["findings"], json!([]), "{answer}");
    }

    /// A `*` import gives the importing module a package only where the `__all__` it takes of lists `__package__` (bug 0962):
    /// the relative import after it is then not known, and after a `*` of any other list it is the module's own.
    #[test]
    fn only_a_star_of_a_list_that_holds_the_package_moves_a_relative_import() {
        let said = |listed: &str| {
            let name = format!(
                "eess-py-star-package-{}-{}",
                listed.len(),
                std::process::id()
            );
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            let write = |file: &str, text: &str| {
                let path = dir.join(file);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            };
            write("gives/__init__.py", "");
            write(
                "gives/listed.py",
                &format!("WHO = 0\n__all__ = [{listed}]\n"),
            );
            write("gives/util.py", "WHO = 1\n");
            write("takes/__init__.py", "");
            write("takes/util.py", "WHO = 2\n");
            let takes = "from gives.listed import *\nfrom .util import WHO\n";
            write("takes/star_listed.py", takes);
            let allowed = step("files", json!(["gives/listed.py", "takes/util.py"]));
            let steps = json!([
                step("that", json!([])),
                step("resideIn", json!(["takes/star_listed.py"])),
                step("should", json!([])),
                step("onlyImport", json!([{ "chain": [allowed] }])),
            ]);
            let answer = said_in(
                &dir,
                &json!({
                    "plan": { "chain": chain("modules", steps) }, "environment": bare_environment(),
                    "roots": [{ "path": ".", "reason": "the test's" }],
                }),
            );
            let _ = std::fs::remove_dir_all(&dir);
            let findings = answer["findings"].as_array().unwrap().clone();
            let words = |f: &Value| f["message"].as_str().unwrap_or_default().to_owned();
            findings.iter().map(words).collect::<Vec<String>>()
        };
        let moved = said("\"__package__\"");
        assert_eq!(moved.len(), 1, "{moved:?}");
        assert!(
            moved[0].contains("this module sets its own `__package__`"),
            "{moved:?}"
        );
        assert_eq!(said("\"WHO\""), Vec::<String>::new());
    }

    /// Names that are each given what a call of the other's `import_module` returns turn on each other, and one on itself: none
    /// is followed, and the rule is judged (bug 1009). A name given what `importlib.import_module` returns is the module.
    #[test]
    fn names_given_what_a_call_that_imports_by_name_returns() {
        let said = |uses: &str| {
            let name = format!("eess-py-held-{}-{}", uses.len(), std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("m.py"), "from os import getenv as fetch\n").unwrap();
            std::fs::write(dir.join("a.py"), uses).unwrap();
            let asks = [
                step("that", json!([])),
                step("resideIn", json!(["a.py"])),
                step("should", json!([])),
                step("notCall", json!(["os.getenv"])),
            ];
            let mut environment = bare_environment();
            environment["stdlib_module_names"] = json!(["os", "importlib"]);
            environment["named_stdlib_modules"] = json!({ "os": ["getenv"] });
            let mut request = json!({ "environment": environment });
            request["plan"] = json!({ "chain": chain("calls", json!(asks)) });
            request["roots"] = json!([{ "path": ".", "reason": "the test's" }]);
            let answer = said_in(&dir, &request);
            let _ = std::fs::remove_dir_all(&dir);
            let lines = answer["findings"].as_array().unwrap().iter();
            let lines = lines.map(|finding| finding["line"].as_u64().unwrap_or_default());
            lines.collect::<Vec<u64>>()
        };
        let held = "import importlib\nk = importlib.import_module('m')\nk.fetch('X')\n";
        assert_eq!(said(held), [3]);
        let turning = "a = b.import_module('m')\nb = a.import_module('m')\nk = k.import_module('m')\na.fetch('X')\nk.fetch('X')\n";
        assert_eq!(said(turning), Vec::<u64>::new());
    }
}

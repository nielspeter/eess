//! `exceptHandlers()` (plan 0686, task 40): which handlers catch broadly, and which are silent.
//!
//! A handler is broad where it catches every ordinary exception: a bare `except:`, or one that names the builtin `Exception`
//! or `BaseException`, alone or among others, by whatever name ([`crate::names`], as a call's and a decorator's), or a tuple
//! that holds one, wherever in the project it is written. It is silent where nothing it runs raises, calls, or reads the
//! exception it caught: what went wrong is then known to nobody.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::facts::{Facts, Handler, Reference, Tuples};
use crate::hints::reference_at;
use crate::modules::Modules;
use crate::names::{self, Asked, Asks, Names, OfItsOwn, hands_on, in_its_modules};

/// The classes that every ordinary exception is one of.
const BROAD: [&str; 2] = ["Exception", "BaseException"];

/// Which handlers are broad, asked of one project.
pub(crate) struct Broad<'r, 'p> {
    asked: Asked,
    modules: &'r Modules<'p>,
}

/// What gives a name what it holds, in the file where it is given.
struct Given<'f> {
    name: &'f str,
    tuples: Option<&'f Tuples>,
    /// The names it is given the value of, each by its index in the references.
    aliases: Vec<usize>,
    /// Whether nothing says what else it is given.
    value: bool,
    /// Whether it is given what says itself what it is, and is not broad: a class of its own.
    plain: bool,
}

/// What was found of what a name is given.
struct Holds {
    found: Broadly,
    /// Whether what is added to it there is broad, whatever it was given.
    is_added: bool,
    /// Whether it is broad there whichever value it has, but an import's, where it is given one or is added to.
    is_always: Option<bool>,
}

/// Whether a handler catches broadly.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Broadly {
    Yes,
    No,
    /// It may, why that is not known, and whether naming the exceptions in the handler itself settles it.
    Open(String, bool),
}

impl Broadly {
    /// What is known of one of two where either makes it so: of two reasons, the first.
    fn or(self, other: Broadly) -> Broadly {
        match (&self, &other) {
            (_, Broadly::Yes) | (Broadly::No, _) => other,
            _ => self,
        }
    }

    /// It, of what `name` may have or not: by which module it comes from, or what that gives it.
    fn perhaps(self, name: &str, by_roots: bool) -> Broadly {
        let why = if by_roots {
            format!(
                "which module `{name}` comes from turns on which root comes first, and it catches broadly in one"
            )
        } else {
            format!("`{name}` is given more than one value, and one of them catches broadly")
        };
        match self {
            Broadly::Yes => Broadly::Open(why, true),
            other => other,
        }
    }

    fn unread(name: &str) -> Broadly {
        Broadly::Open(format!("what `{name}` holds is not read"), true)
    }
}

/// What was found of each read asked of, by its file and its place: none yet of one whose own answer is being looked for,
/// which says nothing more of itself.
type Met = BTreeMap<(PathBuf, usize, usize), Broadly>;

impl<'r, 'p> Broad<'r, 'p> {
    pub(crate) fn new(modules: &'r Modules<'p>) -> Self {
        let asked = Asked::of(
            &BROAD.map(str::to_owned),
            std::iter::empty(),
            Asks::It,
            modules,
        );
        Broad { asked, modules }
    }

    /// Whether `handler`, in the file at `file`, is broad. One whose type is an expression, or a name of a value that nothing
    /// says (a parameter's), may be.
    pub(crate) fn judge(&self, handler: &Handler, facts: &Facts, file: &Path) -> Broadly {
        if handler.type_.is_none() {
            return Broadly::Yes;
        }
        let mut met = Met::new();
        let each = handler.catches.iter().map(|caught| {
            let read = caught.as_ref().and_then(|name| reference_at(facts, name));
            read.map_or_else(
                || Broadly::Open("what it catches is an expression".to_owned(), true),
                |read| self.holds(read, facts, file, &mut met),
            )
        });
        each.fold(Broadly::No, Broadly::or)
    }

    /// Whether what `read`, in the file at `file`, names is broad, or is a tuple that holds what is: as it is given there, and
    /// as a module of the project that it is taken from gives it.
    fn holds(&self, read: &Reference, facts: &Facts, file: &Path, met: &mut Met) -> Broadly {
        let key = (file.to_path_buf(), read.line, read.col);
        if let Some(known) = met.get(&key) {
            return known.clone();
        }
        met.insert(key.clone(), Broadly::No);
        let own = OfItsOwn::ByItsModule;
        let candidates = self.modules.candidates(read.into(), facts, file, own);
        let mut found = match names::names_one_of(&self.asked, &candidates, self.modules) {
            Names::Yes(_) => Broadly::Yes,
            Names::Open(why) => Broadly::Open(why, false),
            Names::No => Broadly::No,
        };
        // Whether each that it may be is broad.
        let (mut each, mut is_added) = (Vec::new(), false);
        // What an object holds (`errors.kinds` of what a call gave) is not followed.
        if let [name] = read.parts.as_slice() {
            let resolved = &read.resolved;
            let of_the_module =
                matches!(resolved.lookup, Some("global" | "name" | "class_or_global"))
                    && resolved.bound != Some("none");
            let by_a_star = || names::a_star_may_bind_too(facts, file, name, self.modules);
            let given = Given {
                name,
                tuples: resolved.tuples.as_deref(),
                aliases: resolved.aliases.clone(),
                value: resolved.value || of_the_module && by_a_star(),
                plain: resolved.plain,
            };
            let given = self.given(&given, facts, file, met);
            found = found.or(given.found);
            each.extend(given.is_always);
            is_added = given.is_added;
        }
        let builtins = &self.modules.resolver.environment().builtin_names;
        let mut by_roots = false;
        for name in candidates.every() {
            let (modules, last) = in_its_modules(name, file, self.modules);
            by_roots |= modules.len() > 1;
            // A name of one part is asked of by what it is given, but for a builtin's.
            if modules.is_empty() && (name.contains('.') || builtins.contains(name)) {
                each.push(self.asked.named(name).is_some());
            }
            for module in &modules {
                let Some((facts, path)) = module else {
                    found = found.or(Broadly::unread(last));
                    each.push(false);
                    continue;
                };
                let given = Given::by_its_module(last, facts, path, self.modules);
                let given = self.given(&given, facts, path, met);
                found = found.or(given.found);
                // A name by which a module hands on what it takes is none of its own: what it takes is among the others.
                if given.is_always.is_some() || !hands_on(facts, last) {
                    each.push(given.is_always.unwrap_or_default());
                }
            }
        }
        // Where each that it may be is broad, nothing turns on which it is.
        let is_always = candidates.are_all_known() && each.iter().all(|is_broad| *is_broad);
        if is_added || is_always && !each.is_empty() {
            found = Broadly::Yes;
        } else if !is_always {
            found = found.perhaps(&read.name, by_roots);
        }
        met.insert(key, found.clone());
        found
    }

    /// Whether what `given` gives a name, in the file at `file`, holds what is broad. What is added to a name it holds for
    /// certain, and of its values only one, which one is not said here.
    fn given(&self, given: &Given<'_>, facts: &Facts, file: &Path, met: &mut Met) -> Holds {
        let unread = || Broadly::unread(given.name);
        let mut holds = |at: Option<usize>| {
            let read = at.and_then(|at| facts.references.get(at));
            read.map_or_else(unread, |read| self.holds(read, facts, file, met))
        };
        let none = Tuples::default();
        let tuples = given.tuples.unwrap_or(&none);
        let mut one_of = |held: &Vec<Option<usize>>| {
            let each = held.iter().map(|at| holds(*at));
            each.fold(Broadly::No, Broadly::or)
        };
        let found = tuples
            .added
            .iter()
            .map(&mut one_of)
            .fold(Broadly::No, Broadly::or);
        let mut ways: Vec<Broadly> = tuples.tuples.iter().map(one_of).collect();
        ways.extend(given.aliases.iter().map(|at| holds(Some(*at))));
        ways.extend(given.value.then(unread));
        ways.extend(given.plain.then_some(Broadly::No));
        let is_added = found == Broadly::Yes;
        let is_always = is_added || ways.iter().all(|way| *way == Broadly::Yes);
        Holds {
            is_added,
            is_always: (is_added || !ways.is_empty()).then_some(is_always),
            found: ways.into_iter().fold(found, Broadly::or),
        }
    }
}

impl<'f> Given<'f> {
    /// What the module of `facts`, whose file is at `file`, gives its own name `name`.
    fn by_its_module(name: &'f str, facts: &'f Facts, file: &Path, modules: &Modules<'_>) -> Self {
        let tuples = facts.tuples.iter().find(|held| held.name == name);
        let aliases = facts.aliases.iter().filter(|alias| alias.name == name);
        let value = facts.values.iter().any(|value| value == name);
        Given {
            name,
            tuples: tuples.map(|held| &held.tuples),
            aliases: aliases.map(|alias| alias.reference).collect(),
            value: value
                || names::is_unheard_of(facts, name)
                || names::a_star_may_bind_too(facts, file, name, modules),
            plain: facts.plain.iter().any(|plain| plain == name),
        }
    }
}

/// Whether nothing that a handler runs raises, calls, or reads the exception it caught. Any call counts, for it may log.
pub(crate) fn is_silent(handler: &Handler) -> bool {
    !handler.raises && !handler.calls && !handler.uses
}

/// `notBeSilent()`: that `handler` is silent, or `None` where it is not.
pub(crate) fn silent(handler: &Handler) -> Option<String> {
    is_silent(handler).then(|| {
        format!(
            "`{}` is silent: it raises nothing, calls nothing and does not use the exception it catches",
            shown(handler)
        )
    })
}

/// A handler as a finding writes it: its first line, of a type written over several.
pub(crate) fn shown(handler: &Handler) -> String {
    let star = if handler.star { "*" } else { "" };
    match handler.type_.as_deref() {
        None => "except:".to_owned(),
        Some(type_) => match type_.split_once(['\n', '\r']) {
            None => format!("except{star} {type_}"),
            Some((first, _)) => format!("except{star} {}…", first.trim_end()),
        },
    }
}

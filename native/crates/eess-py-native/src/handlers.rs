//! `exceptHandlers()` (plan 0686, task 40): which handlers catch broadly, and which are silent.
//!
//! A handler is broad where it catches every ordinary exception: a bare `except:`, or one that names the builtin `Exception`
//! or `BaseException`, alone or among others, by whatever name ([`crate::names`], as a call's and a decorator's). It is silent
//! where nothing it runs raises, calls, or reads the exception it caught: what went wrong is then known to nobody.
use std::path::Path;

use crate::facts::{Facts, Handler, Reference};
use crate::hints::reference_at;
use crate::modules::Modules;
use crate::names::{self, Asked, Asks, Candidates, Names, OfItsOwn};

/// The classes that every ordinary exception is one of.
const BROAD: [&str; 2] = ["Exception", "BaseException"];

/// What makes a handler known whose exceptions are written elsewhere.
const NAME_THEM: &str = "name the exceptions in the handler itself";

/// Which handlers are broad, asked of one project.
pub(crate) struct Broad<'r, 'p> {
    asked: Asked,
    modules: &'r Modules<'p>,
}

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

    /// Whether `handler`, in the file at `file`, is broad, by the name that makes it so. One whose type is an
    /// expression, or a name of a value that no name says (`except ERRORS:` of a tuple), may be.
    pub(crate) fn judge(&self, handler: &Handler, facts: &Facts, file: &Path) -> Names {
        if handler.type_.is_none() {
            return Names::Yes(String::new());
        }
        let mut open = None;
        for caught in &handler.catches {
            let read = caught.as_ref().and_then(|name| reference_at(facts, name));
            let Some(read) = read else {
                open.get_or_insert(format!("what it catches is an expression; {NAME_THEM}"));
                continue;
            };
            let own = OfItsOwn::ByItsModule;
            let candidates = self.modules.candidates(read.into(), facts, file, own);
            match names::names_one_of(&self.asked, &candidates, self.modules) {
                Names::Yes(_) if self.may_be_its_own(read, facts, &candidates) => {
                    open.get_or_insert(format!(
                        "`{}` is given more than one value, and one of them catches broadly; {NAME_THEM}",
                        read.name
                    ));
                }
                Names::Yes(name) => return Names::Yes(name),
                // One that writes the builtin's own name has named it.
                Names::Open(why) if BROAD.contains(&read.name.as_str()) => {
                    open.get_or_insert(why);
                }
                Names::Open(why) => drop(open.get_or_insert(format!("{why}; {NAME_THEM}"))),
                Names::No if self.may_be_a_value(&candidates) => {
                    let why = format!("what `{}` holds is not read; {NAME_THEM}", read.name);
                    open.get_or_insert(why);
                }
                Names::No => {}
            }
        }
        open.map_or(Names::No, Names::Open)
    }

    fn may_be_a_value(&self, candidates: &Candidates) -> bool {
        let Some(origin) = &candidates.origin else {
            return candidates.may_be_a_value();
        };
        let walk = || {
            origin
                .meant(self.modules)
                .is_some_and(|meant| meant.may_be_a_value())
        };
        names::compare::both("a value", origin, || candidates.may_be_a_value(), walk)
    }

    fn may_be_its_own(&self, read: &Reference, facts: &Facts, candidates: &Candidates) -> bool {
        let old = || self.defines_it(read, facts, candidates);
        let Some(origin) = &candidates.origin else {
            return old();
        };
        let walk = || {
            origin
                .meant(self.modules)
                .is_some_and(|meant| !meant.definitions().is_empty())
        };
        names::compare::both("its own", origin, old, walk)
    }

    /// Whether a module of the project defines a class or a function by the name of `read` too, here or where it is taken from:
    /// which of the two it has is not known.
    fn defines_it(&self, read: &Reference, facts: &Facts, candidates: &Candidates) -> bool {
        let is_its_own = matches!(read.resolved.lookup, Some("global" | "name"));
        is_its_own && names::defines(facts, &read.name)
            || candidates
                .every()
                .into_iter()
                .any(|name| names::is_defined_there(name, self.modules))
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

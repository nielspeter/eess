//! `exceptHandlers()` (plan 0686, task 40): which handlers catch broadly, and which are silent.
//!
//! A handler is broad where it catches every ordinary exception: a bare `except:`, or one that names the builtin `Exception`
//! or `BaseException`, alone or among others, by whatever name ([`crate::names`], as a call's and a decorator's). It is silent
//! where nothing it runs raises, calls, or reads the exception it caught: what went wrong is then known to nobody.
use std::path::Path;

use eess_kernel::words::Words;

use crate::facts::{Facts, Handler, Reference};
use crate::hints::reference_at;
use crate::modules::Modules;
use crate::names::{Asked, Asks, Meant, Names, OfItsOwn, Valued};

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
            let own = OfItsOwn::ByItsModule;
            let meant = |read: &Reference| Meant::of(read.into(), file, own, self.modules);
            let Some((read, meant)) = read.and_then(|read| Some((read, meant(read)?))) else {
                open.get_or_insert(format!("what it catches is an expression; {NAME_THEM}"));
                continue;
            };
            match meant.is_one_of(&self.asked) {
                // Where a module of the project defines a class or a function by that name too, which of the two it has is not
                // known.
                Names::Yes(_) if !meant.definitions().is_empty() => {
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
                // What is taken of a value is passed over (`except held.Error:`), a limit that the page states: nearly all such
                // are a narrow exception's name already (bug 1234).
                Names::No if meant.valued() == Valued::Itself => {
                    let why = format!("what `{}` holds is not read; {NAME_THEM}", read.name);
                    open.get_or_insert(why);
                }
                Names::No => {}
            }
        }
        // What was not asked all of what is asked for is not known (ADR-016). No project can make it so today: what is asked for is
        // the builtins' `Exception` and `BaseException`, which no module of a project shadows, so what is left of them is never more
        // than their parts. Said all the same, so that running out is never silence.
        self.asked.ran_out().or(open).map_or(Names::No, Names::Open)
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

/// What to do about a silent handler. A waiver is offered by the id of the rule, for one that has none it waives nothing.
pub(crate) fn fix(id: Option<&str>, words: &Words) -> String {
    let raise = "Log the exception or raise it again";
    let narrow = "catch only the exceptions the code has an answer to";
    match id {
        Some(id) => format!(
            "{raise}, {narrow}, or waive it and say why: `{} {id}: <why>` on the line above the `except`.",
            words.waiver()
        ),
        None => format!("{raise}, or {narrow}."),
    }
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

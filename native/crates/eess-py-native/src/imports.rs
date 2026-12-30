//! What `notImport` and `onlyImport` say of a module's imports, and what is wrong with the targets they
//! are given (plan 0686, tasks 36 and 37; spike 0695 points 7, 8 and 11). What an import names is
//! [`crate::modules`]'s to say; here it is compared with what the rule names. What is not known is a cause
//! where the condition needs to know it, never an import that passes.
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use eess_kernel::glob::Glob;
use eess_kernel::words::Words;

use crate::defined::{Unchecked, declared_module, expired, found_of, no_module, perhaps_a_module};
use crate::facts::{
    AllChange, ByName, Call, Facts, Import, ImportContext, ImportKind, PYTEST_PLUGINS, Reference,
};
use crate::globs::{self, NamesNothing};
use crate::modules::{
    Asked, Borne, Declarable, Dependency, INSTALL_OR_CORRECT, Module, Modules, Named, Place,
    Settled, Thing, WhereBorne, folder_over,
};
use crate::names::{self, Meant, Names};
use crate::project;
use crate::resolve::{Decline, Found, ModuleOrigin, Root, first_name};
use crate::targets::Target;
use crate::words::{on_its_path, on_one_line, or_else, or_its_folder, parted, scripts_in};

/// What a condition says of one import, or of one call that imports.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Said {
    pub line: usize,
    pub message: String,
    /// What to do about it, where the condition finds it wrong and what it always says is not that. A cause's own words say it.
    pub advice: Option<String>,
    /// Whether the condition cannot judge it, rather than finds it wrong.
    pub cause: bool,
}

/// What the condition says of an import under one order of the roots, as [`Said`] does.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Answered {
    message: String,
    advice: Option<String>,
    cause: bool,
}

impl Answered {
    fn found(message: String, advice: Option<String>) -> Answered {
        Answered {
            message,
            advice,
            cause: false,
        }
    }

    fn cause(message: String) -> Answered {
        Answered {
            message,
            advice: None,
            cause: true,
        }
    }
}

/// What is wrong with a target of the rule, whatever the modules import.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Fault {
    /// The target names nothing, so the condition can never find what it was written for; and how much of the name
    /// is a module that is there, or the whole of it where it is no name a rule can ask for.
    Dead {
        message: String,
        fix: String,
        found: usize,
    },
    /// `.expectMissing()` declares a name that has a module, or one that the project bears.
    Expired(String),
    /// Whether the target names anything is not known.
    Open(String),
    /// What of a name that is there, or may be, no source says: disclosed, and no finding (`judge/rests.rs`).
    NotChecked(Unchecked),
}

/// Strong Kleene's three values: whether a target names what an import names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Answer {
    Yes,
    No,
    Unknown,
}

impl Answer {
    fn of(holds: bool) -> Answer {
        if holds { Answer::Yes } else { Answer::No }
    }

    /// Whether any of `answers` holds.
    fn any(answers: impl Iterator<Item = Answer>) -> Answer {
        let mut all = Answer::No;
        for answer in answers {
            match answer {
                Answer::Yes => return Answer::Yes,
                Answer::Unknown => all = Answer::Unknown,
                Answer::No => {}
            }
        }
        all
    }

    /// Whether all of `answers` hold.
    fn all(answers: impl Iterator<Item = Answer>) -> Answer {
        let not = |answer| match answer {
            Answer::Yes => Answer::No,
            Answer::No => Answer::Yes,
            Answer::Unknown => Answer::Unknown,
        };
        not(Answer::any(answers.map(not)))
    }
}

/// A target as it is compared, and as the rule writes it.
struct Compared<'r> {
    asks: Asks,
    target: &'r Target,
}

impl<'r> Compared<'r> {
    fn read(target: &'r Target, modules: &Modules<'_>) -> Result<Self, String> {
        let asks = match target {
            Target::Files(globs) => {
                let read = globs.iter().map(|glob| Glob::new(glob, false));
                Asks::Files(read.collect::<Result<_, _>>()?)
            }
            Target::ModulesNamed(names) => Asks::Modules(modules.asked(names)),
            Target::Stdlib => Asks::Owner(ModuleOrigin::Stdlib),
            Target::ThirdParty => Asks::Owner(ModuleOrigin::ThirdParty),
        };
        Ok(Compared { asks, target })
    }
}

/// The most names of a target that a finding lists: of more, it says the one that the import is.
const FEW: usize = 3;

enum Asks {
    Files(Vec<Glob>),
    Modules(Asked),
    Owner(ModuleOrigin),
}

/// An import as it is written, one name of it: `from .a import b as c`.
pub(crate) fn statement(import: &Import) -> String {
    let module = import.module.as_deref().unwrap_or_default();
    let renamed = import
        .asname
        .as_ref()
        .map_or_else(String::new, |asname| format!(" as {asname}"));
    let lazy = if import.lazy { "lazy " } else { "" };
    match (import.kind, &import.name) {
        (ImportKind::From, Some(name)) => {
            let dots = ".".repeat(usize::try_from(import.level).unwrap_or_default());
            format!("{lazy}from {dots}{module} import {name}{renamed}")
        }
        _ => format!("{lazy}import {module}{renamed}"),
    }
}

/// The functions that import the module of a name given alone, as `import` does, when they run. `__builtins__` is the
/// module of the builtins where a file runs, and its names where it is imported.
pub(crate) const AS_IMPORT: &[&str] = &[
    "importlib.import_module",
    "importlib.__import__",
    "__import__",
    "__builtins__.__import__",
];

/// The plugins of its own that pytest knows by a short name, `pytester` for `_pytest.pytester`: `builtin_plugins` of
/// `_pytest/config/__init__.py`, of pytest 7.0, 7.4, 8.4, 9.0 and 9.2 together. No module of the project is one by that name.
const BUILT_IN: &[&str] = &[
    "assertion",
    "cacheprovider",
    "capture",
    "debugging",
    "doctest",
    "faulthandler",
    "fixtures",
    "freeze_support",
    "helpconfig",
    "junitxml",
    "legacypath",
    "logging",
    "main",
    "mark",
    "monkeypatch",
    "nose",
    "pastebin",
    "pytester",
    "pytester_assertions",
    "python",
    "python_path",
    "pythonpath",
    "recwarn",
    "reports",
    "runner",
    "setuponly",
    "setupplan",
    "skipping",
    "stepwise",
    "subtests",
    "terminal",
    "terminalprogress",
    "threadexception",
    "tmpdir",
    "unittest",
    "unraisableexception",
    "warnings",
];

/// What helps where a name in `pytest_plugins` is no module's: pytest loads what an installed package registers with it
/// by itself, and refuses the plugin's module there as one it has by another name. Where that loading is turned off it is the other way
/// round: the plugin is gone with its name, and its module is taken (both run on pytest 9.2).
const BY_ENTRY_POINT: &str = "take it out of `pytest_plugins`, where it is an installed plugin's name to pytest, which loads each of those unasked, or write the plugin's module there instead, where the project turns that loading off (`PYTEST_DISABLE_PLUGIN_AUTOLOAD` or `--disable-plugin-autoload`)";

/// Each module that a change of `pytest_plugins` names (bug 0775): pytest imports it as `importlib.import_module` does, once it has
/// imported the module that names it, whichever file that is (a conftest, a test module, or a plugin that one of them
/// names). A list that is computed names none here, as a computed name given to `import_module` does not (ADR-026 clause 7);
/// neither does a name with an empty part (`.a`, or what follows the last comma of a text), which pytest refuses.
fn plugins(change: &AllChange) -> impl Iterator<Item = Importing<'_>> {
    let names = change.names.iter().flatten();
    let names = names.filter(|name| name.split('.').all(|part| !part.is_empty()));
    names.map(|name| {
        let module = if BUILT_IN.contains(&name.as_str()) {
            format!("_pytest.{name}")
        } else {
            name.clone()
        };
        Importing {
            line: change.line,
            written: format!("{PYTEST_PLUGINS} = [\"{name}\"]"),
            import: Some(Cow::Owned(import_of(&module, change.line))),
            scope: None,
            at: None,
            by_pytest: true,
        }
    })
}

/// One place where a module imports another: a name of an import statement, a call of what imports one
/// by name when it runs that is given a module's name, written out, or a name in `pytest_plugins`. A call given a name that is
/// computed is passed over, as every read of such a function that is no call is: eess-py judges the source as it is written (ADR-026).
pub(crate) struct Importing<'f> {
    pub line: usize,
    /// As it is written: `from .a import b as c`, `import_module("a.b")`.
    pub written: String,
    /// What it imports; `None` where the name is written out and the call does not write all that Python reads the module from.
    pub import: Option<Cow<'f, Import>>,
    /// The scope a call is in, for no statement says whether it runs only later.
    pub scope: Option<&'f str>,
    /// Which of the module's import statements it is, by its index in the facts; `None` for another.
    pub at: Option<usize>,
    /// Whether pytest makes it, of a name in `pytest_plugins`.
    pub by_pytest: bool,
}

impl Importing<'_> {
    /// Why what it imports is not known, where the call writes the name and not all of the rest.
    pub(crate) fn not_known(&self) -> String {
        format!(
            "what `{}` imports is not known: {UNWRITTEN}; write an import statement, or leave this module out of the rule: better, move the call into a module of its own and leave that one out, so the rule still judges this module's other imports",
            self.written
        )
    }
}

/// Why a call that writes a module's name out imports what is not known.
pub(crate) const UNWRITTEN: &str = "it is given a module's name that is written out, and what Python reads that name from, or takes of it, is not: the package of a relative name, a level, or a `fromlist` that is no list of names";

/// The names by which the code of the project may call one of those functions: their own, and each that an import or an
/// assignment in it gives another of these names (`import_module as load`, `run = load`). By names alone, whatever module they
/// are of, so a read of none of them is none of those functions.
pub(crate) fn called_by(facts: &[&Facts]) -> BTreeSet<String> {
    // Each name that an import or an assignment gives another, by that other.
    let mut gives: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for facts in facts {
        let renamed = facts.imports.iter().filter_map(|import| {
            let name = import.name.as_deref()?;
            Some((name, import.asname.as_deref()?))
        });
        let given = facts.aliases.iter().filter_map(|alias| {
            let read = facts.references.get(alias.reference)?;
            Some((read.parts.last()?.as_str(), alias.name.as_str()))
        });
        for (from, to) in renamed.chain(given) {
            gives.entry(from).or_default().push(to);
        }
    }
    let own = AS_IMPORT.iter();
    let mut waiting: Vec<&str> = own.map(|name| names::last_part(name)).collect();
    let mut names = BTreeSet::new();
    while let Some(name) = waiting.pop() {
        if names.insert(name.to_owned()) {
            waiting.extend(gives.get(name).into_iter().flatten());
        }
    }
    names
}

/// Whether `read` may name one of those functions: by its last name, or by that of a read it is given.
fn may_be_one(read: &Reference, facts: &Facts, file: &Path, modules: &Modules<'_>) -> bool {
    let (names, all_read) = modules.called_by();
    let (mut met, mut queue) = (BTreeSet::new(), vec![read]);
    while let Some(read) = queue.pop() {
        if read.parts.last().is_some_and(|last| names.contains(last)) {
            return true;
        }
        let mut imports = read.resolved.imports.iter();
        let mut imports = imports.by_ref().filter_map(|at| facts.imports.get(*at));
        // A file that the walk did not keep may give one another name, which is not among these.
        if !all_read && read.resolved.declined == Some("star-import") {
            return true;
        }
        if imports.any(|import| {
            let taken = import.name.as_ref();
            taken.is_some_and(|name| names.contains(name))
                || !all_read && modules.is_from_the_project(file, import)
        }) {
            return true;
        }
        let given = read.resolved.aliases.iter();
        let given = given.filter(|at| met.insert(**at));
        queue.extend(given.filter_map(|at| facts.references.get(*at)));
    }
    false
}

/// Each place where the module `facts`, read at `file`, imports another. `from __future__ import …` tells the
/// compiler how to read the file: no import. A call given a module's name that is written out imports it as `import` does,
/// whatever else it is given, where that says all Python reads the module from, and imports what is not known where it does not;
/// a call given a name that is computed, and a read that hands such a function on, are passed over.
pub(crate) fn importing<'f>(
    file: &Path,
    facts: &'f Facts,
    modules: &Modules<'_>,
) -> Vec<Importing<'f>> {
    let future =
        |import: &&Import| import.level == 0 && import.module.as_deref() == Some("__future__");
    let statements = facts.imports.iter().enumerate();
    let statements = statements.filter(|(_, import)| !future(import));
    let statements = statements.map(|(at, import)| Importing {
        line: import.line,
        written: statement(import),
        import: Some(Cow::Borrowed(import)),
        scope: None,
        at: Some(at),
        by_pytest: false,
    });
    let as_imports = modules.imports_by_name();
    // One that a name of the module is assigned, by a statement on its line, is followed wherever that name is read, here and by
    // another module of the project; a `:=` hands it on besides.
    let variables = facts.variables.iter().filter(|variable| variable.has_value);
    let variables: BTreeSet<(&str, usize)> = variables
        .map(|variable| (variable.qualname.as_str(), variable.line))
        .collect();
    let assigned = facts.aliases.iter().filter(|alias| {
        let read = facts.references.get(alias.reference);
        read.is_some_and(|read| variables.contains(&(alias.name.as_str(), read.line)))
    });
    let given: BTreeSet<usize> = assigned.map(|alias| alias.reference).collect();
    let reads = facts.references.iter().enumerate();
    let reads = reads.filter_map(move |(at, read)| {
        if given.contains(&at) || !may_be_one(read, facts, file, modules) {
            return None;
        }
        // What the read names is asked as `notCall` asks it: through assignments, and the project's own re-exports.
        let own = names::OfItsOwn::ByItsModule;
        let meant = Meant::of(read.into(), file, own, modules)?;
        // One that is such a function for certain, called with a module's name that is written out.
        let Names::Yes(function) = meant.is_one_of(as_imports) else {
            return None;
        };
        let call = called(read, facts)?;
        let by_name = match function.as_str() {
            "importlib.import_module" => call.as_import_module.as_ref()?,
            _ => call.as_import.as_ref()?,
        };
        let written = on_one_line(&read.name, &read.parts);
        let made = |written: String, import: Option<Import>| Importing {
            line: read.line,
            written,
            import: import.map(Cow::Owned),
            scope: Some(&read.resolved.scope),
            at: None,
            by_pytest: false,
        };
        Some(match by_name {
            ByName::Module(name) => {
                let import = import_of(name, read.line);
                vec![made(format!("{written}(\"{name}\")"), Some(import))]
            }
            // Each name of the list is taken of the module as `from module import name` takes it.
            ByName::From(module, names) => {
                let each = names.iter().map(|name| {
                    let import = Import {
                        kind: ImportKind::From,
                        name: Some(name.clone()),
                        ..import_of(module, read.line)
                    };
                    let shown = format!("{written}(\"{module}\", fromlist=[\"{name}\"])");
                    made(shown, Some(import))
                });
                each.collect()
            }
            ByName::Unwritten => vec![made(written, None)],
            // The module is written, and what the call takes of it is not: not known either.
            ByName::Of(_) => vec![made(written, None)],
        })
    });
    let named = facts.pytest_plugins.iter().flat_map(plugins);
    statements.chain(reads.flatten()).chain(named).collect()
}

/// The call that `read` is the callee of.
fn called<'f>(read: &Reference, facts: &'f Facts) -> Option<&'f Call> {
    let at = |call: &&Call| (call.line, call.col) == (read.line, read.col);
    let from = facts
        .calls
        .partition_point(|call| (call.line, call.col) < (read.line, read.col));
    let mut here = facts.calls.get(from..)?.iter().take_while(at);
    here.find(|call| call.parts.as_ref() == Some(&read.parts))
}

/// What a name is that is given what a call of a dotted name returns, where the call may import a module by a name written out.
pub(crate) enum Held {
    /// The module: the import that the call makes, written as the statement that binds the name to the same.
    Import(Import),
    /// The module, unless the call is of another function than one that imports by name: the same import, and why which
    /// function it is is not known.
    Perhaps(Import, String),
    /// What nobody knows, and why: the call writes a module's name and not all that Python reads the module from.
    NotKnown(String),
}

/// What a name is given by the call at `at` among the module's calls, written as the statement that binds `name` to the same
/// (bug 1009): `import m as name` for `importlib.import_module("m")`, and for `__import__("m")` with a `fromlist`, which return
/// the module; `import a.b` for `__import__("a.b")`, which returns `a`. Which function the call is of is asked as [`importing`]
/// asks it (through `as` and an assignment, and what the project's own modules hand on). Where that is not known (a `*` import
/// may bind `__import__`), the name is the module in doubt, by each of the two ways such a function reads what it is given; and
/// where the call does not write out all that Python reads the module from, what it returns is not known, as the import is not
/// to the rules of imports. Nothing where the call is none of those functions, or writes no name: what it returns is then what
/// any call returns, which no name says. One asked while it is being asked (`a = b.import_module("x")` where `b` is given what a
/// call of `a.import_module` returns) is nothing either.
pub(crate) fn held_import(
    at: usize,
    name: &str,
    facts: &Facts,
    file: &Path,
    modules: &Modules<'_>,
) -> Vec<Held> {
    let asked = || {
        let call = facts.calls.get(at)?;
        let parts = call.parts.as_ref()?;
        let place = (call.line, call.col);
        let reads = &facts.references;
        let from = reads.partition_point(|read| (read.line, read.col) < place);
        let here = reads.get(from..)?.iter();
        let mut here = here.take_while(|read| (read.line, read.col) == place);
        let read = here.find(|read| &read.parts == parts)?;
        if !may_be_one(read, facts, file, modules) {
            return None;
        }
        let function = modules.holding(file, at, || {
            let own = names::OfItsOwn::ByItsModule;
            let meant = Meant::of(read.into(), file, own, modules)?;
            Some(meant.is_one_of(modules.imports_by_name()))
        })?;
        Some((call, read, function))
    };
    let Some((call, read, function)) = asked() else {
        return Vec::new();
    };
    let called = on_one_line(&read.name, &read.parts);
    let returned = |by_name: &Option<ByName>, itself: bool, doubt: Option<&str>| {
        let (module, itself) = match by_name.as_ref()? {
            ByName::Module(module) => (module, itself),
            ByName::From(module, _) | ByName::Of(module) if !itself => (module, true),
            ByName::From(..) | ByName::Of(_) => return None,
            ByName::Unwritten => {
                let unwritten = format!(
                    "what `{called}` imports, which it comes from, is not known: {UNWRITTEN}; write an import statement"
                );
                return Some(Held::NotKnown(doubt.map_or(unwritten, str::to_owned)));
            }
        };
        let import = Import {
            asname: itself.then(|| name.to_owned()),
            ..import_of(module, call.line)
        };
        Some(match doubt {
            None => Held::Import(import),
            Some(why) => Held::Perhaps(import, why.to_owned()),
        })
    };
    let held = match &function {
        Names::Yes(function) if function == "importlib.import_module" => {
            [returned(&call.as_import_module, true, None), None]
        }
        Names::Yes(_) => [returned(&call.as_import, false, None), None],
        // Which of them it would be is not known either: each reads what it is given in its own way.
        Names::Open(why) => [
            returned(&call.as_import_module, true, Some(why)),
            returned(&call.as_import, false, Some(why)),
        ],
        Names::No => [None, None],
    };
    held.into_iter().flatten().collect()
}

/// `import name`, on this line.
pub(crate) fn import_of(name: &str, line: usize) -> Import {
    Import {
        line,
        kind: ImportKind::Import,
        module: Some(name.to_owned()),
        level: 0,
        name: None,
        asname: None,
        lazy: false,
        eager: true,
        context: ImportContext::default(),
        made: [0..0, 0..0],
    }
}

/// One of the two import conditions, its targets read: `notImport`, or `onlyImport` (`only`).
pub(crate) struct Condition<'r, 'p> {
    only: bool,
    targets: Vec<Compared<'r>>,
    missing: &'r BTreeSet<&'r String>,
    modules: &'r Modules<'p>,
    /// What it met of the names the rule declares missing, as it judged ([`Declared`]).
    declared: RefCell<Declared>,
    /// [`Modules::holds_an_import_installed`], asked once.
    installed: OnceCell<bool>,
}

/// What an import condition met of the names its rule declares missing (plan 0686, task 92; spike 1048): which of them an
/// import that nothing holds is of, where no such import is the declaration is stale; and how many imports each settled into
/// a pass, which a run says beside its verdict.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Declared {
    pub met: BTreeSet<String>,
    pub passed: BTreeMap<String, usize>,
}

impl<'r, 'p> Condition<'r, 'p> {
    pub(crate) fn new(
        only: bool,
        targets: &'r [Target],
        missing: &'r BTreeSet<&'r String>,
        modules: &'r Modules<'p>,
    ) -> Result<Self, String> {
        let compared = targets.iter().map(|target| Compared::read(target, modules));
        Ok(Condition {
            only,
            targets: compared.collect::<Result<_, _>>()?,
            missing,
            modules,
            declared: RefCell::default(),
            installed: OnceCell::new(),
        })
    }

    /// What it met of the names the rule declares missing, of the modules judged so far.
    pub(crate) fn declared(&self) -> Declared {
        self.declared.borrow().clone()
    }

    /// `said`, the cause of an import whose first part nothing holds, with what a declaration would do about it (spike 1048, its
    /// third step; the words as decided 2026-12-27). To install the package stays first. The declaration is offered with its
    /// condition, where the name can be declared, and not where the environment holds none of what the project imports, for there
    /// the environment is what is wrong. Under `notImport(files(…))` (`files`) a declaration settles nothing, and the root or the
    /// module's name does; under `onlyImport(thirdParty())` the rule must allow the name too. `borne`: a file of the project
    /// bears the name, which the cause says already.
    fn or_declared(&self, said: String, thing: &Thing, files: bool, borne: bool) -> String {
        let Thing::Unplaced {
            names,
            missing: true,
            ..
        } = thing
        else {
            return said;
        };
        let first = names.first().map(|name| first_name(name));
        let Some(first) =
            first.filter(|first| !borne && self.modules.declarable(first) == Declarable::Yes)
        else {
            return said;
        };
        const WHERE: &str = "where no environment that runs these rules has it";
        let words = self.modules.words;
        let declare = words.called("expectMissing", &[&first]);
        let others =
            |target: &Compared<'_>| matches!(target.asks, Asks::Owner(ModuleOrigin::ThirdParty));
        let other = if files {
            "give the folder it is imported from as a root, or forbid the module by its name, where a file of the project is meant".to_owned()
        } else if !*self
            .installed
            .get_or_init(|| self.modules.holds_an_import_installed())
        {
            // No declaration is offered, in either of its forms, where the environment is what is wrong.
            return said;
        } else if self.only && self.targets.iter().any(others) {
            let named = words.called("modulesNamed", &[&first]);
            format!("allow it by name too ({named}) and declare it missing with .{declare} {WHERE}")
        } else {
            format!("declare it missing with .{declare} {WHERE}")
        };
        or_else(&said, &other)
    }

    /// The name the rule declares missing that an import nothing holds is of, by its names (`m` and, of `from m import x`,
    /// `m.x`): the import's module itself, or a package over it. It is met, whatever else holds.
    fn declared_of(&self, names: &[String]) -> Option<&'r String> {
        let module = names.first()?;
        let over = |declared: &&&String| {
            let under = module.strip_prefix(declared.as_str());
            under.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        let declared = self.missing.iter().find(over).copied()?;
        self.declared.borrow_mut().met.insert(declared.clone());
        Some(declared)
    }

    /// [`Condition::declared_of`], where the declaration may settle the import: nothing holds the name's first part, no finder
    /// may serve it, and nothing of the project's could bear it ([`Modules::declarable`], which is asked of the name, and so
    /// answers for an import that is relative or declined as for any other). A declaration that is contradicted, or of a
    /// name whose first part is found, settles nothing: the import is judged as if it were not there.
    fn settled_by(&self, thing: &Thing) -> Option<&'r String> {
        let Thing::Unplaced { names, .. } = thing else {
            return None;
        };
        let declared = self.declared_of(names)?;
        (self.modules.declarable(declared) == Declarable::Yes).then_some(declared)
    }

    /// What the condition says of the imports of the module `facts`, read at `file`.
    pub(crate) fn judge(&self, file: &Path, facts: &Facts) -> Vec<Said> {
        importing(file, facts, self.modules)
            .iter()
            .filter_map(|importing| match &importing.import {
                Some(import) => self.say(file, importing, import),
                None => Some(Said {
                    line: importing.line,
                    message: importing.not_known(),
                    advice: None,
                    cause: true,
                }),
            })
            .collect()
    }

    /// What the condition says of one import: what it says under every order of the roots, where that is
    /// one answer.
    fn say(&self, file: &Path, importing: &Importing<'_>, import: &Import) -> Option<Said> {
        let written = importing.written.as_str();
        let kept = self.modules.readings(file, import);
        let (readings, every) = (&kept.0, kept.1);
        if !every {
            // An order not tried may answer otherwise: running out is a finding, never a pass (ADR-016).
            return Some(Said {
                line: import.line,
                message: format!("what `{written}` imports is not known: {TOO_MANY}"),
                advice: None,
                cause: true,
            });
        }
        let mut answers: Vec<Option<Answered>> = readings
            .iter()
            .map(|named| {
                if self.only {
                    self.allowed(written, import, named)
                } else {
                    self.forbidden(file, written, named)
                }
            })
            .collect();
        answers.sort();
        answers.dedup();
        // An import that passes because the rule declares its name missing is counted, for the run to say.
        if let ([None], Some(declared)) = (
            answers.as_slice(),
            readings
                .first()
                .and_then(|named| self.settled_by(&named.module)),
        ) {
            *self
                .declared
                .borrow_mut()
                .passed
                .entry(declared.clone())
                .or_default() += 1;
        }
        let answered = match answers.as_slice() {
            [one] => one.clone()?,
            // Found wrong under each of them: whichever it is, it is said once.
            [Some(first), ..]
                if answers
                    .iter()
                    .all(|answer| matches!(answer, Some(Answered { cause: false, .. }))) =>
            {
                first.clone()
            }
            // Not known under each for a reason of its own, too: the reason of one order is not said as if it held under all (bug 0927).
            _ => {
                let which = turns_on_the_roots(self.modules, readings);
                Answered::cause(format!("what `{written}` imports is not known: {which}"))
            }
        };
        let Answered {
            mut message,
            advice,
            cause,
        } = answered;
        // pytest asks first which installed plugin has an entry point of that name, and eess-py reads none.
        let module = import.module.as_deref().unwrap_or_default();
        if cause && importing.by_pytest && !module.contains('.') {
            message = or_else(&message, BY_ENTRY_POINT);
        }
        Some(Said {
            line: import.line,
            message,
            advice,
            cause,
        })
    }

    /// `notImport`: an import that names a module some target names, the submodule before the module
    /// it is imported from; or why that is not known.
    fn forbidden(&self, file: &Path, written: &str, named: &Named) -> Option<Answered> {
        let depends = named.depends_on();
        let (module, others) = depends.split_first()?;
        let holds_one = others
            .iter()
            .any(|other| matches!(other.thing, Thing::Module(_)));
        // The first of them that is not known, and each target that leaves it so.
        let mut open: Option<(&Thing, Vec<&Compared<'_>>)> = None;
        for Dependency { thing, .. } in others.iter().chain([module]) {
            // A namespace package holds no code: whose a module of it is, the module says.
            let passed_through = holds_one
                && std::ptr::eq(*thing, module.thing)
                && matches!(thing, Thing::Module(module) if module.namespace);
            for target in &self.targets {
                if passed_through && matches!(target.asks, Asks::Owner(_)) {
                    continue;
                }
                match self.forbids(target, thing) {
                    Answer::Yes => {
                        let is_it = |module: &Module, place: &Place, path: &String| {
                            names_path(&target.asks, module, place, path)
                        };
                        let message = format!(
                            "`{written}` imports {}, which the rule forbids: {}",
                            self.shown(thing, &is_it),
                            self.matched(target.target, thing)
                        );
                        return Some(Answered::found(message, None));
                    }
                    Answer::Unknown => match &mut open {
                        None => open = Some((thing, vec![target])),
                        Some((first, by)) if std::ptr::eq(*first, *thing) => by.push(target),
                        Some(_) => {}
                    },
                    Answer::No => {}
                }
            }
        }
        open.map(|(thing, by)| {
            let bearer = self.bearer(file, thing, &by);
            let said = cause(self.modules, written, thing, bearer.as_ref());
            let files = by
                .iter()
                .any(|target| matches!(target.asks, Asks::Files(_)));
            Answered::cause(self.or_declared(said, thing, files, bearer.is_some()))
        })
    }

    /// What of the project's bears the name of `thing`, which nothing holds, by its path, where that is why each of `by`, the
    /// targets that leave the import open, cannot say that it is none of theirs. Whose a package is that is not installed
    /// (`thirdParty()`) no name says, so there it is not why, and no root is spoken of: over `docs/yaml/` one would make
    /// `import yaml` the project's, and the rule green.
    fn bearer(&self, file: &Path, thing: &Thing, by: &[&Compared<'_>]) -> Option<Borne> {
        let Thing::Unplaced {
            names,
            missing: true,
            where_borne: Some(_),
            ..
        } = thing
        else {
            return None;
        };
        let each = by.iter().map(|target| self.bears(file, names, target));
        let each: Option<Vec<Borne>> = each.collect();
        each?.into_iter().next()
    }

    /// What of the project's bears one of `names` and keeps `target` from saying that it is none of its own: the very file that
    /// the target forbids, by a root nobody gave; or, where the target's modules are all another's, what has only the name.
    fn bears(&self, file: &Path, names: &[String], target: &Compared<'_>) -> Option<Borne> {
        for name in names {
            let mut rivals = self.modules.bearing(name, file, &[]).into_iter();
            let forbidden = rivals.find(|rival| names_rival(&target.asks, rival) == Answer::Yes);
            if let Some(path) = forbidden.as_ref().and_then(|rival| rival.paths.first()) {
                return Some(self.modules.borne_whole(path, name));
            }
        }
        let first = names.first()?;
        let turns_on_it = self.settles(target.target, first) == Settled::ButForTheProject;
        let bearer = self.modules.bears(first);
        bearer.filter(|_| turns_on_it)
    }

    /// `onlyImport`: an import that names a module no target names, or why that is not known. It asks for
    /// the submodule alone where the package binds nothing else by its name.
    fn allowed(&self, written: &str, import: &Import, named: &Named) -> Option<Answered> {
        let mut open = None;
        let asked = named.depends_on().into_iter();
        for Dependency { thing, .. } in asked.filter(|named| !named.runs_only) {
            match self.allows(thing, import.context.try_import_error) {
                Answer::Yes => {}
                Answer::Unknown => open = open.or(Some(thing)),
                Answer::No => {
                    let targets: Vec<String> = self
                        .targets
                        .iter()
                        .map(|target| target.target.describe())
                        .collect();
                    let is_it = |module: &Module, place: &Place, _: &String| {
                        let names = |target: &Compared<'_>| {
                            names_place(&target.asks, module, Some(place)) == Answer::Yes
                        };
                        !self.targets.iter().any(names)
                    };
                    let message = format!(
                        "`{written}` imports {}, which is none of what the rule allows: {}",
                        self.shown(thing, &is_it),
                        targets.join(" or ")
                    );
                    return Some(Answered::found(message, None));
                }
            }
        }
        open.map(|thing| {
            let said = cause(self.modules, written, thing, None);
            Answered::cause(self.or_declared(said, thing, false, false))
        })
    }

    /// A target that names `thing`, as the finding says it: whole where it has a few names, and else the first that does.
    fn matched(&self, target: &Target, thing: &Thing) -> String {
        let each = target.each();
        let names_it = |one: &&Target| {
            let one = Compared::read(one, self.modules);
            one.is_ok_and(|one| self.forbids(&one, thing) == Answer::Yes)
        };
        let one = each.iter().filter(|_| each.len() > FEW).find(names_it);
        one.map_or_else(
            || target.describe(),
            |one| format!("{}, one of {}", one.describe(), each.len()),
        )
    }

    /// Whether a target names any of what `thing` is.
    fn forbids(&self, target: &Compared<'_>, thing: &Thing) -> Answer {
        match (thing, &target.asks) {
            (Thing::Module(module), asks) => forbids_module(asks, module),
            (Thing::Perhaps { spans: true, .. }, Asks::Owner(_)) => Answer::Unknown,
            (Thing::Perhaps { rivals, .. }, asks @ Asks::Files(_))
                if rivals
                    .iter()
                    .any(|rival| names_rival(asks, rival) == Answer::Yes) =>
            {
                Answer::Unknown
            }
            (Thing::May { modules, .. }, asks) => {
                let known = modules
                    .iter()
                    .all(|module| forbids_module(asks, module) == Answer::No);
                if known { Answer::No } else { Answer::Unknown }
            }
            (Thing::Perhaps { name, .. }, Asks::Modules(asked)) if asked.holds(name) => {
                Answer::Unknown
            }
            (
                Thing::Perhaps {
                    owner: None | Some(ModuleOrigin::Project),
                    ..
                },
                Asks::Files(_),
            ) => Answer::Unknown,
            // Whose it is, the module it is imported from says, which is asked beside it.
            (Thing::Perhaps { .. }, _) => Answer::No,
            (Thing::Unplaced { names, missing, .. }, Asks::Modules(asked)) => {
                let first = names.first().map(String::as_str).unwrap_or_default();
                // Asked first: an import of a declared name is met, whichever answer follows.
                let declared = self.settled_by(thing).is_some();
                if asked.holds(first) {
                    Answer::Yes
                } else if declared {
                    // Declared missing: it is what its names say, `m.x` of `from m import x` too (spike 1048, D2).
                    Answer::of(names.iter().any(|name| asked.holds(name)))
                } else if *missing && self.settles(target.target, first) == Settled::Yes {
                    Answer::No
                } else {
                    Answer::Unknown
                }
            }
            // Declared missing, it is no module of the standard library, which is known by name; and it is somebody else's,
            // which is the direction that finds. Whether a file of the project is it stays not known (spike 1048, D3).
            (Thing::Unplaced { .. }, Asks::Owner(owner)) if self.settled_by(thing).is_some() => {
                Answer::of(*owner == ModuleOrigin::ThirdParty)
            }
            (Thing::Unplaced { .. }, _) => Answer::Unknown,
        }
    }

    /// Whether the name `name`, which nothing holds, is certainly none of what `target` names.
    fn settles(&self, target: &Target, name: &str) -> Settled {
        let Target::ModulesNamed(names) = target else {
            return Settled::No;
        };
        let declared = |name: &str| self.missing.iter().any(|missing| *missing == name);
        self.modules.settles(names, &first_name(name), &declared)
    }

    /// Whether some target names each file `thing` is. `optional`: the code handles its absence.
    fn allows(&self, thing: &Thing, optional: bool) -> Answer {
        let some = |answer: &dyn Fn(&Asks) -> Answer| {
            Answer::any(self.targets.iter().map(|target| answer(&target.asks)))
        };
        match thing {
            Thing::Module(module) => self.allows_module(module),
            Thing::May { modules, .. } => {
                let known = modules
                    .iter()
                    .all(|module| self.allows_module(module) == Answer::Yes);
                if known { Answer::Yes } else { Answer::Unknown }
            }
            Thing::Perhaps {
                name,
                owner,
                spans,
                rivals,
                ..
            } => {
                let named = some(&|asks| match (asks, owner) {
                    (Asks::Owner(_), _) if *spans => Answer::Unknown,
                    (Asks::Modules(asked), _) => Answer::of(asked.holds(name)),
                    (_, None) | (Asks::Files(_), Some(ModuleOrigin::Project)) => Answer::Unknown,
                    (Asks::Files(_), _) => Answer::No,
                    (Asks::Owner(asked), Some(owner)) => Answer::of(asked == owner),
                });
                if named == Answer::Yes && !self.allows_each(rivals) {
                    Answer::Unknown
                } else {
                    named
                }
            }
            // Declared missing, it is what its name says: allowed where the rule allows the name, and none of the project's
            // files nor of the standard library. Whether it is third-party stays not known: that would pass on elimination
            // (spike 1048).
            Thing::Unplaced { names, .. } if self.settled_by(thing).is_some() => {
                some(&|asks| match (asks, names.first()) {
                    (Asks::Modules(asked), Some(first)) if asked.holds(first) => Answer::Yes,
                    (Asks::Modules(asked), Some(_))
                        if names.iter().any(|name| asked.holds(name)) =>
                    {
                        Answer::Unknown
                    }
                    (Asks::Owner(ModuleOrigin::ThirdParty | ModuleOrigin::Project), _) => {
                        Answer::Unknown
                    }
                    _ => Answer::No,
                })
            }
            // An import that resolves to nothing is broken whatever it would name, so a name that is
            // allowed does not settle it, but for one the code handles the absence of.
            Thing::Unplaced { .. } if !optional => Answer::Unknown,
            Thing::Unplaced { names, .. } => some(&|asks| match (asks, names.first()) {
                (Asks::Modules(asked), Some(first)) if asked.holds(first) => Answer::Yes,
                (Asks::Modules(asked), Some(_)) if !names.iter().any(|name| asked.holds(name)) => {
                    Answer::No
                }
                (Asks::Owner(ModuleOrigin::Stdlib), Some(_)) => Answer::No,
                _ => Answer::Unknown,
            }),
        }
    }

    /// Whether each file of `module` is one some target names.
    fn allows_module(&self, module: &Module) -> Answer {
        let all = Answer::all(places(module).map(|place| {
            Answer::any(
                self.targets
                    .iter()
                    .map(|target| names_place(&target.asks, module, place)),
            )
        }));
        match all {
            // What may be found in its place is not allowed, or is not known.
            Answer::Yes if module.replaced.is_some() || !self.allows_each(&module.rivals) => {
                Answer::Unknown
            }
            all => all,
        }
    }

    /// Whether some target names each file of the project that bears a module's name.
    fn allows_each(&self, rivals: &[Arc<Place>]) -> bool {
        rivals.iter().all(|rival| {
            let names = |target: &Compared<'_>| names_rival(&target.asks, rival) == Answer::Yes;
            self.targets.iter().any(names)
        })
    }

    /// A module an import names, with the project's file it is, where it is one: of several, as of a package spread over
    /// some folders, one that `is_it`, which the finding is about, and that holds Python; and of those the first by its
    /// path, whichever root comes first (bug 0747).
    fn shown(&self, thing: &Thing, is_it: &dyn Fn(&Module, &Place, &String) -> bool) -> String {
        match thing {
            Thing::Module(module @ Module { name, places, .. }) => {
                let shown = places.iter().flat_map(|place| {
                    let no_python = !self.modules.holds_python(&place.file);
                    let paths = place.paths.iter().enumerate();
                    paths.map(move |(at, path)| {
                        let first = place.paths.first();
                        (!is_it(module, place, path), no_python, first, at, path)
                    })
                });
                match shown.min() {
                    Some((.., path)) => format!("`{name}` (`{}`)", shown_path(self.modules, path)),
                    None => format!("`{name}`"),
                }
            }
            Thing::Perhaps { name, .. } => format!("`{name}`"),
            Thing::May { .. } => String::new(),
            // What is found, or allowed, by a declaration says so: without it the import would be a cause.
            Thing::Unplaced { names, .. } => {
                let name = names.first().map_or("", String::as_str);
                match self.settled_by(thing) {
                    Some(_) => format!("`{name}` (declared missing: nothing holds it)"),
                    None => format!("`{name}`"),
                }
            }
        }
    }
}

impl Declared {
    /// Takes in what another condition, or another run, met.
    pub(crate) fn merge(&mut self, other: Declared) {
        self.met.extend(other.met);
        for (name, passed) in other.passed {
            *self.passed.entry(name).or_default() += passed;
        }
    }
}

/// What is wrong with a declaration that `name` is missing which no target and no step of the rule names, so that it rests on
/// the imports of the modules judged: what is said of it after "this rule's", and what to do. It has expired where a run has a
/// module of the name; it is stale where no import that nothing holds is of it (`met`, and `stale` says it); it is
/// contradicted where the project's own folder bears the name; and it declares nothing where the name's first part is there
/// (spike 1048, D1). None where it holds, or where what it rests on is not known: the import's own cause says that.
pub(crate) fn declaration_fault(
    name: &String,
    (met, stale): (bool, String),
    runs: &[&Modules<'_>],
    words: &Words,
) -> Option<(String, String)> {
    let declared = words.called("expectMissing", &[name]);
    let remove = "Remove the declaration.".to_owned();
    // A folder with no Python in it is there too: Python imports it, as a package that holds nothing.
    let has = |run: &&Modules<'_>| match run.find_named(name) {
        Found::NotFound | Found::Declined { .. } => {
            run.there_at_all(name).map(|found| resolved_to(&found, run))
        }
        found => Some(resolved_to(&found, run)),
    };
    if let Some(what) = runs.iter().find_map(has) {
        return Some((
            format!(".{declared} has expired: `{name}` is {what}."),
            remove,
        ));
    }
    if !met {
        return Some((stale, remove));
    }
    runs.iter().find_map(|run| match run.declarable(name) {
        Declarable::Borne(bearer) => {
            let fix = match &bearer.folder {
                Some(folder) => {
                    format!("{remove} If the import is of that file, {}.", on_its_path(folder, words))
                }
                None => remove.clone(),
            };
            Some((borne_said(&declared, &bearer, run), fix))
        }
        Declarable::Held(first) => Some((
            format!(
                ".{declared} declares what cannot be missing: `{first}` is there, and what it gives as `{name}` is not read"
            ),
            remove.clone(),
        )),
        Declarable::Yes | Declarable::Open => None,
    })
}

/// Why an import of one name under too many roots is not known.
pub(crate) const TOO_MANY: &str = "too many roots hold modules of one name to try every order of them, and the first decides; give the modules names of their own";

/// Where it is said what undoes a root, and when that is wrong.
const ROOTS_PAGE: &str = "https://github.com/NielsPeter/eess/blob/main/docs/python.md#which-folders-an-import-is-looked-up-in";

/// Why what an import names is not known where its `readings`, under the orders of the roots, differ: which files it may be,
/// the roots they lie under, each with why it is one (bug 1080), what is right however the code is run, and the page that has the
/// rest. What would undo a root is not said here: to take away the folder of a script that is run passes over what Python
/// imports there (bugs 1081 and 1127).
pub(crate) fn turns_on_the_roots(modules: &Modules<'_>, readings: &[Named]) -> String {
    let lies: BTreeSet<String> = readings.iter().map(|named| lies(modules, named)).collect();
    let lies: Vec<String> = lies.into_iter().collect();
    let which = match lies.as_slice() {
        // One module, which binds one thing or another.
        [one] => format!("what {one} gives by that name turns on which root comes first"),
        [first @ .., _, _] if first.len() > 2 => format!(
            "it is {} or one of {} others, by which root comes first",
            lies[..3].join(", "),
            lies.len() - 3
        ),
        all => format!("it is {}, by which root comes first", all.join(" or ")),
    };
    let roots: BTreeMap<String, &Root> = readings
        .iter()
        .filter_map(|named| root_of(modules, named))
        .map(|root| (project::root_shown(modules.project, root), root))
        .collect();
    // One root says nothing of an order.
    let roots: Vec<(&String, &Root)> = roots.iter().map(|(shown, root)| (shown, *root)).collect();
    let roots = if roots.len() > 1 { roots } else { Vec::new() };
    let named: Vec<String> = roots
        .iter()
        .map(|(shown, root)| format!("`{shown}` ({})", in_a_cause(&root.reason)))
        .collect();
    let named = if named.is_empty() {
        String::new()
    } else {
        format!(": {}", named.join(" or "))
    };
    format!(
        "{which}{named}; give the modules names of their own. {ROOTS_PAGE} says what undoes a root, and when not to"
    )
}

/// A host's words as a cause holds them: what parts a cause into why and what to do parts nothing within them.
fn in_a_cause(said: &str) -> String {
    said.replace("; ", ", ")
}

/// The root under which one reading of an import finds the file that [`lies`] names, where it names a file of the project.
fn root_of<'m>(modules: &Modules<'m>, named: &Named) -> Option<&'m Root> {
    let thing = named
        .others
        .first()
        .map_or(&named.module, |other| &other.thing);
    let module = match (thing, &named.module, named.runs().last()) {
        (Thing::Module(module), _, _) | (_, Thing::Module(module), _) => module,
        (Thing::Unplaced { .. }, _, Some(Thing::Module(ran))) => ran,
        _ => return None,
    };
    let path = module.places.first()?.paths.first()?;
    let file = project::normal(&modules.project.root_path.join(path));
    modules.resolver.root_of_module(&file, &module.name)
}

/// A path of the project as a finding writes it.
fn shown_path(modules: &Modules<'_>, path: &str) -> String {
    project::from_cwd(&modules.project.root, path)
}

/// Which file an import is under one order of the roots; and where Python finds nothing, the one it ran last, and what that
/// lacks.
fn lies(modules: &Modules<'_>, named: &Named) -> String {
    let thing = named
        .others
        .first()
        .map_or(&named.module, |other| &other.thing);
    if let Thing::Module(module) = thing {
        // It is found there, and which file Python takes is not known: the package over it decides (bug 0927).
        let elsewhere = module
            .replaced
            .as_ref()
            .map_or_else(String::new, |package| {
                format!(" (or another file, or none: `{package}` extends its own `__path__`)")
            });
        return lying(modules, module) + &elsewhere;
    }
    let last = |name: &String| name.rsplit('.').next().unwrap_or_default().to_owned();
    if let Thing::Module(module) = &named.module {
        let what = match thing {
            Thing::Perhaps { name, .. } => format!(" (which may give `{}`)", last(name)),
            Thing::Unplaced { names, .. } => format!(
                " (which {} no `{}`)",
                if module.namespace { "holds" } else { "binds" },
                names.first().map(last).unwrap_or_default()
            ),
            Thing::Module(_) | Thing::May { .. } => String::new(),
        };
        return lying(modules, module) + &what;
    }
    let (Thing::Unplaced { names, .. }, Some(Thing::Module(ran))) = (thing, named.runs().last())
    else {
        return "no module".to_owned();
    };
    let inside = names.first().and_then(|name| {
        let inside = name.strip_prefix(&ran.name)?.strip_prefix('.')?;
        inside.split('.').next()
    });
    match inside {
        Some(lacked) if ran.package => {
            format!("{} (which holds no `{lacked}`)", lying(modules, ran))
        }
        _ => format!("{} (which is no package)", lying(modules, ran)),
    }
}

/// A module as a finding names it: its file in the project, else its name.
fn lying(modules: &Modules<'_>, module: &Module) -> String {
    let path = module.places.first().and_then(|place| {
        place
            .paths
            .first()
            .or(place.behind.as_ref())
            .or(place.unread.as_ref())
    });
    match path {
        Some(path) => format!("`{}`", shown_path(modules, path)),
        None => format!("`{}`", module.name),
    }
}

/// Why what an import names by `thing` is not known. `bearer`: what of the project's bears a name that nothing holds, where that is
/// why, which the import does not show its author: it is named, and the folder it would be imported from is among what to do.
pub(crate) fn cause(
    modules: &Modules<'_>,
    written: &str,
    thing: &Thing,
    bearer: Option<&Borne>,
) -> String {
    let why = match (thing, bearer) {
        (
            Thing::Unplaced {
                why,
                where_borne: Some(where_borne),
                ..
            },
            Some(bearer),
        ) => why_borne(modules, why, *where_borne, bearer),
        (Thing::Perhaps { why, .. } | Thing::May { why, .. } | Thing::Unplaced { why, .. }, _) => {
            why.clone()
        }
        (Thing::Module(module), _) => why_open(modules, module),
    };
    format!("what `{written}` imports is not known: {why}")
}

/// `why` nothing holds a name, with what of the project's bears it, and what to do.
fn why_borne(modules: &Modules<'_>, why: &str, where_borne: WhereBorne, bearer: &Borne) -> String {
    let (why, as_said) = parted(why);
    let advice = match where_borne {
        WhereBorne::AsSaid => as_said.unwrap_or_default().to_owned(),
        WhereBorne::OrItsFolder(actions) => {
            or_its_folder(actions, bearer.folder.as_deref(), modules.words)
        }
    };
    format!("{why}, {}; {advice}", bearer.said(modules))
}

/// What to do about a module that a package of the project's own would hold.
const GENERATE_IT_OR_CORRECT: &str = "generate or install the module, or correct the name";

/// What a rule of imports says of a module that nothing holds, to a rule of what is taken of it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Lacked {
    /// Why it is not known, and what to do.
    pub why: Arc<str>,
    pub where_borne: Option<WhereBorne>,
}

/// Why nobody says what `module` gives by any name, where it is the project's own and nothing here holds it: another run of pytest
/// finds it, a file of the project is it once its folder is given as one modules are imported from, or a package of the project's
/// would hold it. `None` for another's: what that hands on is followed nowhere, installed or not (a limit the plan states).
pub(crate) fn why_its_own_is_lacked(
    modules: &Modules<'_>,
    module: &str,
    lacked: &Lacked,
) -> Option<String> {
    let bearer = modules.bears(module);
    let given = bearer.as_ref().and_then(|bearer| bearer.folder.as_deref());
    match (lacked.where_borne, &bearer, given) {
        (Some(where_borne), Some(bearer), Some(_)) => {
            Some(why_borne(modules, &lacked.why, where_borne, bearer))
        }
        // What a finder or a `.pth` line may serve is the project's too where a folder of it, given, holds it.
        (None, Some(bearer), Some(folder)) => {
            let (why, to_do) = parted(&lacked.why);
            let why = format!("{why}, {}", bearer.said(modules));
            let why = to_do.map_or(why.clone(), |to_do| format!("{why}; {to_do}"));
            Some(or_else(&why, &on_its_path(folder, modules.words)))
        }
        (Some(WhereBorne::AsSaid), ..) => Some(lacked.why.to_string()),
        _ if !modules.is_in_a_package_of_its_own(module) => None,
        // The package that would hold it is the project's, so no other provides it.
        (Some(WhereBorne::OrItsFolder(INSTALL_OR_CORRECT)), ..) => {
            let why = parted(&lacked.why).0;
            Some(format!("{why}; {GENERATE_IT_OR_CORRECT}"))
        }
        _ => Some(lacked.why.to_string()),
    }
}

/// Why a module that is found is not known to be what a target names.
fn why_open(modules: &Modules<'_>, module: &Module) -> String {
    let name = &module.name;
    if let Some(package) = &module.replaced {
        return format!(
            "the package `{package}` extends its own `__path__`, so another file may be found as `{name}` first; make it a namespace package (no `__init__.py`)"
        );
    }
    let rival = module.rivals.iter().flat_map(|rival| &rival.paths).next();
    if let Some(rival) = rival {
        let folder = modules.root_for(rival, name, name);
        let or = folder.map_or_else(String::new, |folder| {
            format!(", or, {}", on_its_path(&folder, modules.words))
        });
        return format!(
            "`{name}` is found outside the project, and the project's `{}` is a module of that name too, in a folder that is not given as one modules are imported from; give the project's another name{or}",
            shown_path(modules, rival)
        );
    }
    for place in &module.places {
        if let Some(behind) = &place.behind {
            return format!(
                "`{name}` is `{}`, reached through a link to what the walk does not read; set project(root=…) to a folder that holds both",
                shown_path(modules, behind)
            );
        }
        if let Some(unread) = &place.unread {
            let folder = folder_over(unread, name);
            let give = folder.map_or_else(
                || {
                    let option = modules.words.option_of("project", "scriptDirs");
                    format!("name the folder it is imported from in {option}")
                },
                |folder| format!("add {}", scripts_in(&folder, modules.words)),
            );
            return format!(
                "`{name}` is `{}`, which the walk leaves out and the environment's path holds; {give}",
                shown_path(modules, unread)
            );
        }
    }
    format!(
        "`{name}` is a namespace package whose folders are not all the project's, or not all another's; import the module of it that is meant"
    )
}

/// Each file of a module, or none for one only the interpreter holds.
fn places(module: &Module) -> impl Iterator<Item = Option<&Place>> {
    let held = module.places.iter().map(|place| Some(place.as_ref()));
    held.chain(module.places.is_empty().then_some(None))
}

/// Whether a target names one file of a module.
fn names_place(asks: &Asks, module: &Module, place: Option<&Place>) -> Answer {
    let behind = place.is_some_and(|place| place.behind.is_some());
    let unless_behind = |named: bool| match named {
        false if behind => Answer::Unknown,
        named => Answer::of(named),
    };
    match (asks, place) {
        (Asks::Modules(asked), _) => {
            unless_behind(module.names.iter().any(|name| asked.holds(name)))
        }
        (Asks::Files(globs), Some(place)) => {
            let matched = |path: &String| globs.iter().any(|glob| glob.is_match(path));
            if place.unread.as_ref().is_some_and(matched) {
                return Answer::Unknown;
            }
            unless_behind(place.paths.iter().any(matched))
        }
        (Asks::Files(_), None) => Answer::No,
        (Asks::Owner(asked), None) => Answer::of(*asked == ModuleOrigin::Stdlib),
        (Asks::Owner(asked), Some(place)) => place
            .owner
            .map_or(Answer::Unknown, |owner| Answer::of(*asked == owner)),
    }
}

/// Whether a target names a file of a module by `path`, one of those it has.
fn names_path(asks: &Asks, module: &Module, place: &Place, path: &str) -> bool {
    match asks {
        Asks::Files(globs) => globs.iter().any(|glob| glob.is_match(path)),
        asks => names_place(asks, module, Some(place)) == Answer::Yes,
    }
}

/// Whether a target names a file of the project that bears a module's name.
fn names_rival(asks: &Asks, rival: &Place) -> Answer {
    match asks {
        Asks::Modules(asked) => Answer::of(rival.names.iter().any(|name| asked.holds(name))),
        Asks::Files(globs) => {
            let matched = |path: &String| globs.iter().any(|glob| glob.is_match(path));
            Answer::of(rival.paths.iter().any(matched))
        }
        Asks::Owner(asked) => Answer::of(*asked == ModuleOrigin::Project),
    }
}

/// Whether a target names any file of a module; whose a namespace package is, only where its folders are
/// all one's. Where it names none, whether it names what may be found in the module's place.
fn forbids_module(asks: &Asks, module: &Module) -> Answer {
    let mut answers = places(module).map(|place| names_place(asks, module, place));
    let named = if matches!(asks, Asks::Owner(_)) {
        let first = answers.next().unwrap_or(Answer::No);
        if answers.all(|answer| answer == first) {
            first
        } else {
            Answer::Unknown
        }
    } else {
        Answer::any(answers)
    };
    let rivals = || {
        module
            .rivals
            .iter()
            .any(|rival| names_rival(asks, rival) == Answer::Yes)
    };
    match named {
        // Where a package sets its path, anyone's module may be found first, the one named too.
        Answer::No if module.replaced.is_some() || rivals() => Answer::Unknown,
        named => named,
    }
}

/// What each target of `targets` that names nothing says (spike 0695, point 7): a `files` glob that
/// matches no file the walk kept, a `modulesNamed` name no module has, but for one `missing`
/// declares, and a `missing` name that has one after all. A name eess-py declines is a cause: it
/// may be misspelt, and only the caller can say it is meant. A name is asked of each run of `runs`
/// ([`of_the_runs`]); a glob is matched to the project's files, the same in each, and passes where `missing` has it too, unless it is
/// at fault itself: what it says of the project's own files no declaration answers. Beside each target, whether its condition forbids it.
pub(crate) fn faults<'t>(
    targets: impl Iterator<Item = (&'t Target, bool)>,
    (missing, missing_globs): (&BTreeSet<&String>, &BTreeSet<&str>),
    runs: &[&Modules<'_>],
    words: &Words,
) -> Result<Vec<Fault>, String> {
    let mut faults = Vec::new();
    let Some(modules) = runs.first() else {
        return Ok(faults);
    };
    for (target, forbids) in targets {
        match target {
            Target::Files(globs) => {
                for glob in globs {
                    if globs::may_match_unread(glob, modules.project)? {
                        faults.push(Fault::Open(format!(
                            "what the target {} names is not known: it may name a file in a folder that cannot be read; make the folder readable, or leave it out of what the target names",
                            words.called("files", &[glob])
                        )));
                        continue;
                    }
                    let named = words.called("files", &[glob]);
                    let dead = |message: String, fix: String| Fault::Dead {
                        message,
                        fix,
                        found: 0,
                    };
                    let declared = missing_globs.contains(glob.as_str());
                    let reading = (!declared).then_some(modules.resolver.reading());
                    match globs::names_nothing(reading, (glob, forbids), modules.project)? {
                        NamesNothing::Whole(why) if declared && !why.broken => {}
                        NamesNothing::Whole(why) => {
                            // What it was written for is there, so that no declaration answers it.
                            let declare = if why.broken {
                                String::new()
                            } else {
                                format!(
                                    " Where it is meant to name nothing here, declare it with .{}.",
                                    words.called("expectMissing", &[glob])
                                )
                            };
                            faults.push(dead(
                                format!("{named} names no file: {}", why.said),
                                format!("Correct the glob.{declare}"),
                            ));
                        }
                        NamesNothing::Halves(halves) => {
                            faults.extend(halves.into_iter().map(|(half, why)| {
                                let half = globs::of_the_braces(&half, &named, words);
                                dead(
                                    format!("{half} names no file: {why}"),
                                    globs::MEND_HALF.to_owned(),
                                )
                            }));
                        }
                    }
                }
            }
            Target::ModulesNamed(names) => {
                faults.extend(names.iter().flat_map(|name| {
                    let own = of_the_runs(runs, |run| fault(name, missing, run, words));
                    // A declared name under a package whose `__path__` moves stays not known, as without the declaration.
                    let none = BTreeSet::new();
                    let moved = |run: &Modules<'_>| {
                        let declared = missing.contains(name) && run.there_at_all(name).is_none();
                        let package = under_a_moved_path(name, run).filter(|_| declared);
                        package.and_then(|_| fault(name, &none, run, words))
                    };
                    own.into_iter().chain(of_the_runs(runs, moved))
                }));
            }
            Target::Stdlib | Target::ThirdParty => {}
        }
    }
    Ok(faults)
}

/// `faults` with what several of them say said once.
fn each_once(faults: impl Iterator<Item = Fault>) -> Vec<Fault> {
    let mut told = Vec::new();
    for fault in faults {
        if !told.contains(&fault) {
            told.push(fault);
        }
    }
    told
}

/// What is wrong with one name of the rule, by what each run of pytest says of it: the name is the rule's and no run's (bug
/// 0915). It is wrong to declare it missing where any run has it. Else it is right where any run has it, or where one passes it in
/// silence, as it does alone; where none does, one that cannot say leaves it open; and where none has it for certain, the run that
/// finds the most of it says why, and what to do is each such run's. A run that passes a name it did not check passes it, and says
/// so: where no run has the name for certain, that is what is said of it.
pub(crate) fn of_the_runs(
    runs: &[&Modules<'_>],
    says: impl Fn(&Modules<'_>) -> Option<Fault>,
) -> Vec<Fault> {
    let said: Vec<Option<Fault>> = runs.iter().map(|run| says(run)).collect();
    let expired = |fault: &Fault| matches!(fault, Fault::Expired(_));
    let not_checked = |fault: &Fault| matches!(fault, Fault::NotChecked(_));
    let passes = |fault: &Option<Fault>| fault.as_ref().is_none_or(not_checked);
    if said.iter().any(passes) && !said.iter().flatten().any(expired) {
        let certain = said.iter().any(Option::is_none);
        let left = said.into_iter().flatten().filter(not_checked);
        return each_once(left.filter(|_| !certain));
    }
    let weight = |fault: &Fault| match fault {
        Fault::Expired(_) | Fault::Open(_) => usize::MAX,
        Fault::Dead { found, .. } => *found,
        Fault::NotChecked(_) => 0,
    };
    let most = said.iter().flatten().map(weight).max();
    let mut told: Vec<Fault> = Vec::new();
    let mut fixes: Vec<(&str, String)> = Vec::new();
    for (run, fault) in runs.iter().zip(said) {
        let Some(fault) = fault.filter(|fault| Some(weight(fault)) == most) else {
            continue;
        };
        if let Fault::Dead { fix, .. } = &fault {
            if fixes.iter().all(|(_, had)| had != fix) {
                fixes.push((&run.run, fix.clone()));
            }
            if !told.is_empty() {
                continue;
            }
        }
        if !told.contains(&fault) {
            told.push(fault);
        }
    }
    if let ([Fault::Dead { fix, .. }], [_, _, ..]) = (&mut told[..], &fixes[..]) {
        let each = fixes.iter();
        let each = each.map(|(run, fix)| format!("In the run of pytest from `{run}`: {fix}"));
        *fix = each.collect::<Vec<_>>().join(" ");
    }
    told
}

/// What is wrong with the `modulesNamed` name `name`, if anything, in one run.
fn fault(
    name: &String,
    missing: &BTreeSet<&String>,
    modules: &Modules<'_>,
    words: &Words,
) -> Option<Fault> {
    let target = words.called("modulesNamed", &[name]);
    let declared = words.called("expectMissing", &[name]);
    match (modules.find_named(name), missing.contains(name)) {
        (Found::NotFound | Found::Declined { .. }, true) => {
            declares_nothing(name, modules, &declared)
                .map(Fault::Expired)
                .or_else(|| declared_module(name, modules).map(Fault::NotChecked))
        }
        (Found::NotFound, false) => {
            let (why, fix) = no_module(name, modules, &declared);
            Some(Fault::Dead {
                message: format!("{target} names no module: {why}"),
                fix,
                found: found_of(name, modules),
            })
        }
        (Found::Declined { reason, by }, false) => {
            let mut why = reason.why(name, &by, words);
            // Another platform's Python may have it.
            if reason == Decline::StdlibByName {
                why = or_else(&why, &format!("declare it with .{declared}"));
            }
            Some(Fault::Open(format!(
                "whether the target {target} names a module is not known: {}",
                perhaps_a_module(name, &why, modules, &declared)
            )))
        }
        (_, false) => None,
        (found, true) => Some(expired(&declared, name, &resolved_to(&found, modules))),
    }
}

/// Why the rule's `declared`, of a target's `name` that no file is found as, declares nothing (spike 1048, the target's door):
/// the name is there as the import's door reads it, a folder with no Python too, which Python imports; it lies under a package
/// whose `__path__` moves, or may, so that what the package gives is not read (D1); or the project bears it.
fn declares_nothing(name: &str, modules: &Modules<'_>, declared: &str) -> Option<String> {
    if let Some(found) = modules.there_at_all(name) {
        let what = resolved_to(&found, modules);
        return Some(format!(".{declared} has expired: `{name}` is {what}."));
    }
    if let Some(package) = under_a_moved_path(name, modules) {
        return Some(format!(
            ".{declared} declares what cannot be missing: `{package}` is there, and what it gives as `{name}` is not read"
        ));
    }
    contradicted(name, modules).map(|bearer| borne_said(declared, &bearer, modules))
}

/// The package over `name` that extends its own `__path__`, or whose `__init__` is not read, where no file is found as `name`.
fn under_a_moved_path(name: &str, modules: &Modules<'_>) -> Option<String> {
    match modules.find_named(name) {
        Found::Declined {
            reason: Decline::AssignsPath | Decline::InitNotRead,
            by,
        } => Some(by),
        _ => None,
    }
}

/// What of the project's bears a target's `name` that the rule declares missing, and nothing holds: the declaration is
/// contradicted at this door as at an import's (spike 1048, C1; the reviews of its second step), for a module of the project
/// is missing only because a root was not given. A file that would be the whole name under a folder nobody gave bears it,
/// whatever holds the name's first part (`other/app/legacy.py` for `app.legacy`); so does what bears the first part where
/// nothing with Python in it holds that. What another run of pytest has is that run's, and is declared for this one.
fn contradicted(name: &str, modules: &Modules<'_>) -> Option<Borne> {
    let whole = modules.bears_whole(name);
    let whole = whole.filter(|_| !modules.another_run_has(name));
    let part = || modules.bears_past_folders(name);
    whole.or_else(|| part().filter(|_| !modules.another_run_has(&first_name(name))))
}

/// That the rule's `declared` is of a name the project bears.
fn borne_said(declared: &str, bearer: &Borne, modules: &Modules<'_>) -> String {
    format!(
        ".{declared} declares a name that the project's `{}` bears: what the project holds is not missing",
        bearer.shown(modules)
    )
}

/// What a found module is, as an expired declaration names it.
fn resolved_to(found: &Found, modules: &Modules<'_>) -> String {
    match found {
        Found::File { path, .. } => format!("`{}`", modules.shown(path)),
        Found::Namespace { portions } => portions
            .iter()
            .map(|path| format!("`{}`", modules.shown(path)))
            .collect::<Vec<_>>()
            .join(" and "),
        _ => "the standard library's".to_owned(),
    }
}

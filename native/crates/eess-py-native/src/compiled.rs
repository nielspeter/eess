//! The classes of Python's own compiled modules, `builtins` among them: which each is, and what it extends. No source says it,
//! so the interpreter does, which the host asks (`compiled_classes`, ADR-026 clause 1).
//!
//! One class has several names (`IOError` is `OSError`, `socket.timeout` is `TimeoutError`), and the interpreter gives each as
//! its own name first: two names are of one class where they have one.
use std::collections::BTreeMap;

use crate::modules::Modules;
use crate::resolve::{ModuleOrigin, first_name};

/// What the interpreter says of a compiled module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Compiled {
    /// Its classes by their names in it: each what it is, by its own name, and then what it extends, the nearest first.
    Classes(BTreeMap<String, Vec<String>>),
    /// It cannot be imported there, for this reason.
    NotImported(String),
}

/// What a name of a compiled module is.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum OfPython<'e> {
    /// A class: by its own name, and then what it extends.
    Class(&'e [String]),
    /// No class, as a function of one is.
    Another,
    /// Of this module, which this Python cannot import, for this reason.
    NotImported(&'e str, &'e str),
}

/// What every class extends.
pub(crate) const OBJECT: &str = "object";

/// What `name` is, where it is one of a compiled module that the interpreter was asked of; `None` for any other name, and for one
/// that a class of such a module has.
pub(crate) fn of_python<'e>(name: &str, modules: &Modules<'e>) -> Option<OfPython<'e>> {
    if !modules.asks_python() {
        return None;
    }
    let (module, last) = name.rsplit_once('.').unwrap_or(("builtins", name));
    let (module, compiled) = modules.compiled_classes.get_key_value(module)?;
    let builtins = &modules.resolver.environment().builtin_names;
    let is_its = match module.as_str() {
        "builtins" => name.contains('.') || builtins.contains(name),
        // A module of the project's or of a package's may stand before one of Python's that is a file.
        _ => modules.resolver.origin_of(&modules.find_named(module)) == Some(ModuleOrigin::Stdlib),
    };
    if !is_its {
        return None;
    }
    match compiled {
        Compiled::NotImported(why) => Some(OfPython::NotImported(module, why)),
        Compiled::Classes(classes) => match classes.get(last) {
            Some(class) => Some(OfPython::Class(class)),
            // What each module has beside what it defines is not said (`__loader__`).
            None if last.starts_with("__") => None,
            None => Some(OfPython::Another),
        },
    }
}

/// Whether a `*` import of the compiled module `module` gives `first`, where the interpreter says so: each class of it; and
/// nothing by the name of a builtin class that it does not define. None of them has an `__all__` (Python 3.12 to 3.15). A
/// function or a constant of the module's is not told.
pub(crate) fn a_star_gives(module: &str, first: &str, modules: &Modules<'_>) -> Option<bool> {
    let is_a_builtin_class = || matches!(of_python(first, modules), Some(OfPython::Class(_)));
    match of_python(&format!("{module}.{first}"), modules)? {
        OfPython::Class(_) => Some(!first.starts_with('_')),
        OfPython::Another if is_a_builtin_class() => Some(false),
        OfPython::Another | OfPython::NotImported(..) => None,
    }
}

/// The class of Python's that a function stands for as a base: `class Point(NamedTuple)` extends `tuple`, and no class of the
/// name `NamedTuple`.
pub(crate) fn stands_for(module: &str, function: &str) -> Option<&'static str> {
    match (first_name(module).as_str(), function) {
        ("typing" | "typing_extensions", "NamedTuple") => Some("tuple"),
        ("typing" | "typing_extensions", "TypedDict") => Some("dict"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::names::tests::over_where;

    /// What an interpreter says of some of its classes.
    fn says() -> BTreeMap<String, Compiled> {
        let class = |names: &[&str]| {
            let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
            let last = |name: &String| name.rsplit('.').next().unwrap_or_default().to_owned();
            (names.first().map(last).unwrap_or_default(), names)
        };
        let classes = |classes: &[&[&str]]| {
            Compiled::Classes(classes.iter().map(|names| class(names)).collect())
        };
        let compiled_classes = [
            ("builtins", classes(&[&["int", "object"]])),
            (
                "_io",
                classes(&[&["_io.FileIO", "object"], &["_io._Base", "object"]]),
            ),
            ("nt", classes(&[&["nt.stat_result", "tuple", "object"]])),
        ];
        compiled_classes.map(|(at, of)| (at.to_owned(), of)).into()
    }

    /// A name is of Python's where the interpreter says so of a module of its own, and only where every source is read: what a
    /// run keeps of the project's names alone is kept for the rules that ask no interpreter.
    #[test]
    fn a_name_is_of_python_where_the_interpreter_says_so() {
        let files = [
            ("m.py", "pass\n"),
            // Found before Python's module of the name.
            ("nt.py", "class stat_result: pass\n"),
            ("lib/kit.py", ""),
        ];
        over_where(says(), "of-python", &files, |_, _, modules| {
            assert_eq!(of_python("int", modules), None);
            let modules = modules.reading_all();
            let class = |names: [&str; 2]| names.map(str::to_owned);
            let (int, file) = (class(["int", "object"]), class(["_io.FileIO", "object"]));
            for (name, is) in [
                ("int", Some(OfPython::Class(&int))),
                ("builtins.int", Some(OfPython::Class(&int))),
                ("open", Some(OfPython::Another)),
                ("gone", None),
                ("nt.stat_result", None),
                ("_io.FileIO", Some(OfPython::Class(&file))),
                ("_io.open", Some(OfPython::Another)),
                ("_io.__loader__", None),
                ("kit.int", None),
            ] {
                assert_eq!(of_python(name, &modules), is, "{name}");
            }
        });
    }

    #[test]
    fn a_star_gives_the_classes_of_a_module_and_no_builtin_that_it_has_not() {
        let files = [("m.py", "pass\n"), ("lib/kit.py", "")];
        over_where(says(), "a-star-gives", &files, |_, _, modules| {
            let modules = modules.reading_all();
            for (module, first, gives) in [
                ("_io", "FileIO", Some(true)),
                ("_io", "_Base", Some(false)),
                ("_io", "int", Some(false)),
                // A builtin that is no class, which `_io` has a function of its own by, and a name that it may have.
                ("_io", "open", None),
                ("_io", "DEFAULT_BUFFER_SIZE", None),
                ("kit", "int", None),
            ] {
                let said = a_star_gives(module, first, &modules);
                assert_eq!(said, gives, "{module}.{first}");
            }
        });
    }

    #[test]
    fn a_function_that_stands_for_a_class_is_typings_own() {
        for (module, function, class) in [
            ("typing", "NamedTuple", Some("tuple")),
            ("typing_extensions", "TypedDict", Some("dict")),
            ("typing", "cast", None),
            ("app.typing", "NamedTuple", None),
            ("app.typing", "TypedDict", None),
        ] {
            assert_eq!(stands_for(module, function), class, "{module}.{function}");
        }
    }
}

//! What CPython refuses once its parser has read a source (plan 0686, task 7): what its compiler
//! finds, in the order it looks. First the `__future__` imports at the module's start ([`futures`],
//! CPython's `future.c`), then the symbol table as it is built ([`Stage::Table`], `symtable.c`), then
//! what each name resolves to (`analyze_name`), and then the code made of it ([`Stage::Code`],
//! `codegen.c`, `compile.c` before 3.14).
//!
//! The walk of `scopes` is that table's, so it meets the table's errors where and when CPython does.
//! They are here, each in CPython's words, and the code's in [`code`](super::code).

use std::borrow::Cow;

use ruff_python_ast::{ModModule, Stmt, StmtImportFrom};
use ruff_text_size::{Ranged, TextSize};

use super::{Block, Hides, Node, Use, Walk};
use crate::PyVersion;
use crate::checks::{Refused, of_future};

/// When CPython meets an error of its compiler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stage {
    /// While it builds the symbol table.
    Table,
    /// While it makes the code, the table done.
    Code,
}

/// The first error of each stage: of the table's the first the walk meets; of the code's, which is
/// made in another order than the table is built, the first in the source.
#[derive(Default)]
pub(super) struct Refusals {
    pub(super) table: Option<Refused>,
    pub(super) code: Option<Refused>,
}

/// What the `__future__` imports at the module's start say.
pub(super) struct Futures {
    /// Whether annotations are strings (`from __future__ import annotations`).
    pub(super) annotations: bool,
    /// Where the last of them starts; one further on is refused.
    last: Option<TextSize>,
}

/// The features CPython knows, which each version reads. `annotations` is one more.
const FEATURES: [&str; 9] = [
    "nested_scopes",
    "generators",
    "division",
    "absolute_import",
    "with_statement",
    "print_function",
    "unicode_literals",
    "barry_as_FLUFL",
    "generator_stop",
];

/// The `__future__` imports at the start of `module`, after a docstring; the first feature that
/// CPython does not know is its error.
pub(super) fn futures(module: &ModModule, version: PyVersion) -> Result<Futures, Refused> {
    let mut futures = Futures {
        annotations: false,
        last: None,
    };
    let docstring = usize::from(module.body.first().is_some_and(
        |stmt| matches!(stmt, Stmt::Expr(first) if first.value.is_string_literal_expr()),
    ));
    for stmt in module.body.iter().skip(docstring) {
        let Stmt::ImportFrom(from) = stmt else { break };
        if !of_future(from, version) {
            break;
        }
        for alias in &from.names {
            let feature = alias.name.id.as_str();
            if feature == "annotations" {
                futures.annotations = true;
            } else if !FEATURES.contains(&feature) {
                let message = match feature {
                    "braces" => Cow::Borrowed("not a chance"),
                    _ => {
                        let said = &feature[..feature.floor_char_boundary(100)];
                        Cow::Owned(format!("future feature {said} is not defined"))
                    }
                };
                let offset = alias.start();
                return Err(Refused { message, offset });
            }
        }
        futures.last = Some(from.start());
    }
    Ok(futures)
}

const TOP_LEVEL_STAR: &str = "import * only allowed at module level";
const LATE_FUTURE: &str = "from __future__ imports must occur at the beginning of the file";
const ASSIGNED_DEBUG: &str = "cannot assign to __debug__";
const DELETED_DEBUG: &str = "cannot delete __debug__";
const NAMED_IN_ITERABLE: &str =
    "assignment expression cannot be used in a comprehension iterable expression";

impl Walk<'_> {
    /// CPython's error `message` at `at`, met at `stage`. The code of an annotation that is never
    /// evaluated is never made.
    pub(super) fn refuse(
        &mut self,
        stage: Stage,
        message: impl Into<Cow<'static, str>>,
        offset: TextSize,
    ) {
        let (kept, earlier) = match stage {
            Stage::Table => (&mut self.refusals.table, false),
            Stage::Code if !self.evaluated => return,
            Stage::Code => {
                let kept = &mut self.refusals.code;
                let earlier = kept.as_ref().is_some_and(|kept| offset < kept.offset);
                (kept, earlier)
            }
        };
        if kept.is_none() || earlier {
            let message = message.into();
            *kept = Some(Refused { message, offset });
        }
    }

    /// The stage of an error that CPython's table has since 3.14, and its code had before.
    pub(super) fn since_3_14(&self) -> Stage {
        if self.version < PyVersion::Py314 {
            Stage::Code
        } else {
            Stage::Table
        }
    }

    /// `__debug__` given a value at `at`, or `deleted`.
    pub(super) fn shadows_debug(&mut self, name: &str, deleted: bool, at: TextSize) {
        if name == "__debug__" {
            let message = if deleted {
                DELETED_DEBUG
            } else {
                ASSIGNED_DEBUG
            };
            self.refuse(self.since_3_14(), message, at);
        }
    }

    /// `__debug__` bound by a statement that CPython named in the binding's place before 3.14, and
    /// where a name only annotated was one bound too.
    pub(super) fn debug_by_the_statement(&mut self, name: &str, at: TextSize) {
        if self.since_3_14() == Stage::Code {
            self.shadows_debug(name, false, at);
        }
    }

    /// A parameter of the name of another, `used` as that says.
    pub(super) fn parameter_twice(&mut self, name: &str, used: Use, at: TextSize) {
        if used.parameter {
            let what = if self.version < PyVersion::Py315 {
                "argument"
            } else {
                "parameter"
            };
            let message = format!("duplicate {what} '{name}' in function definition");
            self.refuse(Stage::Table, message, at);
        }
    }

    /// A type parameter of the name of another, `used` as that says, or of the compiler's own.
    pub(super) fn type_parameter_name(&mut self, name: &str, used: Use, at: TextSize) {
        if used.type_parameter {
            let message = format!("duplicate type parameter '{name}'");
            self.refuse(Stage::Table, message, at);
        }
        if name == "__classdict__" {
            let message = format!("reserved name '{name}' cannot be used for type parameter");
            self.refuse(Stage::Table, message, at);
        }
    }

    /// `global` or `nonlocal` (`keyword`) at `at`, of a `name` that its scope uses already.
    pub(super) fn declared_late(&mut self, keyword: &str, name: &str, at: TextSize) {
        let used = self.used(name);
        let referenced = match name {
            // A constant by the time the table is made.
            "__debug__" => false,
            // `super` in a function reads it.
            "__class__" if self.current.function_like() && self.used("super").referenced => true,
            _ => used.referenced,
        };
        let message = if used.parameter {
            format!("name '{name}' is parameter and {keyword}")
        } else if referenced {
            format!("name '{name}' is used prior to {keyword} declaration")
        } else if used.annotated {
            format!("annotated name '{name}' can't be {keyword}")
        } else if used.assigned {
            format!("name '{name}' is assigned to before {keyword} declaration")
        } else {
            let entered = self.mangle(name);
            return self.current.declarations.push((entered, at));
        };
        self.refuse(Stage::Table, message, at);
    }

    /// An annotation of a plain `name` that its scope declares another's, the statement at `at`.
    pub(super) fn annotated_elsewhere(&mut self, name: &str, at: TextSize) {
        let used = self.used(name);
        let keyword = if used.declared_global {
            "global"
        } else if used.nonlocal {
            "nonlocal"
        } else {
            return;
        };
        // The module's own names are the global ones.
        if self.current.block != Block::Module {
            let message = format!("annotated name '{name}' can't be {keyword}");
            self.refuse(Stage::Table, message, at);
        }
    }

    /// A `yield`, an `await` or a `:=` (`what`) where the compiler's own scope is, which holds none.
    pub(super) fn not_in_a_hidden_scope(&mut self, what: &str, at: TextSize) {
        let Block::Hidden(hides) = self.current.block else {
            return;
        };
        let place = match hides {
            Hides::Annotation => "an annotation",
            Hides::TypeParameters => "the definition of a generic",
            Hides::TypeAlias => "a type alias",
            Hides::TypeVariable(_) if self.version == PyVersion::Py312 => "a TypeVar bound",
            Hides::TypeVariable(place) => place,
        };
        let message = format!("{what} cannot be used within {place}");
        self.refuse(Stage::Table, message, at);
    }

    /// A lambda or a comprehension (`what`) in the compiler's own scope in a class, which 3.12 has not.
    pub(super) fn not_in_a_class_scope(&mut self, what: &str, at: TextSize) {
        if self.version == PyVersion::Py312 && self.current.can_see_class {
            let message = format!("Cannot use {what} in annotation scope within class scope");
            self.refuse(Stage::Table, message, at);
        }
    }

    /// A `yield` in a comprehension, whose scope is the comprehension's own.
    pub(super) fn yield_in_a_comprehension(&mut self, at: TextSize) {
        let what = match self.current.name.trim_matches(['<', '>']) {
            _ if !self.current.comprehension() => return,
            "listcomp" => "list comprehension",
            "setcomp" => "set comprehension",
            "dictcomp" => "dict comprehension",
            _ => "generator expression",
        };
        self.refuse(Stage::Table, format!("'yield' inside {what}"), at);
    }

    /// `await` outside an async function: a comprehension may hold one, and makes the scope around
    /// it answer for it ([`Walk::asynchronous_comprehension`]).
    pub(super) fn await_outside(&mut self, at: TextSize) {
        let message = if !self.current.function_like() {
            "'await' outside function"
        } else if !self.current.asynchronous && !self.current.comprehension() {
            "'await' outside async function"
        } else {
            return;
        };
        self.refuse(self.since_3_14(), message, at);
    }

    /// `async for` or `async with` (`what`) outside an async function.
    pub(super) fn async_outside(&mut self, what: &str, at: TextSize) {
        if !self.current.asynchronous {
            let message = format!("'{what}' outside async function");
            self.refuse(self.since_3_14(), message, at);
        }
    }

    /// A list, set or dict comprehension at `at` that awaits: the scope around it does too, so it is
    /// an async function or itself a comprehension.
    pub(super) fn asynchronous_comprehension(&mut self, at: TextSize) {
        if self.current.asynchronous || self.current.comprehension() {
            self.current.awaits = true;
        } else {
            let message = "asynchronous comprehension outside of an asynchronous function";
            self.refuse(self.since_3_14(), message, at);
        }
    }

    /// `import *` at `at`, in a scope that is no module's.
    pub(super) fn star_import(&mut self, at: TextSize) {
        if self.current.block != Block::Module {
            self.refuse(Stage::Table, TOP_LEVEL_STAR, at);
        }
    }

    /// A `from __future__ import` after the module's first statements.
    pub(super) fn late_future(&mut self, from: &StmtImportFrom) {
        if of_future(from, self.version) && self.futures.last.is_none_or(|last| last < from.start())
        {
            self.refuse(self.since_3_14(), LATE_FUTURE, from.start());
        }
    }

    /// A `lazy import` (`what`, as 3.15 names it) where only an eager one may stand.
    pub(super) fn lazy_import(&mut self, what: &str, star: bool, at: TextSize) {
        let place = match self.current.block {
            _ if self.current.in_try => "try/except blocks",
            Block::Function => "functions",
            Block::Class => "classes",
            _ if star => {
                return self.refuse(Stage::Table, "lazy from ... import * is not allowed", at);
            }
            _ => return,
        };
        let message = format!("lazy {what} not allowed inside {place}");
        self.refuse(Stage::Table, message, at);
    }

    /// A `:=` where a comprehension is still reading what it goes through.
    pub(super) fn named_in_an_iterable(&mut self, at: TextSize) {
        if self.current.in_iterable {
            self.refuse(Stage::Table, NAMED_IN_ITERABLE, at);
        }
    }

    /// The target of a comprehension's clause, `used` as that says, which a `:=` in it binds outside.
    pub(super) fn rebinds_a_named_target(&mut self, name: &str, used: Use, at: TextSize) {
        if used.declared_global || used.nonlocal {
            let message = format!(
                "comprehension inner loop cannot rebind assignment expression target '{name}'"
            );
            self.refuse(Stage::Table, message, at);
        }
    }

    /// A `:=` in a comprehension of a name the comprehension goes through.
    pub(super) fn rebinds_what_it_iterates(&mut self, name: &str, at: TextSize) {
        let message = format!(
            "assignment expression cannot rebind comprehension iteration variable '{name}'"
        );
        self.refuse(Stage::Table, message, at);
    }

    /// A `:=` in a comprehension whose name no scope around it may bind.
    pub(super) fn named_in_no_function(&mut self, block: Block, at: TextSize) {
        let place = match block {
            Block::Class => "in a class body",
            Block::Hidden(Hides::TypeAlias) => "in a type alias",
            Block::Hidden(Hides::TypeParameters) => "within the definition of a generic",
            _ => "in a TypeVar bound",
        };
        let message =
            format!("assignment expression within a comprehension cannot be used {place}");
        self.refuse(Stage::Table, message, at);
    }
}

/// CPython's error `message` about `name`, which its analysis finds and places where `node` first
/// declares the name; and which of the declarations that is.
pub(super) fn at_its_declaration(node: &Node, name: &str, message: String) -> (usize, Refused) {
    let mut declared = node.declarations.iter().enumerate();
    let first = declared.find(|(_, (of, _))| of == name);
    let (at, offset) = first.map_or_else(Default::default, |(at, &(_, offset))| (at, offset));
    let message = message.into();
    (at, Refused { message, offset })
}

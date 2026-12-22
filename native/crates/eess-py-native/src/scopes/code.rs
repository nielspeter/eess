//! What CPython refuses while it makes the code (`codegen.c`; `compile.c` before 3.14), each found
//! where the walk of `scopes` meets it (plan 0686, task 7). Only what one place of the source and its
//! scope show: what takes the code generator's own state (its open blocks, the names a pattern has
//! bound so far) is not here, and is read as valid
//! ([bug 0694](../../../../../work/bugs/0694-eess-py-judges-code-cpython-refuses-when-it-compiles-it.md)).

use ruff_python_ast::{
    Arguments, ExceptHandler, Expr, ExprContext, IrrefutablePatternKind, Pattern, PatternKeyword,
    TypeParam,
};
use ruff_text_size::{Ranged, TextSize};

use super::Walk;
use super::refusals::Stage;

const STARRED: &str = "can't use starred expression here";
const STARRED_TARGET: &str = "starred assignment target must be in a list or tuple";
const IN_A_STAR_HANDLER: &str =
    "'break', 'continue' and 'return' cannot appear in an except* block";
/// The most that may stand before a `*x` of a target or a pattern: CPython's code has a byte for it.
const BEFORE_A_STAR: usize = 255;

/// What a `break` or a `continue` leaves first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Leaves {
    Loop,
    /// The handlers of a `try` with `except*`.
    StarHandler,
}

impl Walk<'_> {
    /// A `return` at `at` in no function, or in an `except*`, where CPython names a constant on its line;
    /// the first with a `value` in each is kept, as an async function that yields takes none
    /// ([`Walk::returns_from_a_generator`]).
    pub(super) fn returned(&mut self, value: Option<&Expr>, at: TextSize) {
        if !self.current.function_like() {
            self.refuse(Stage::Code, "'return' outside function", at);
        } else if self.current.in_star_handler {
            let constant = value.filter(|value| {
                value.is_literal_expr() && self.line(value.start()) == self.line(at)
            });
            self.refuse(
                Stage::Code,
                IN_A_STAR_HANDLER,
                constant.map_or(at, Ranged::start),
            );
        }
        if value.is_some() {
            self.current.returns.get_or_insert(at);
        }
    }

    /// The function walked is done: a value returned from an async one that yields.
    pub(super) fn returns_from_a_generator(&mut self) {
        let function = &self.current;
        if let Some(at) = function
            .returns
            .filter(|_| function.asynchronous && function.yields)
        {
            self.refuse(Stage::Code, "'return' with value in async generator", at);
        }
    }

    /// A `yield` or a `yield from` (`what`) at `at`.
    pub(super) fn yielded(&mut self, what: &str, at: TextSize) {
        if !self.current.function_like() {
            self.refuse(Stage::Code, format!("'{what}' outside function"), at);
        } else if what == "yield from" && self.current.asynchronous {
            self.refuse(Stage::Code, "'yield from' inside async function", at);
        }
    }

    /// A `break` or a `continue` at `at`, which `outside` words where there is no loop around it.
    pub(super) fn leaves_a_loop(&mut self, outside: &'static str, at: TextSize) {
        match self.current.leaves {
            Some(Leaves::Loop) => {}
            Some(Leaves::StarHandler) => self.refuse(Stage::Code, IN_A_STAR_HANDLER, at),
            None => self.refuse(Stage::Code, outside, at),
        }
    }

    /// An `except:` before another.
    pub(super) fn bare_except_before(&mut self, handlers: &[ExceptHandler]) {
        let Some((_, before)) = handlers.split_last() else {
            return;
        };
        for handler in before {
            let ExceptHandler::ExceptHandler(clause) = handler;
            if clause.type_.is_none() {
                self.refuse(
                    Stage::Code,
                    "default 'except:' must be last",
                    clause.start(),
                );
            }
        }
    }

    /// A keyword given twice in one call, or in a class's.
    pub(super) fn keyword_twice(&mut self, arguments: &Arguments) {
        for (at, keyword) in arguments.keywords.iter().enumerate() {
            let Some(name) = &keyword.arg else { continue };
            let before = arguments.keywords.iter().take(at);
            if before
                .filter_map(|other| other.arg.as_ref())
                .any(|other| other.id == name.id)
            {
                let message = format!("keyword argument repeated: {}", name.id);
                self.refuse(Stage::Code, message, keyword.start());
            }
        }
    }

    /// A type parameter with no default after one with one, from 3.13.
    pub(super) fn defaults_in_order(&mut self, params: &[TypeParam]) {
        let defaulted = params.iter().position(|param| param.default().is_some());
        let after = params.iter().skip(defaulted.unwrap_or(params.len()));
        for param in after.filter(|param| param.default().is_none()) {
            let name = &param.name().id;
            let message =
                format!("non-default type parameter '{name}' follows default type parameter");
            self.refuse(Stage::Code, message, param.start());
        }
    }

    /// A `*x` that is in no tuple, list, set, call or subscript.
    pub(super) fn starred_alone(&mut self, context: ExprContext, at: TextSize) {
        let message = match context {
            ExprContext::Store => STARRED_TARGET,
            ExprContext::Load | ExprContext::Del | ExprContext::Invalid => STARRED,
        };
        self.refuse(Stage::Code, message, at);
    }

    /// Of patterns tried one after another, one that takes anything before another: the cases of a
    /// `match` with no guard, or what an or-pattern has between its bars.
    pub(super) fn patterns_after_one_that_takes_all<'p>(
        &mut self,
        before_the_last: impl Iterator<Item = &'p Pattern>,
    ) {
        for takes_all in before_the_last.filter_map(Pattern::irrefutable_pattern) {
            let what = match takes_all.kind {
                IrrefutablePatternKind::Wildcard => "wildcard".to_owned(),
                IrrefutablePatternKind::Name(name) => format!("name capture '{name}'"),
            };
            let message = format!("{what} makes remaining patterns unreachable");
            self.refuse(Stage::Code, message, takes_all.range.start());
        }
    }

    /// What a value or a mapping's key is matched with (`what`) in the pattern at `at`: no string with
    /// fields.
    pub(super) fn matched(&mut self, what: &str, value: &Expr, at: TextSize) {
        if value.is_f_string_expr() || value.is_t_string_expr() {
            let message = format!("{what} may only match literals and attribute lookups");
            self.refuse(Stage::Code, message, at);
        }
    }

    /// A sequence pattern at `at` with a second `*x`, or one that has too many before it to be given a
    /// name.
    pub(super) fn starred_patterns(&mut self, patterns: &[Pattern], at: TextSize) {
        let mut stars = patterns.iter().enumerate().filter_map(|(before, pattern)| {
            let star = pattern.as_match_star()?;
            Some((before, star.name.is_some()))
        });
        let message = match (stars.next(), stars.next()) {
            (_, Some(_)) => "multiple starred names in sequence pattern",
            (Some((before, true)), None) if before > BEFORE_A_STAR => {
                "too many expressions in star-unpacking sequence pattern"
            }
            _ => return,
        };
        self.refuse(Stage::Code, message, at);
    }

    /// The target `elts`, a tuple's or a list's at `at`, with a second `*x`, or one that has too many
    /// before it.
    pub(super) fn starred_targets(&mut self, elts: &[Expr], at: TextSize) {
        let mut stars = elts
            .iter()
            .enumerate()
            .filter(|(_, elt)| elt.is_starred_expr());
        let message = match (stars.next(), stars.next()) {
            (Some((before, _)), _) if before > BEFORE_A_STAR => {
                "too many expressions in star-unpacking assignment"
            }
            (_, Some(_)) => "multiple starred expressions in assignment",
            _ => return,
        };
        self.refuse(Stage::Code, message, at);
    }

    /// The keywords of a class pattern, one of them twice, or `__debug__`, each placed at its pattern.
    pub(super) fn keyword_patterns(&mut self, keywords: &[PatternKeyword]) {
        for (at, keyword) in keywords.iter().enumerate() {
            let (name, place) = (&keyword.attr.id, keyword.pattern.start());
            self.shadows_debug(name, false, place);
            if keywords.iter().take(at).any(|other| other.attr.id == *name) {
                let message = format!("attribute name repeated in class pattern: {name}");
                self.refuse(Stage::Code, message, place);
            }
        }
    }
}

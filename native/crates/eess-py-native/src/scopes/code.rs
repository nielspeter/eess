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

impl Walk<'_> {
    /// A `return` at `at` in no function; the first with a value (`gives`) in each is kept, as an
    /// async function that yields takes none ([`Walk::returns_from_a_generator`]).
    pub(super) fn returned(&mut self, gives: bool, at: TextSize) {
        if !self.current.function_like() {
            self.refuse(Stage::Code, "'return' outside function", at);
        }
        if gives {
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

    /// A `break` or a `continue`, which `message` words, at `at`.
    pub(super) fn leaves_a_loop(&mut self, message: &'static str, at: TextSize) {
        if !self.current.in_loop {
            self.refuse(Stage::Code, message, at);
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

    /// A sequence pattern at `at` with a second `*x`.
    pub(super) fn starred_patterns(&mut self, patterns: &[Pattern], at: TextSize) {
        if patterns.iter().filter(|p| p.is_match_star()).count() > 1 {
            let message = "multiple starred names in sequence pattern";
            self.refuse(Stage::Code, message, at);
        }
    }

    /// The target `elts`, a tuple's or a list's at `at`, with a second `*x`.
    pub(super) fn starred_targets(&mut self, elts: &[Expr], at: TextSize) {
        if elts.iter().filter(|elt| elt.is_starred_expr()).count() > 1 {
            let message = "multiple starred expressions in assignment";
            self.refuse(Stage::Code, message, at);
        }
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

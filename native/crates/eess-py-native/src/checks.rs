//! The forms Ruff's parser accepts and CPython refuses (lab finding 4127), checked
//! after a parse without errors (plan 0686, tasks 5 and 7). Each gives CPython's message at CPython's
//! position, as its recorded cases pin (`conformance/cases/py-parse/forms`).
//!
//! The statement walk and the pattern walk recurse only where the parser did, through its guard
//! (spike 0687); the third check is a scan of the tokens. None walks expressions, though since bug
//! 0688 the guard bounds the chains the parser builds in a loop too.

use std::borrow::Cow;

use ruff_python_ast::statement_visitor::{StatementVisitor, walk_stmt};
use ruff_python_ast::token::{Token, TokenKind, Tokens};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{
    Expr, ModModule, Pattern, Stmt, StmtAnnAssign, StmtImportFrom, StmtTry, TypeParam, TypeParams,
};
use ruff_text_size::{Ranged, TextSize};

use crate::PyVersion;

/// A form CPython refuses: its message and where CPython reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Refused {
    pub message: Cow<'static, str>,
    pub offset: TextSize,
}

pub(crate) const INVALID_SYNTAX: &str = "invalid syntax";
const NOT_TO_ANNOTATE: &str = "illegal target for annotation";
const TRY_WITHOUT_EXCEPT: &str = "expected 'except' or 'finally' block";

const LAZY_FUTURE: &str = "lazy from __future__ import is not allowed";

/// Whether `version` reads `from` as `from __future__ import …`, as 3.12 does `from .__future__ …` too.
pub(crate) fn of_future(from: &StmtImportFrom, version: PyVersion) -> bool {
    let named = from.module.as_ref().is_some_and(|m| m.id == "__future__");
    named && (from.level == 0 || version == PyVersion::Py312)
}

/// What CPython says of a source that its grammar does not take on at `offset`.
fn invalid_syntax(offset: TextSize) -> Refused {
    Refused {
        message: INVALID_SYNTAX.into(),
        offset,
    }
}

/// The first of the forms in `module`, parsed from `source`, by where CPython reports it.
pub(crate) fn first_refused(
    source: &str,
    module: &ModModule,
    tokens: &Tokens,
    version: PyVersion,
) -> Option<Refused> {
    let mut checks = Checks {
        tokens,
        version,
        first: expressions(source, module, tokens),
    };
    checks.found(too_many_digits(source, tokens));
    checks.visit_body(&module.body);
    checks.first
}

/// The first of the forms that are expressions. Only a source with a `yield` or a `:=` in its text is
/// walked: most have neither.
fn expressions(source: &str, module: &ModModule, tokens: &Tokens) -> Option<Refused> {
    [b"yield".as_slice(), b":="]
        .iter()
        .find_map(|word| memchr::memmem::find(source.as_bytes(), word))?;
    let mut walk = Expressions {
        tokens,
        first: None,
    };
    walk.visit_body(&module.body);
    walk.first
}

/// The most digits of a decimal number that CPython reads, where nothing tells it otherwise.
const MOST_DIGITS: usize = 4300;

/// The first decimal number of more digits than CPython reads. Many zeros are read, and so is any
/// number written by another base.
fn too_many_digits(source: &str, tokens: &Tokens) -> Option<Refused> {
    let long = |token: &&Token| usize::from(token.range().len()) > MOST_DIGITS;
    let numbers = tokens.iter().filter(|token| token.kind() == TokenKind::Int);
    numbers.filter(long).find_map(|token| {
        let written = source.get(token.range().to_std_range())?;
        let digits = written.bytes().filter(|&byte| byte != b'_').count();
        let read = written.starts_with('0') || digits <= MOST_DIGITS;
        (!read).then(|| Refused {
            message: format!(
                "Exceeds the limit ({MOST_DIGITS} digits) for integer string conversion: value has {digits} digits; use \
                 sys.set_int_max_str_digits() to increase the limit - Consider hexadecimal for huge integer literals to \
                 avoid decimal conversion limits."
            )
            .into(),
            offset: token.start(),
        })
    })
}

struct Expressions<'t> {
    tokens: &'t Tokens,
    first: Option<Refused>,
}

impl<'a> Visitor<'a> for Expressions<'_> {
    /// A `yield` that Ruff's parser takes as an element or an operand (`yield, x`; `x = yield, 1`;
    /// `(yield in x)`; `(yield a for x in y)`; `yield a, if b else c`): a `yield` is a part of no
    /// expression unless it is parenthesized, so what goes on with the expression after it is the
    /// error, where CPython reports it. And the target of a `:=` in parentheses (`f((a) := 1)`),
    /// which CPython reports at the `:=`.
    fn visit_expr(&mut self, expr: &'a Expr) {
        let next = |end| next(self.tokens, end);
        let at = match expr {
            Expr::Yield(_) | Expr::YieldFrom(_) => {
                next(expr.end()).filter(|next| continues_an_expression(next.kind()))
            }
            Expr::Named(named) => next(named.target.end())
                .filter(|next| next.kind() == TokenKind::Rpar)
                .and_then(|_| after_what_closes(self.tokens, named.target.end())),
            _ => None,
        };
        let refused = at.map(|at| Refused {
            message: unexpected(self.tokens, expr.start()).into(),
            offset: at.start(),
        });
        keep_the_first(&mut self.first, refused);
        visitor::walk_expr(self, expr);
    }
}

/// Keeps in `first` the earlier of what it holds and `refused`.
fn keep_the_first(first: &mut Option<Refused>, refused: Option<Refused>) {
    *first = first
        .take()
        .into_iter()
        .chain(refused)
        .min_by_key(|refused| refused.offset);
}

/// Whether a token of `kind` goes on with the expression before it. One that may start an expression
/// too, as `*`, `+` and `-`, is in the `yield`'s own value and never after it.
fn continues_an_expression(kind: TokenKind) -> bool {
    match kind {
        TokenKind::Comma
        | TokenKind::If
        | TokenKind::For
        | TokenKind::Async
        | TokenKind::In
        | TokenKind::Is
        | TokenKind::EqEqual
        | TokenKind::NotEqual
        | TokenKind::Less
        | TokenKind::LessEqual
        | TokenKind::Greater
        | TokenKind::GreaterEqual => true,
        _ => kind.as_bool_operator().is_some() || kind.as_binary_operator().is_some(),
    }
}

/// What CPython says of a token that nothing takes after an expression at `offset`.
pub(crate) fn unexpected(tokens: &Tokens, offset: TextSize) -> &'static str {
    match field_around(tokens, offset) {
        Some(Interpolated::F) => F_STRING_FIELD,
        Some(Interpolated::T) => T_STRING_FIELD,
        None => INVALID_SYNTAX,
    }
}

/// In an f-string's replacement field CPython words the error after a bare `yield` as the field's
/// (`f'{yield, 1}'`), at the same comma; in a t-string's, Python 3.14's t-string words.
const F_STRING_FIELD: &str = "f-string: expecting '=', or '!', or ':', or '}'";
const T_STRING_FIELD: &str = "t-string: expecting '=', or '!', or ':', or '}'";

/// The kind of string a replacement field belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Interpolated {
    F,
    T,
}

/// What the tokens before a point have opened.
#[derive(Clone, Copy)]
enum Open {
    /// An f-string or a t-string.
    String(Interpolated),
    /// A replacement field of one, and whether its format spec (after a `:`) has begun.
    Field(Interpolated, bool),
    /// A bracket, of an expression or of a field's expression.
    Bracket,
}

/// The kind of string whose replacement field holds `offset` directly, not in a bracket the
/// field's expression opened; `None` outside a field, or inside such a bracket. There, CPython
/// words the error after the longest expression the field could still begin (`f'{g(yield, 1)}'`
/// at the `(`), which no scan of tokens decides (bug 0689). Read only where a form is refused, so
/// a source without one costs nothing.
fn field_around(tokens: &Tokens, offset: TextSize) -> Option<Interpolated> {
    let mut open: Vec<Open> = Vec::new();
    for token in tokens.iter().take_while(|token| token.start() < offset) {
        match token.kind() {
            TokenKind::FStringStart => open.push(Open::String(Interpolated::F)),
            TokenKind::TStringStart => open.push(Open::String(Interpolated::T)),
            // Balanced before the parser's first error, the only place an answer is taken from.
            TokenKind::FStringEnd | TokenKind::TStringEnd => open.truncate(
                open.iter()
                    .rposition(|open| matches!(open, Open::String(_)))
                    .unwrap_or_default(),
            ),
            TokenKind::Lbrace => open.push(match open.last() {
                Some(Open::String(kind) | Open::Field(kind, true)) => Open::Field(*kind, false),
                _ => Open::Bracket,
            }),
            TokenKind::Lpar | TokenKind::Lsqb => open.push(Open::Bracket),
            TokenKind::Rpar | TokenKind::Rsqb | TokenKind::Rbrace => {
                open.pop_if(|open| !matches!(open, Open::String(_)));
            }
            TokenKind::Colon => {
                if let Some(Open::Field(_, spec)) = open.last_mut() {
                    *spec = true;
                }
            }
            _ => {}
        }
    }
    match open.last() {
        Some(Open::Field(kind, false)) => Some(*kind),
        _ => None,
    }
}

struct Checks<'t> {
    tokens: &'t Tokens,
    version: PyVersion,
    first: Option<Refused>,
}

impl Checks<'_> {
    fn found(&mut self, refused: Option<Refused>) {
        keep_the_first(&mut self.first, refused);
    }

    /// `lazy from __future__ import …`; before 3.15 no import is lazy.
    fn lazy_future(&self, from: &StmtImportFrom) -> bool {
        from.is_lazy && self.version >= PyVersion::Py315 && of_future(from, self.version)
    }

    /// A `try` with an `else` and no `except` (`try: … else: … finally: …`): CPython asks for an
    /// `except` at the `else`.
    fn try_else_without_except(&mut self, stmt: &StmtTry) {
        let (Some(last), Some(first_else)) = (stmt.body.last(), stmt.orelse.first()) else {
            return;
        };
        if !stmt.handlers.is_empty() {
            return;
        }
        let keyword = after(self.tokens, last.end())
            .iter()
            .take_while(|token| token.start() < first_else.start())
            .find(|token| token.kind() == TokenKind::Else);
        self.found(keyword.map(|keyword| Refused {
            message: TRY_WITHOUT_EXCEPT.into(),
            offset: keyword.start(),
        }));
    }

    /// A type parameter with a default (`class A[T = int]`), which CPython 3.12 has none of: there
    /// the brackets after a function's name are not its parameters', and those after a type's name
    /// are a subscript, in which `T = int` is an assignment.
    fn type_parameter_default(&mut self, stmt: &Stmt) {
        let params = match stmt {
            Stmt::FunctionDef(stmt) => &stmt.type_params,
            Stmt::ClassDef(stmt) => &stmt.type_params,
            Stmt::TypeAlias(stmt) => &stmt.type_params,
            _ => return,
        };
        let has_defaults = self.version >= PyVersion::Py313;
        let Some(params) = params.as_deref().filter(|_| !has_defaults) else {
            return;
        };
        let equals = params
            .iter()
            .find_map(|param| default_of(self.tokens, param));
        self.found(equals.map(|equals| {
            let worded = match stmt {
                Stmt::FunctionDef(_) => Some(Refused {
                    message: "expected '('".into(),
                    offset: params.start(),
                }),
                Stmt::TypeAlias(_) => as_a_subscript(self.tokens, params),
                _ => None,
            };
            worded.unwrap_or_else(|| invalid_syntax(equals.start()))
        }));
    }

    /// An annotation of an attribute or an item of what stands in parentheses (`(x).y: int`): CPython
    /// takes `(x)`, a target itself, for the whole of it.
    fn annotated(&mut self, stmt: &StmtAnnAssign) {
        let closed = |part: &Expr| {
            next(self.tokens, part.end()).is_some_and(|token| token.kind() == TokenKind::Rpar)
        };
        let mut part = &*stmt.target;
        while !closed(part) {
            part = match part {
                Expr::Attribute(attribute) => &attribute.value,
                Expr::Subscript(subscript) => &subscript.value,
                Expr::Call(call) => &call.func,
                _ => return,
            };
        }
        let is_a_target =
            part.is_name_expr() || part.is_attribute_expr() || part.is_subscript_expr();
        if is_a_target && part.range() != stmt.target.range() {
            self.found(Some(Refused {
                message: NOT_TO_ANNOTATE.into(),
                offset: stmt.start(),
            }));
        }
    }

    /// A pattern that Ruff's parser reads with more parentheses or fewer commas than CPython's has:
    /// a star pattern alone in parentheses (`case [(*rest), x]`), reported at the closing one; two
    /// patterns of a sequence with no comma between (`case [a b]`), at the second; a name in them that
    /// is a part of a pattern (`case (A)()`, `case A((k)=1)`), at what follows; and a number of a
    /// complex one in them (`case (1) + 2j`), at its sign or, of the imaginary part, at them.
    fn pattern(&mut self, pattern: &Pattern) {
        match pattern {
            Pattern::MatchStar(star) => {
                let open = previous(self.tokens, star.start()).map(Token::kind);
                let close = next(self.tokens, star.end()).filter(|close| {
                    open == Some(TokenKind::Lpar) && close.kind() == TokenKind::Rpar
                });
                self.found(close.map(Ranged::start).map(invalid_syntax));
            }
            Pattern::MatchSequence(sequence) => {
                for pair in sequence.patterns.windows(2) {
                    let first = pair.first().map(Ranged::end);
                    let token = first
                        .and_then(|end| after_what_closes(self.tokens, end))
                        .filter(|token| token.kind() != TokenKind::Comma);
                    self.found(token.map(Ranged::start).map(invalid_syntax));
                }
                self.patterns(&sequence.patterns);
            }
            Pattern::MatchMapping(mapping) => {
                for key in &mapping.keys {
                    self.complex(key);
                }
                self.patterns(&mapping.patterns);
            }
            Pattern::MatchClass(class) => {
                self.in_parentheses(class.cls.end());
                self.name(&class.cls);
                let arguments = &class.arguments;
                self.patterns(&arguments.patterns);
                // After a pattern by its place CPython takes `_` for another, and stops at the `=`.
                if let (Some(_), Some(keyword)) =
                    (arguments.patterns.last(), arguments.keywords.first())
                    && keyword.attr.id == "_"
                {
                    let equals = next(self.tokens, keyword.attr.end());
                    self.found(equals.map(Ranged::start).map(invalid_syntax));
                }
                for keyword in &arguments.keywords {
                    self.in_parentheses(keyword.attr.end());
                    self.pattern(&keyword.pattern);
                }
            }
            Pattern::MatchAs(alias) => {
                if let Some(pattern) = &alias.pattern {
                    self.pattern(pattern);
                }
            }
            Pattern::MatchOr(or) => self.patterns(&or.patterns),
            Pattern::MatchValue(value) => match &*value.value {
                name @ Expr::Attribute(_) => self.name(name),
                number => self.complex(number),
            },
            Pattern::MatchSingleton(_) => {}
        }
    }

    /// A name with dots in a pattern, `name`: it does not begin with `_`, which is a pattern itself.
    fn name(&mut self, name: &Expr) {
        let mut part = name;
        while let Expr::Attribute(attribute) = part {
            part = &attribute.value;
        }
        if let Expr::Name(first) = part
            && first.id == "_"
        {
            let dot = next(self.tokens, first.end());
            self.found(dot.map(Ranged::start).map(invalid_syntax));
        }
    }

    /// A complex number of a pattern, `number`: each of its two in no parentheses.
    fn complex(&mut self, number: &Expr) {
        let Expr::BinOp(number) = number else {
            return;
        };
        self.in_parentheses(number.left.end());
        let imaginary = next(self.tokens, number.left.end())
            .and_then(|sign| next(self.tokens, sign.end()))
            .filter(|token| token.kind() == TokenKind::Lpar);
        self.found(imaginary.map(Ranged::start).map(invalid_syntax));
    }

    /// What of a pattern ends at `end`, where a closing parenthesis follows it.
    fn in_parentheses(&mut self, end: TextSize) {
        let closed = next(self.tokens, end).is_some_and(|token| token.kind() == TokenKind::Rpar);
        let token = after_what_closes(self.tokens, end).filter(|_| closed);
        self.found(token.map(Ranged::start).map(invalid_syntax));
    }

    fn patterns(&mut self, patterns: &[Pattern]) {
        for pattern in patterns {
            self.pattern(pattern);
        }
    }
}

impl<'a> StatementVisitor<'a> for Checks<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Try(stmt) => self.try_else_without_except(stmt),
            Stmt::ImportFrom(from) if self.lazy_future(from) => self.found(Some(Refused {
                message: LAZY_FUTURE.into(),
                offset: from.start(),
            })),
            Stmt::AnnAssign(stmt) => self.annotated(stmt),
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) | Stmt::TypeAlias(_) => {
                self.type_parameter_default(stmt);
            }
            Stmt::Match(stmt) => {
                for case in &stmt.cases {
                    self.pattern(&case.pattern);
                }
            }
            _ => {}
        }
        walk_stmt(self, stmt);
    }
}

/// The `=` before the default of `param`, where it has one.
fn default_of<'t>(tokens: &'t Tokens, param: &TypeParam) -> Option<&'t Token> {
    let (named, default) = match param {
        TypeParam::TypeVar(param) => (
            param.bound.as_deref().map_or(param.name.end(), Ranged::end),
            &param.default,
        ),
        TypeParam::TypeVarTuple(param) => (param.name.end(), &param.default),
        TypeParam::ParamSpec(param) => (param.name.end(), &param.default),
    };
    default.as_ref()?;
    after(tokens, named)
        .iter()
        .find(|token| token.kind() == TokenKind::Equal)
}

/// The error CPython 3.12 finds in `params` read as a subscript (`type A[T = int]`), where it has
/// words of its own: a name or a starred name is assigned to. None where the subscript ends before
/// it, at a `**P`, or the assignment is no expression's (`T: int = int`, `T = lambda: 0`).
fn as_a_subscript(tokens: &Tokens, params: &TypeParams) -> Option<Refused> {
    for param in params {
        let equals = default_of(tokens, param);
        let value = equals.and_then(|equals| next(tokens, equals.end()).map(Token::kind));
        let message = match (param, value) {
            (TypeParam::ParamSpec(_), _) | (_, Some(TokenKind::Star)) => return None,
            (_, None) => continue,
            (TypeParam::TypeVarTuple(_), _) => "cannot assign to iterable argument unpacking",
            (TypeParam::TypeVar(param), Some(value)) => {
                if param.bound.is_some() || matches!(value, TokenKind::Not | TokenKind::Lambda) {
                    return None;
                }
                "invalid syntax. Maybe you meant '==' or ':=' instead of '='?"
            }
        };
        return Some(Refused {
            message: message.into(),
            offset: param.start(),
        });
    }
    None
}

/// The tokens from `offset` on (`offset` is a node's end, so a token boundary).
pub(crate) fn after(tokens: &Tokens, offset: TextSize) -> &[Token] {
    let from = tokens.partition_point(|token| token.end() <= offset);
    tokens.get(from..).unwrap_or_default()
}

/// The token after what ends at `end`, and after the parentheses around it.
fn after_what_closes(tokens: &Tokens, end: TextSize) -> Option<&Token> {
    after(tokens, end)
        .iter()
        .find(|token| !token.kind().is_trivia() && token.kind() != TokenKind::Rpar)
}

/// The last token before `offset` that is not a comment or a line break inside brackets.
fn previous(tokens: &Tokens, offset: TextSize) -> Option<&Token> {
    let to = tokens.partition_point(|token| token.end() <= offset);
    tokens
        .get(..to)
        .unwrap_or_default()
        .iter()
        .rev()
        .find(|token| !token.kind().is_trivia())
}

/// The first token from `offset` on that is not a comment or a line break inside brackets.
fn next(tokens: &Tokens, offset: TextSize) -> Option<&Token> {
    after(tokens, offset)
        .iter()
        .find(|token| !token.kind().is_trivia())
}

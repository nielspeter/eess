//! The facts of one Python module (plan 0686, task 11): its imports, definitions, calls, changes of
//! `__all__` and the comments a rule reads, ported from the eess-py spike (lab finding
//! 4125) with its shapes kept.
//!
//! Every text fact is the source exactly as written (what `ast.get_source_segment` gives); every
//! line is 1-based and every column a byte offset into its line in UTF-8 (CPython's `col_offset`),
//! so the CPython recorder (`conformance/record/py/facts.py`, task 12) gives the same facts. The
//! walk recurses where the tree nests, which the depth guard bounds (spike 0687, bug 0688).

use ruff_python_ast::token::{TokenKind, Tokens};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{
    Decorator, ExceptHandler, Expr, ModModule, Operator, ParameterWithDefault, Parameters, Stmt,
    StmtClassDef, StmtFunctionDef, StmtIf, StmtImport, StmtImportFrom, StmtTry,
};
use ruff_python_parser::Parsed;
use ruff_source_file::LineIndex;
use ruff_text_size::{Ranged, TextRange, TextSize};
use serde_json::{Value, json};

/// `import a.b as c`, or `from .x import y as z`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportKind {
    Import,
    From,
}

/// Where an import sits; each flag on its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImportContext {
    /// In the body of `if TYPE_CHECKING:` or `if <anything>.TYPE_CHECKING:` (not its `elif` or
    /// `else`).
    pub type_checking: bool,
    /// In the body, or a handler, of a `try` with a handler for `ImportError` or
    /// `ModuleNotFoundError`.
    pub try_import_error: bool,
    /// Inside a function's body, at any depth.
    pub function: bool,
}

/// One name an import statement binds: `import a, b` is two.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Import {
    pub line: usize,
    pub kind: ImportKind,
    /// `import a.b`: `a.b`; `from .x import y`: `x`; `None` for `from . import y`.
    pub module: Option<String>,
    pub level: u32,
    /// `from x import y`: `y`, or `*`; `None` for `import a.b`.
    pub name: Option<String>,
    pub asname: Option<String>,
    pub context: ImportContext,
}

/// The kind of a function's parameter, by the names CPython's `ast.arguments` gives its lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamKind {
    PositionalOnly,
    Positional,
    VarArgs,
    KeywordOnly,
    VarKeywords,
}

impl ParamKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PositionalOnly => "posonly",
            Self::Positional => "arg",
            Self::VarArgs => "vararg",
            Self::KeywordOnly => "kwonly",
            Self::VarKeywords => "kwarg",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Param {
    pub name: String,
    pub kind: ParamKind,
    pub annotation: Option<String>,
    pub has_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefKind {
    Class {
        /// Bases and keywords as written, in source order: `Base`, `metaclass=ABCMeta`, `**kw`.
        bases: Vec<String>,
    },
    Function {
        is_async: bool,
        params: Vec<Param>,
        returns: Option<String>,
    },
}

/// A `def` or a `class`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Def {
    /// The line of `def`, `async` or `class`, not of a decorator, as CPython's `lineno`.
    pub line: usize,
    pub name: String,
    /// CPython's `__qualname__`: `A.m`, `f.<locals>.g`.
    pub qualname: String,
    pub decorators: Vec<String>,
    pub kind: DefKind,
    /// Directly in a class's body: a method, or a nested class.
    pub in_class: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub line: usize,
    pub col: usize,
    /// The callee as written: `print`, `self.x.y`, `a.b().c`.
    pub callee: String,
}

/// How a module-level statement changes `__all__`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllOp {
    Assign,
    AugAdd,
    Extend,
    Append,
}

impl AllOp {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Assign => "=",
            Self::AugAdd => "+=",
            Self::Extend => "extend",
            Self::Append => "append",
        }
    }
}

/// A module-level change of `__all__`. `names` is `None` when the value is not a literal of
/// strings: a computed `__all__` is not guessed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllChange {
    pub line: usize,
    pub op: AllOp,
    pub names: Option<Vec<String>>,
}

/// The comments a rule reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentKind {
    /// `# type: ignore` or `# type: ignore[code]`, perhaps with a reason after it.
    TypeIgnore,
    /// A comment naming `eess-exclude`.
    EessExclude,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub line: usize,
    pub kind: CommentKind,
    pub text: String,
}

/// The facts of one module, each list in source order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub imports: Vec<Import>,
    pub defs: Vec<Def>,
    pub calls: Vec<Call>,
    pub all: Vec<AllChange>,
    pub comments: Vec<Comment>,
}

/// The facts of `source`, parsed as `parsed` without errors.
#[must_use]
pub fn read(source: &str, parsed: &Parsed<ModModule>) -> Facts {
    let mut collector = Collector {
        source,
        index: LineIndex::from_source_text(source),
        tokens: parsed.tokens(),
        facts: Facts::default(),
        type_checking: 0,
        try_import_error: 0,
        function: 0,
        class_body: false,
        scope: Vec::new(),
    };
    collector.visit_body(&parsed.syntax().body);
    collector.read_comments();
    // Calls in source order: the walk meets a comprehension's clauses before its element; where
    // two calls start at one place (`f()()`), the one around the other comes first.
    collector
        .facts
        .calls
        .sort_by_key(|call| (call.line, call.col, std::cmp::Reverse(call.callee.len())));
    collector.facts
}

struct Collector<'a> {
    source: &'a str,
    index: LineIndex,
    tokens: &'a Tokens,
    facts: Facts,
    type_checking: usize,
    try_import_error: usize,
    function: usize,
    /// The statement being visited is directly in a class's body.
    class_body: bool,
    /// The qualname's prefix: `A`, `f`, `<locals>`.
    scope: Vec<String>,
}

impl Collector<'_> {
    fn line(&self, offset: TextSize) -> usize {
        self.index.line_index(offset).get()
    }

    fn col(&self, offset: TextSize) -> usize {
        let line = self.index.line_index(offset);
        (offset - self.index.line_start(line, self.source)).to_usize()
    }

    fn text(&self, range: TextRange) -> String {
        self.source
            .get(range.start().to_usize()..range.end().to_usize())
            .unwrap_or_default()
            .to_owned()
    }

    fn qualname(&self, name: &str) -> String {
        if self.scope.is_empty() {
            name.to_owned()
        } else {
            format!("{}.{name}", self.scope.join("."))
        }
    }

    fn context(&self) -> ImportContext {
        ImportContext {
            type_checking: self.type_checking > 0,
            try_import_error: self.try_import_error > 0,
            function: self.function > 0,
        }
    }

    /// The line of the `def`, `async` or `class` keyword: the first token after the last
    /// decorator.
    fn keyword_line(&self, stmt: TextRange, decorators: &[Decorator]) -> usize {
        let Some(last) = decorators.last() else {
            return self.line(stmt.start());
        };
        let after = last.end();
        let from = self.tokens.partition_point(|token| token.start() < after);
        let keyword = self
            .tokens
            .get(from..)
            .unwrap_or_default()
            .iter()
            .find(|token| {
                !matches!(
                    token.kind(),
                    TokenKind::Newline | TokenKind::NonLogicalNewline | TokenKind::Comment
                )
            })
            .map_or(stmt.start(), Ranged::start);
        self.line(keyword)
    }

    fn texts(&self, decorators: &[Decorator]) -> Vec<String> {
        decorators
            .iter()
            .map(|decorator| self.text(decorator.expression.range()))
            .collect()
    }

    fn param(&self, parameter: &ParameterWithDefault, kind: ParamKind) -> Param {
        Param {
            name: parameter.parameter.name.id.to_string(),
            kind,
            annotation: parameter
                .parameter
                .annotation
                .as_deref()
                .map(|annotation| self.text(annotation.range())),
            has_default: parameter.default.is_some(),
        }
    }

    fn params(&self, parameters: &Parameters) -> Vec<Param> {
        let star = |parameter: &ruff_python_ast::Parameter, kind| Param {
            name: parameter.name.id.to_string(),
            kind,
            annotation: parameter
                .annotation
                .as_deref()
                .map(|annotation| self.text(annotation.range())),
            has_default: false,
        };
        let mut params: Vec<Param> = parameters
            .posonlyargs
            .iter()
            .map(|p| self.param(p, ParamKind::PositionalOnly))
            .chain(
                parameters
                    .args
                    .iter()
                    .map(|p| self.param(p, ParamKind::Positional)),
            )
            .collect();
        params.extend(
            parameters
                .vararg
                .as_deref()
                .map(|p| star(p, ParamKind::VarArgs)),
        );
        params.extend(
            parameters
                .kwonlyargs
                .iter()
                .map(|p| self.param(p, ParamKind::KeywordOnly)),
        );
        params.extend(
            parameters
                .kwarg
                .as_deref()
                .map(|p| star(p, ParamKind::VarKeywords)),
        );
        params
    }

    fn read_comments(&mut self) {
        for token in self.tokens.iter() {
            if token.kind() != TokenKind::Comment {
                continue;
            }
            let text = self.text(token.range());
            let kind = if is_type_ignore(&text) {
                CommentKind::TypeIgnore
            } else if text.contains("eess-exclude") {
                CommentKind::EessExclude
            } else {
                continue;
            };
            let line = self.line(token.start());
            self.facts.comments.push(Comment { line, kind, text });
        }
    }

    fn record_all(&mut self, stmt: &Stmt) {
        if let Some((op, names)) = all_change(stmt) {
            let line = self.line(stmt.start());
            self.facts.all.push(AllChange { line, op, names });
        }
    }

    fn function(&mut self, function: &StmtFunctionDef, in_class: bool) {
        let def = Def {
            line: self.keyword_line(function.range, &function.decorator_list),
            name: function.name.id.to_string(),
            qualname: self.qualname(function.name.id.as_str()),
            decorators: self.texts(&function.decorator_list),
            kind: DefKind::Function {
                is_async: function.is_async,
                params: self.params(&function.parameters),
                returns: function
                    .returns
                    .as_deref()
                    .map(|returns| self.text(returns.range())),
            },
            in_class,
        };
        self.facts.defs.push(def);
        for decorator in &function.decorator_list {
            self.visit_decorator(decorator);
        }
        if let Some(type_params) = &function.type_params {
            self.visit_type_params(type_params);
        }
        self.visit_parameters(&function.parameters);
        if let Some(returns) = &function.returns {
            self.visit_annotation(returns);
        }
        self.scope.push(function.name.id.to_string());
        self.scope.push("<locals>".to_owned());
        self.function += 1;
        self.visit_body(&function.body);
        self.function -= 1;
        self.scope.truncate(self.scope.len().saturating_sub(2));
    }

    fn class(&mut self, class: &StmtClassDef, in_class: bool) {
        let bases = class
            .arguments
            .as_deref()
            .map_or_else(Vec::new, |arguments| {
                let mut items: Vec<(TextSize, String)> = arguments
                    .args
                    .iter()
                    .map(|base| (base.start(), self.text(base.range())))
                    .collect();
                items.extend(arguments.keywords.iter().map(|keyword| {
                    let value = self.text(keyword.value.range());
                    let text = match &keyword.arg {
                        Some(arg) => format!("{}={value}", arg.id),
                        None => format!("**{value}"),
                    };
                    (keyword.start(), text)
                }));
                items.sort_by_key(|(at, _)| *at);
                items.into_iter().map(|(_, text)| text).collect()
            });
        let def = Def {
            line: self.keyword_line(class.range, &class.decorator_list),
            name: class.name.id.to_string(),
            qualname: self.qualname(class.name.id.as_str()),
            decorators: self.texts(&class.decorator_list),
            kind: DefKind::Class { bases },
            in_class,
        };
        self.facts.defs.push(def);
        for decorator in &class.decorator_list {
            self.visit_decorator(decorator);
        }
        if let Some(type_params) = &class.type_params {
            self.visit_type_params(type_params);
        }
        if let Some(arguments) = &class.arguments {
            self.visit_arguments(arguments);
        }
        self.scope.push(class.name.id.to_string());
        for stmt in &class.body {
            self.class_body = true;
            self.visit_stmt(stmt);
        }
        self.class_body = false;
        self.scope.pop();
    }

    /// An `if` and its `elif` and `else` clauses: a body is type-checking where its own test is
    /// `TYPE_CHECKING`, as CPython reads an `elif` as an `if` inside the `else`.
    fn if_clauses(&mut self, stmt: &StmtIf) {
        self.guarded_body(Some(&stmt.test), &stmt.body);
        for clause in &stmt.elif_else_clauses {
            self.guarded_body(clause.test.as_ref(), &clause.body);
        }
    }

    fn guarded_body(&mut self, test: Option<&Expr>, body: &[Stmt]) {
        let type_checking = test.is_some_and(is_type_checking);
        if let Some(test) = test {
            self.visit_expr(test);
        }
        self.type_checking += usize::from(type_checking);
        self.visit_body(body);
        self.type_checking -= usize::from(type_checking);
    }

    fn import_error_try(&mut self, stmt: &StmtTry) {
        self.try_import_error += 1;
        self.visit_body(&stmt.body);
        for handler in &stmt.handlers {
            self.visit_except_handler(handler);
        }
        self.try_import_error -= 1;
        self.visit_body(&stmt.orelse);
        self.visit_body(&stmt.finalbody);
    }

    fn import(&mut self, import: &StmtImport) {
        let (line, context) = (self.line(import.start()), self.context());
        self.facts
            .imports
            .extend(import.names.iter().map(|alias| Import {
                line,
                kind: ImportKind::Import,
                module: Some(alias.name.id.to_string()),
                level: 0,
                name: None,
                asname: alias.asname.as_ref().map(|asname| asname.id.to_string()),
                context,
            }));
    }

    fn import_from(&mut self, from: &StmtImportFrom) {
        let (line, context) = (self.line(from.start()), self.context());
        self.facts
            .imports
            .extend(from.names.iter().map(|alias| Import {
                line,
                kind: ImportKind::From,
                module: from.module.as_ref().map(|module| module.id.to_string()),
                level: from.level,
                name: Some(alias.name.id.to_string()),
                asname: alias.asname.as_ref().map(|asname| asname.id.to_string()),
                context,
            }));
    }
}

impl<'a> Visitor<'a> for Collector<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let in_class = std::mem::replace(&mut self.class_body, false);
        if self.function == 0 && !in_class && self.scope.is_empty() {
            self.record_all(stmt);
        }
        match stmt {
            Stmt::Import(import) => self.import(import),
            Stmt::ImportFrom(from) => self.import_from(from),
            Stmt::FunctionDef(function) => self.function(function, in_class),
            Stmt::ClassDef(class) => self.class(class, in_class),
            Stmt::If(stmt) => self.if_clauses(stmt),
            Stmt::Try(stmt) if catches_import_error(&stmt.handlers) => self.import_error_try(stmt),
            _ => visitor::walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            let start = call.start();
            let call = Call {
                line: self.line(start),
                col: self.col(start),
                callee: self.text(call.func.range()),
            };
            self.facts.calls.push(call);
        }
        visitor::walk_expr(self, expr);
    }
}

/// How `stmt` changes `__all__`, if it does, and the names when they are a literal of strings.
fn all_change(stmt: &Stmt) -> Option<(AllOp, Option<Vec<String>>)> {
    match stmt {
        Stmt::Assign(assign) => match assign.targets.as_slice() {
            [target] if is_name(target, "__all__") => {
                Some((AllOp::Assign, string_list(&assign.value)))
            }
            _ => None,
        },
        Stmt::AnnAssign(assign) if is_name(&assign.target, "__all__") => assign
            .value
            .as_deref()
            .map(|value| (AllOp::Assign, string_list(value))),
        Stmt::AugAssign(assign)
            if assign.op == Operator::Add && is_name(&assign.target, "__all__") =>
        {
            Some((AllOp::AugAdd, string_list(&assign.value)))
        }
        Stmt::Expr(expr) => {
            let Expr::Call(call) = &*expr.value else {
                return None;
            };
            let (Expr::Attribute(method), [arg], []) = (
                &*call.func,
                &*call.arguments.args,
                &*call.arguments.keywords,
            ) else {
                return None;
            };
            if !is_name(&method.value, "__all__") {
                return None;
            }
            match method.attr.id.as_str() {
                "extend" => Some((AllOp::Extend, string_list(arg))),
                "append" => Some((
                    AllOp::Append,
                    match arg {
                        Expr::StringLiteral(string) => Some(vec![string.value.to_str().to_owned()]),
                        _ => None,
                    },
                )),
                _ => None,
            }
        }
        _ => None,
    }
}

fn is_name(expr: &Expr, id: &str) -> bool {
    matches!(expr, Expr::Name(name) if name.id.as_str() == id)
}

fn string_list(expr: &Expr) -> Option<Vec<String>> {
    let elts = match expr {
        Expr::List(list) => &list.elts,
        Expr::Tuple(tuple) => &tuple.elts,
        _ => return None,
    };
    elts.iter()
        .map(|elt| match elt {
            Expr::StringLiteral(string) => Some(string.value.to_str().to_owned()),
            _ => None,
        })
        .collect()
}

/// `if TYPE_CHECKING:` or `if <anything>.TYPE_CHECKING:`.
fn is_type_checking(test: &Expr) -> bool {
    match test {
        Expr::Name(name) => name.id.as_str() == "TYPE_CHECKING",
        Expr::Attribute(attribute) => attribute.attr.id.as_str() == "TYPE_CHECKING",
        _ => false,
    }
}

fn catches_import_error(handlers: &[ExceptHandler]) -> bool {
    fn names_import_error(expr: &Expr) -> bool {
        match expr {
            Expr::Name(name) => matches!(name.id.as_str(), "ImportError" | "ModuleNotFoundError"),
            Expr::Attribute(attribute) => matches!(
                attribute.attr.id.as_str(),
                "ImportError" | "ModuleNotFoundError"
            ),
            Expr::Tuple(tuple) => tuple.elts.iter().any(names_import_error),
            _ => false,
        }
    }
    handlers.iter().any(|handler| match handler {
        ExceptHandler::ExceptHandler(handler) => {
            handler.type_.as_deref().is_some_and(names_import_error)
        }
    })
}

/// `# type: ignore`, `#type:ignore[x]`, `# type: ignore  # reason`: the comment starts with
/// `type:` and then `ignore`, followed by its end, a `[`, whitespace or `#`.
#[must_use]
pub fn is_type_ignore(comment: &str) -> bool {
    comment
        .strip_prefix('#')
        .and_then(|rest| rest.trim_start().strip_prefix("type:"))
        .and_then(|rest| rest.trim_start().strip_prefix("ignore"))
        .is_some_and(|rest| {
            rest.chars()
                .next()
                .is_none_or(|c| c == '[' || c == '#' || c.is_whitespace())
        })
}

/// The facts of `file` as one JSON object, in the shape the CPython recorder writes.
#[must_use]
pub fn to_json(file: &str, facts: &Facts) -> Value {
    json!({
        "file": file,
        "imports": facts.imports.iter().map(|import| json!({
            "line": import.line,
            "kind": match import.kind {
                ImportKind::Import => "import",
                ImportKind::From => "from",
            },
            "module": import.module,
            "level": import.level,
            "name": import.name,
            "asname": import.asname,
            "type_checking": import.context.type_checking,
            "try_import_error": import.context.try_import_error,
            "function": import.context.function,
        })).collect::<Vec<_>>(),
        "defs": facts.defs.iter().map(def_json).collect::<Vec<_>>(),
        "calls": facts.calls.iter().map(|call| json!({
            "line": call.line,
            "col": call.col,
            "callee": call.callee,
        })).collect::<Vec<_>>(),
        "all": facts.all.iter().map(|change| json!({
            "line": change.line,
            "op": change.op.as_str(),
            "names": change.names,
        })).collect::<Vec<_>>(),
        "comments": facts.comments.iter().map(|comment| json!({
            "line": comment.line,
            "kind": match comment.kind {
                CommentKind::TypeIgnore => "type_ignore",
                CommentKind::EessExclude => "eess_exclude",
            },
            "text": comment.text,
        })).collect::<Vec<_>>(),
    })
}

fn def_json(def: &Def) -> Value {
    match &def.kind {
        DefKind::Class { bases } => json!({
            "line": def.line,
            "name": def.name,
            "qualname": def.qualname,
            "in_class": def.in_class,
            "decorators": def.decorators,
            "kind": "class",
            "bases": bases,
        }),
        DefKind::Function {
            is_async,
            params,
            returns,
        } => json!({
            "line": def.line,
            "name": def.name,
            "qualname": def.qualname,
            "in_class": def.in_class,
            "decorators": def.decorators,
            "kind": "function",
            "async": is_async,
            "params": params.iter().map(|param| json!({
                "name": param.name,
                "kind": param.kind.as_str(),
                "annotation": param.annotation,
                "default": param.has_default,
            })).collect::<Vec<_>>(),
            "returns": returns,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::{CommentKind, DefKind, Facts, ImportKind, ParamKind, is_type_ignore};
    use crate::{Parse, PyVersion, facts};

    fn read(source: &str) -> Facts {
        facts(source, PyVersion::Py314).unwrap()
    }

    #[test]
    fn imports_carry_their_context() {
        let facts = read(
            "from typing import TYPE_CHECKING\nif TYPE_CHECKING:\n    from .a import B\ntry:\n    import ujson as json\nexcept ImportError:\n    import json\ndef f():\n    import os\n",
        );
        let contexts: Vec<_> = facts
            .imports
            .iter()
            .map(|import| {
                (
                    import.line,
                    import.context.type_checking,
                    import.context.try_import_error,
                    import.context.function,
                )
            })
            .collect();
        assert_eq!(
            contexts,
            [
                (1, false, false, false),
                (3, true, false, false),
                (5, false, true, false),
                (7, false, true, false),
                (9, false, false, true),
            ]
        );
        let relative = &facts.imports[1];
        assert_eq!(
            (relative.kind, relative.level, relative.module.as_deref()),
            (ImportKind::From, 1, Some("a"))
        );
        assert_eq!(facts.imports[2].asname.as_deref(), Some("json"));
    }

    #[test]
    fn a_def_is_on_its_keywords_line_and_its_text_is_as_written() {
        let facts = read(
            "@dec(1)\n@other\nasync def g(a: 'X', /, *b: int, c: list[ int ]=3, **d) -> None: ...\n",
        );
        let def = &facts.defs[0];
        assert_eq!(def.line, 3);
        assert_eq!(def.decorators, ["dec(1)", "other"]);
        let DefKind::Function {
            params,
            returns,
            is_async,
        } = &def.kind
        else {
            panic!("not a function: {def:?}")
        };
        assert!(is_async);
        assert_eq!(returns.as_deref(), Some("None"));
        let params: Vec<_> = params
            .iter()
            .map(|param| {
                (
                    param.name.as_str(),
                    param.kind,
                    param.annotation.as_deref(),
                    param.has_default,
                )
            })
            .collect();
        assert_eq!(
            params,
            [
                ("a", ParamKind::PositionalOnly, Some("'X'"), false),
                ("b", ParamKind::VarArgs, Some("int"), false),
                ("c", ParamKind::KeywordOnly, Some("list[ int ]"), true),
                ("d", ParamKind::VarKeywords, None, false),
            ]
        );
    }

    #[test]
    fn qualnames_follow_classes_and_functions_as_cpython_names_them() {
        let facts = read(
            "class A(Base, metaclass=M):\n    def m(self):\n        def g(): pass\n    class B: pass\n",
        );
        let defs: Vec<_> = facts
            .defs
            .iter()
            .map(|def| (def.qualname.as_str(), def.in_class))
            .collect();
        assert_eq!(
            defs,
            [
                ("A", false),
                ("A.m", true),
                ("A.m.<locals>.g", false),
                ("A.B", true),
            ]
        );
        assert_eq!(
            facts.defs[0].kind,
            DefKind::Class {
                bases: vec!["Base".to_owned(), "metaclass=M".to_owned()]
            }
        );
    }

    #[test]
    fn calls_are_placed_by_line_and_byte_column() {
        let facts = read("s = 'é'; print(a.b(1))\n");
        let calls: Vec<_> = facts
            .calls
            .iter()
            .map(|call| (call.line, call.col, call.callee.as_str()))
            .collect();
        assert_eq!(calls, [(1, 10, "print"), (1, 16, "a.b")]);
    }

    #[test]
    fn all_changes_keep_literal_names_and_decline_computed_ones() {
        let facts = read(
            "__all__ = ['a', 'b']\n__all__ += ('c',)\n__all__.extend(['d'])\n__all__.append('e')\n__all__ = names()\ndef f():\n    __all__ = ['x']\n",
        );
        let changes: Vec<_> = facts
            .all
            .iter()
            .map(|change| (change.line, change.op.as_str(), change.names.clone()))
            .collect();
        let names = |names: &[&str]| Some(names.iter().map(|&name| name.to_owned()).collect());
        assert_eq!(
            changes,
            [
                (1, "=", names(&["a", "b"])),
                (2, "+=", names(&["c"])),
                (3, "extend", names(&["d"])),
                (4, "append", names(&["e"])),
                (5, "=", None),
            ]
        );
    }

    #[test]
    fn comments_a_rule_reads_are_kept_and_others_are_not() {
        let facts =
            read("x = 1  # type: ignore[attr-defined]\n# eess-exclude rule-x: why\n# plain\n");
        let comments: Vec<_> = facts
            .comments
            .iter()
            .map(|comment| (comment.line, comment.kind))
            .collect();
        assert_eq!(
            comments,
            [(1, CommentKind::TypeIgnore), (2, CommentKind::EessExclude)]
        );
    }

    #[test]
    fn type_ignore_is_read_as_mypy_reads_it() {
        assert!(is_type_ignore("# type: ignore"));
        assert!(is_type_ignore("#type:ignore[attr-defined]  # because"));
        assert!(!is_type_ignore("# type: ignored"));
        assert!(!is_type_ignore("# type: int"));
    }

    #[test]
    fn a_source_that_does_not_parse_has_no_facts_but_parses_answer() {
        assert!(matches!(
            facts("x = = 1\n", PyVersion::Py314),
            Err(Parse::SyntaxError { .. })
        ));
    }
}

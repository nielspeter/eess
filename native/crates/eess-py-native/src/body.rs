//! A module's own statements as the reading of what it binds reads them ([`crate::bindings`], bug 0896): what each
//! binds and takes away, its branches and its lines, and no expression. Made once from the tree a text's facts are
//! read from, and kept with them ([`crate::facts::Facts::body`]): the tree itself is many times the text, and each
//! name asked of a module was a parse of its own.
//!
//! Only the module's own code is kept as statements. A function's or a class's body is another scope: all that is
//! asked of it is which of the module's names it may take away ([`Kind::Def`]).
use std::collections::BTreeSet;
use std::sync::Arc;

use ruff_python_ast::statement_visitor::{StatementVisitor, walk_except_handler, walk_stmt};
use ruff_python_ast::{self as ast, ExceptHandler, Expr, Stmt};
use ruff_source_file::LineIndex;
use ruff_text_size::Ranged;

use crate::facts::bound_names;

/// A module's own statements, in their order.
pub(crate) type Body = Arc<[Statement]>;

/// One statement, by the lines it starts and ends on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Statement {
    pub first: usize,
    pub last: usize,
    pub kind: Kind,
}

/// What a statement is, as far as what a module binds turns on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Kind {
    /// `import a.b as c`.
    Import(Vec<Alias>),
    /// `from ..m import a as b`.
    ImportFrom {
        module: Option<String>,
        level: u32,
        names: Vec<Alias>,
    },
    /// A function or a class, and the module's names that something under it takes away: a `del` or an `except … as`
    /// of a name its scope says is `global`.
    Def {
        name: String,
        takes_away: Vec<String>,
    },
    /// An assignment with a value, by the names its targets bind.
    Assign(Vec<String>),
    /// A `type` statement, by the names its target binds.
    TypeAlias(Vec<String>),
    /// A `del`, by the names it deletes.
    Delete(Vec<String>),
    /// An `if`: its body, then each `elif` and `else`.
    If(Vec<Branch>),
    Try(Box<Tried>),
    /// A `with`, by the names its `as` targets bind.
    With {
        binds: Vec<String>,
        body: Vec<Statement>,
    },
    /// A `for`, by the names its target binds.
    For {
        binds: Vec<String>,
        body: Vec<Statement>,
        orelse: Vec<Statement>,
    },
    While {
        body: Vec<Statement>,
        orelse: Vec<Statement>,
    },
    /// A `match`, by the body of each case.
    Match(Vec<Vec<Statement>>),
    /// Any other: it binds nothing and takes nothing away.
    Other,
}

/// One name of an import, and the line it is written on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Alias {
    pub name: String,
    pub asname: Option<String>,
    pub line: usize,
}

/// A branch of an `if`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Branch {
    /// Whether it is the `else`: it has no test.
    pub is_else: bool,
    pub body: Vec<Statement>,
}

/// A `try`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tried {
    pub body: Vec<Statement>,
    pub handlers: Vec<Handler>,
    pub orelse: Vec<Statement>,
    pub finalbody: Vec<Statement>,
    /// `except*`.
    pub is_star: bool,
    /// Whether one of its handlers catches the `ImportError` of a name that a module does not have: a bare one, or one of
    /// that class or of a class over it. `ModuleNotFoundError` is under it, and does not.
    pub catches_import_error: bool,
}

/// An `except` of a `try`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Handler {
    /// `except … as name`.
    pub name: Option<String>,
    pub body: Vec<Statement>,
}

/// The statements of `body`, a module's own, with their lines by `index`.
pub(crate) fn of(body: &[Stmt], index: &LineIndex) -> Body {
    statements(body, index).into()
}

fn statements(body: &[Stmt], index: &LineIndex) -> Vec<Statement> {
    let statement = |statement: &Stmt| Statement {
        first: index.line_index(statement.start()).get(),
        last: index.line_index(statement.end()).get(),
        kind: kind(statement, index),
    };
    body.iter().map(statement).collect()
}

fn kind(statement: &Stmt, index: &LineIndex) -> Kind {
    let block = |body: &[Stmt]| statements(body, index);
    let alias = |alias: &ast::Alias| Alias {
        name: alias.name.to_string(),
        asname: alias.asname.as_ref().map(ToString::to_string),
        line: index.line_index(alias.start()).get(),
    };
    match statement {
        Stmt::Import(import) => Kind::Import(import.names.iter().map(alias).collect()),
        Stmt::ImportFrom(import) => Kind::ImportFrom {
            module: import.module.as_ref().map(ToString::to_string),
            level: import.level,
            names: import.names.iter().map(alias).collect(),
        },
        Stmt::FunctionDef(def) => Kind::Def {
            name: def.name.to_string(),
            takes_away: taken_away(statement),
        },
        Stmt::ClassDef(def) => Kind::Def {
            name: def.name.to_string(),
            takes_away: taken_away(statement),
        },
        Stmt::Assign(assign) => Kind::Assign(names(assign.targets.iter())),
        Stmt::AnnAssign(assign) if assign.value.is_some() => Kind::Assign(names([&*assign.target])),
        Stmt::TypeAlias(alias) => Kind::TypeAlias(names([&*alias.name])),
        Stmt::Delete(delete) => Kind::Delete(names(delete.targets.iter())),
        Stmt::If(branch) => {
            let first = Branch {
                is_else: false,
                body: block(&branch.body),
            };
            let others = branch.elif_else_clauses.iter().map(|clause| Branch {
                is_else: clause.test.is_none(),
                body: block(&clause.body),
            });
            Kind::If(std::iter::once(first).chain(others).collect())
        }
        Stmt::Try(tried) => {
            let handler = |ExceptHandler::ExceptHandler(caught): &ExceptHandler| Handler {
                name: caught.name.as_ref().map(ToString::to_string),
                body: block(&caught.body),
            };
            Kind::Try(Box::new(Tried {
                body: block(&tried.body),
                handlers: tried.handlers.iter().map(handler).collect(),
                orelse: block(&tried.orelse),
                finalbody: block(&tried.finalbody),
                is_star: tried.is_star,
                catches_import_error: catches_import_error(&tried.handlers),
            }))
        }
        Stmt::With(with) => Kind::With {
            binds: names(
                with.items
                    .iter()
                    .filter_map(|item| item.optional_vars.as_deref()),
            ),
            body: block(&with.body),
        },
        Stmt::For(looped) => Kind::For {
            binds: names([&*looped.target]),
            body: block(&looped.body),
            orelse: block(&looped.orelse),
        },
        Stmt::While(looped) => Kind::While {
            body: block(&looped.body),
            orelse: block(&looped.orelse),
        },
        Stmt::Match(matched) => {
            Kind::Match(matched.cases.iter().map(|case| block(&case.body)).collect())
        }
        _ => Kind::Other,
    }
}

/// The names that assignments to `targets` bind: each name itself, or those of a tuple or a list unpacked into.
fn names<'a>(targets: impl IntoIterator<Item = &'a Expr>) -> Vec<String> {
    let mut bound = Vec::new();
    for target in targets {
        bound_names(target, &mut bound);
    }
    bound.iter().map(|name| name.id.to_string()).collect()
}

/// Whether one of `handlers` catches the `ImportError` of a name that a module does not have.
fn catches_import_error(handlers: &[ExceptHandler]) -> bool {
    fn is_over(class: &Expr) -> bool {
        let name = match class {
            Expr::Name(name) => name.id.as_str(),
            Expr::Attribute(attribute) => attribute.attr.as_str(),
            Expr::Tuple(classes) => return classes.elts.iter().any(is_over),
            _ => return false,
        };
        matches!(name, "ImportError" | "Exception" | "BaseException")
    }
    handlers
        .iter()
        .any(|ExceptHandler::ExceptHandler(handler)| handler.type_.as_deref().is_none_or(is_over))
}

/// The module's names that `def`, a function or a class of its own, may take away.
fn taken_away(def: &Stmt) -> Vec<String> {
    let mut taken = TakenAway::default();
    taken.visit_stmt(def);
    taken.found.into_iter().collect()
}

/// Looks for what takes a name of the module away again under a function or a class: a `del` of it, or an
/// `except … as` it, whose end unbinds it, only where that scope says the name is `global`, for else it is its own.
#[derive(Default)]
struct TakenAway<'a> {
    /// The names the scope being read says are `global`.
    global: BTreeSet<&'a str>,
    found: BTreeSet<String>,
}

impl TakenAway<'_> {
    /// Whether `name`, under the function or the class being read, is the module's: its scope says it is `global`.
    fn is_the_modules(&self, name: &str) -> bool {
        self.global.contains(name)
    }
}

/// Looks for the names one scope says are `global`.
#[derive(Default)]
struct SaysGlobal<'a> {
    names: BTreeSet<&'a str>,
}

impl<'a> StatementVisitor<'a> for SaysGlobal<'a> {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        match statement {
            Stmt::Global(global) => self
                .names
                .extend(global.names.iter().map(ast::Identifier::as_str)),
            // Another scope says it for itself.
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {}
            _ => walk_stmt(self, statement),
        }
    }
}

impl<'a> StatementVisitor<'a> for TakenAway<'a> {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        let inner = match statement {
            Stmt::FunctionDef(function) => Some(&function.body),
            Stmt::ClassDef(class) => Some(&class.body),
            _ => None,
        };
        if let Some(body) = inner {
            let mut says = SaysGlobal::default();
            says.visit_body(body);
            let around = std::mem::replace(&mut self.global, says.names);
            self.visit_body(body);
            self.global = around;
            return;
        }
        if let Stmt::Delete(delete) = statement {
            let mut deleted = Vec::new();
            for target in &delete.targets {
                bound_names(target, &mut deleted);
            }
            let ours = deleted.iter().map(|name| name.id.as_str());
            let ours: Vec<String> = ours
                .filter(|name| self.is_the_modules(name))
                .map(str::to_owned)
                .collect();
            self.found.extend(ours);
        }
        walk_stmt(self, statement);
    }

    fn visit_except_handler(&mut self, handler: &'a ExceptHandler) {
        let ExceptHandler::ExceptHandler(caught) = handler;
        let name = caught.name.as_ref().map(ast::Identifier::as_str);
        if let Some(name) = name.filter(|name| self.is_the_modules(name)) {
            self.found.insert(name.to_owned());
        }
        walk_except_handler(self, handler);
    }
}

/// Whether something in `body` may take the module's `name` away.
pub(crate) fn takes_away(body: &[Statement], name: &str) -> bool {
    body.iter().any(|statement| statement.takes_away(name))
}

impl Statement {
    /// Whether the statement may take the module's `name` away: a `del` of it, or an `except … as` it, at any depth in it.
    pub(crate) fn takes_away(&self, name: &str) -> bool {
        let has = |names: &[String]| names.iter().any(|taken| taken == name);
        match &self.kind {
            Kind::Delete(names) => has(names),
            Kind::Def { takes_away, .. } => has(takes_away),
            Kind::If(branches) => branches.iter().any(|branch| takes_away(&branch.body, name)),
            Kind::Try(tried) => {
                takes_away(&tried.body, name)
                    || tried
                        .handlers
                        .iter()
                        .any(|handler| handler.takes_away(name))
                    || takes_away(&tried.orelse, name)
                    || takes_away(&tried.finalbody, name)
            }
            Kind::With { body, .. } => takes_away(body, name),
            Kind::For { body, orelse, .. } | Kind::While { body, orelse } => {
                takes_away(body, name) || takes_away(orelse, name)
            }
            Kind::Match(cases) => cases.iter().any(|body| takes_away(body, name)),
            Kind::Import(_)
            | Kind::ImportFrom { .. }
            | Kind::Assign(_)
            | Kind::TypeAlias(_)
            | Kind::Other => false,
        }
    }
}

impl Handler {
    /// Whether the handler may take the module's `name` away: it catches as it, or something in it does.
    pub(crate) fn takes_away(&self, name: &str) -> bool {
        self.name.as_deref() == Some(name) || takes_away(&self.body, name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The statements of `source`, a module's own.
    fn body(source: &str) -> Body {
        let parsed = crate::module(source, crate::PyVersion::Py314).unwrap();
        of(&parsed.syntax().body, &LineIndex::from_source_text(source))
    }

    /// The module's names that the one definition of `source` may take away.
    fn taken(source: &str) -> Vec<String> {
        let body = body(source);
        let [statement] = &*body else {
            panic!("{body:?}")
        };
        let Kind::Def { takes_away, .. } = &statement.kind else {
            panic!("{statement:?}")
        };
        takes_away.clone()
    }

    /// Under a function or a class, a `del` or an `except … as` takes a name of the module away only where that scope says
    /// the name is `global`: else the name is the scope's own. A scope under it says so for itself.
    #[test]
    fn a_definition_takes_away_only_the_names_its_scope_says_are_global() {
        let deletes = "def f():\n    global a\n    del a, b\n";
        assert_eq!(taken(deletes), ["a"]);
        assert_eq!(taken("def f():\n    del a\n"), [""; 0]);
        let catches = "def f():\n    global a\n    try:\n        pass\n    except E as a:\n        pass\n    except E as b:\n        pass\n";
        assert_eq!(taken(catches), ["a"]);
        let its_own = "def f():\n    try:\n        pass\n    except E as a:\n        pass\n";
        assert_eq!(taken(its_own), [""; 0]);
        // A class says it as a function does, and what is under a scope says it for itself.
        assert_eq!(taken("class C:\n    global a\n    del a\n"), ["a"]);
        let inner = "def f():\n    global a\n    def g():\n        del a\n        global b\n        del b\n";
        assert_eq!(taken(inner), ["b"]);
    }

    /// A class is a definition by its name, and its body is no statement of the module's: what it binds is the class's,
    /// and what it deletes is its own but where it says `global`.
    #[test]
    fn a_classs_body_is_not_the_modules() {
        let body = body("class C:\n    x = 1\n    del y\n");
        let [statement] = &*body else {
            panic!("{body:?}")
        };
        let class = Kind::Def {
            name: "C".to_owned(),
            takes_away: Vec::new(),
        };
        assert_eq!(statement.kind, class);
        assert!(!statement.takes_away("y"));
        assert_eq!((statement.first, statement.last), (1, 3));
    }
}

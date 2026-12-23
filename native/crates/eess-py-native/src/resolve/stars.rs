//! Whether a `from m import *` in a package's `__init__` may give the package another `__path__`: a `*` takes a
//! name that starts with an underscore only where the module's `__all__` lists it.
use std::collections::BTreeSet;

use ruff_python_ast::statement_visitor::{StatementVisitor, walk_stmt};
use ruff_python_ast::{Expr, Operator, Stmt};

use crate::bindings::bound_by;
use crate::facts::{AllOp, Facts, ImportKind, all_change, dotted_parts};
use crate::own_path::PathUse;

use super::{Found, ModuleOrigin, Order, Resolver, absolute_from};

impl Resolver {
    /// What `stars`, the modules the `__init__` of `package` takes `*` from, do to its path: another one where the
    /// `__all__` of one of them lists `__path__`.
    pub(super) fn path_of_stars(
        &self,
        package: &str,
        stars: &[(u32, Option<String>)],
        order: Order,
    ) -> PathUse {
        let given = stars.iter().map(|(level, module)| {
            let name = absolute_from(package, *level, module.as_deref());
            self.path_of_lists(name, order)
        });
        given.max().unwrap_or(PathUse::Reads)
    }

    /// Whether the `__all__` of `module` lists `__path__` (`Replaces`), does not (`Reads`), or is not read (`Adds`:
    /// it may be given one, and is not known to be). One put together from the lists of other modules is followed
    /// into them. No module of the standard library lists it (each was asked, on the four Pythons).
    /// The lists that lists are put together from wait on the heap: a chain of them can be of any length.
    fn path_of_lists(&self, module: Option<String>, order: Order) -> PathUse {
        let (mut asked, mut waiting, mut most) = (BTreeSet::new(), vec![module], PathUse::Reads);
        while let Some(module) = waiting.pop() {
            most = most.max(self.path_of_a_list(module, order, &mut asked, &mut waiting));
            if most == PathUse::Replaces {
                break;
            }
        }
        most
    }

    /// What the `__all__` of one module says, its others put on `waiting`.
    fn path_of_a_list(
        &self,
        module: Option<String>,
        order: Order,
        asked: &mut BTreeSet<String>,
        waiting: &mut Vec<Option<String>>,
    ) -> PathUse {
        let Some(module) = module else {
            return PathUse::Adds;
        };
        if !asked.insert(module.clone()) {
            return PathUse::Reads;
        }
        self.ask(&module);
        let (path, package) = match self.by_files(&module, order) {
            Found::File { path, package, .. } => (path, package),
            Found::Builtin | Found::Frozen | Found::Stdlib | Found::Namespace { .. } => {
                return PathUse::Reads;
            }
            Found::NotFound | Found::Declined { .. } => return PathUse::Adds,
        };
        if self.owner_at(&path) == Some(ModuleOrigin::Stdlib) {
            return PathUse::Reads;
        }
        let at = self.source_beside(&path).unwrap_or(path);
        let Some(source) = self.reading.text(&at, self.version) else {
            return PathUse::Adds;
        };
        let Ok((parsed, scopes)) = crate::compiled(&source, self.version) else {
            return PathUse::Adds;
        };
        let facts = crate::facts::read(&source, &parsed, scopes);
        if crate::bindings::binds_all_unread(&facts) {
            return PathUse::Adds;
        }
        let mut all = Lists {
            read: true,
            texts: Vec::new(),
            others: Vec::new(),
        };
        all.visit_body(&parsed.syntax().body);
        if all.texts.iter().any(|name| name == "__path__") {
            return PathUse::Replaces;
        }
        let base = if package {
            module.as_str()
        } else {
            module.rsplit_once('.').map_or("", |(parent, _)| parent)
        };
        let others = all
            .others
            .iter()
            .map(|list| module_of_a_list(list, &facts, base));
        let lists: Option<Vec<String>> = others.collect();
        let (true, Some(lists)) = (all.read, lists) else {
            return PathUse::Adds;
        };
        waiting.extend(lists.into_iter().map(Some));
        PathUse::Reads
    }
}

/// What a module's `__all__` is put together from: texts, and the lists of other modules, each by its names
/// (`first_all`, `first.__all__`). `read`: nothing else is in it.
struct Lists {
    read: bool,
    texts: Vec<String>,
    others: Vec<Vec<String>>,
}

impl Lists {
    /// Takes apart a list: texts, `+`, `*` and other lists.
    fn take(&mut self, expr: &Expr) {
        match expr {
            Expr::StringLiteral(text) => self.texts.push(text.value.to_str().to_owned()),
            Expr::List(list) => list.elts.iter().for_each(|each| self.take(each)),
            Expr::Tuple(tuple) => tuple.elts.iter().for_each(|each| self.take(each)),
            Expr::Starred(starred) => self.take(&starred.value),
            Expr::BinOp(sum) if sum.op == Operator::Add => {
                self.take(&sum.left);
                self.take(&sum.right);
            }
            // Its own, as it was.
            Expr::Name(name) if name.id == "__all__" => {}
            _ => match dotted_parts(expr) {
                Some(parts) => self.others.push(parts),
                None => self.read = false,
            },
        }
    }
}

impl<'a> StatementVisitor<'a> for Lists {
    fn visit_stmt(&mut self, statement: &'a Stmt) {
        match (all_change(statement).map(|(op, _)| op), statement) {
            (None, _) => {}
            (Some(AllOp::Other), _) => self.read = false,
            (_, Stmt::Assign(assign)) => self.take(&assign.value),
            (_, Stmt::AugAssign(assign)) => self.take(&assign.value),
            (_, Stmt::AnnAssign(assign)) => assign.value.iter().for_each(|list| self.take(list)),
            // `__all__.extend(…)`, `__all__.append(…)`
            (_, Stmt::Expr(call)) => match &*call.value {
                Expr::Call(call) => call.arguments.args.iter().for_each(|list| self.take(list)),
                _ => self.read = false,
            },
            _ => self.read = false,
        }
        walk_stmt(self, statement);
    }
}

/// The module whose `__all__` the name `list` is, in a module of the package `base`: one imported (`from .a import
/// __all__ as a_all`) or an attribute of an import (`a.__all__`); `None` for any other.
fn module_of_a_list(list: &[String], facts: &Facts, base: &str) -> Option<String> {
    let (first, rest) = list.split_first()?;
    let mut bound = facts
        .imports
        .iter()
        .filter(|import| bound_by(import) == Some(first));
    let (import, None) = (bound.next()?, bound.next()) else {
        return None;
    };
    let module = absolute_from(base, import.level, import.module.as_deref())?;
    let inner = match rest.split_last() {
        None if import.name.as_deref() == Some("__all__") => return Some(module),
        Some((last, inner)) if last == "__all__" => inner,
        _ => return None,
    };
    let module = match (import.kind, &import.name, &import.asname) {
        (ImportKind::From, Some(name), _) => format!("{module}.{name}"),
        (_, _, Some(_)) => module,
        _ => super::first_name(&module),
    };
    Some(
        std::iter::once(module)
            .chain(inner.iter().cloned())
            .collect::<Vec<_>>()
            .join("."),
    )
}

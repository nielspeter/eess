//! Whether a package's `__init__` extends its own `__path__`, which is where Python looks for its submodules, by one of
//! the two documented namespace forms: read from the parse, never from the text of its lines.
//!
//! `__path__ = pkgutil.extend_path(__path__, __name__)` and `pkg_resources.declare_namespace(__name__)` say that other
//! folders hold modules of the package too. Anything else a package does with its path is not followed: eess-py judges
//! the source as it is written, and the package's submodules are those its own folder holds (ADR-026).
use std::collections::BTreeMap;

use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, ExprAttribute, ExprCall, Stmt, StmtAssign};
use ruff_source_file::LineIndex;

use crate::PyVersion;
use crate::facts::{Facts, dotted_parts, first_name_start};

/// What a package does with its own `__path__`, as far as eess-py reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PathUse {
    /// Nothing that is read: its submodules are those its own folder holds.
    Reads,
    /// Adds folders after its own by a namespace form, so that a module its folder holds is still the one found
    /// (`__path__ = extend_path(__path__, __name__)`, `declare_namespace(__name__)`).
    Adds,
    /// Its `__init__` cannot be read or does not parse: whether it holds a namespace form is not known.
    NotRead,
}

/// The path by its name.
const PATH: &str = "__path__";

/// How `source`, a package's `__init__`, uses its own path.
pub(crate) fn read(source: &str, version: PyVersion) -> PathUse {
    let Ok((parsed, scopes)) = crate::compiled(source, version) else {
        return PathUse::NotRead;
    };
    let facts = crate::facts::read(source, &parsed, scopes);
    let mut walk = Walk {
        names: Names::of(source, &facts),
        how: PathUse::Reads,
    };
    walk.visit_body(&parsed.syntax().body);
    walk.how
}

/// A dotted name where it stands: its line, its column and its names.
type Spelled = (usize, usize, Vec<String>);

/// What a dotted name names, and whether that is known; one that is not is as it is written.
type Origin = (Option<String>, bool);

/// What each dotted name a module reads names, as the scopes resolve it.
struct Names<'a> {
    source: &'a str,
    index: LineIndex,
    read: BTreeMap<Spelled, Origin>,
}

impl<'a> Names<'a> {
    fn of(source: &'a str, facts: &Facts) -> Names<'a> {
        let read = facts.references.iter().map(|read| {
            let known = read.resolved.declined.is_none();
            let name = if known {
                read.resolved.qualified.clone()
            } else {
                Some(read.parts.join("."))
            };
            ((read.line, read.col, read.parts.clone()), (name, known))
        });
        Names {
            source,
            index: LineIndex::from_source_text(source),
            read: read.collect(),
        }
    }

    /// What `expr`, a dotted name, names, and whether that is known; where it is not, it is as it is written.
    fn origin(&self, expr: &Expr) -> (String, bool) {
        let Some(parts) = dotted_parts(expr) else {
            return (String::new(), true);
        };
        let start = first_name_start(expr);
        let line = self.index.line_index(start);
        let col = (start - self.index.line_start(line, self.source)).to_usize();
        let spelled = parts.join(".");
        let read = self.read.get(&(line.get(), col, parts));
        let (name, known) = read.cloned().unwrap_or((Some(spelled), false));
        let name = name.unwrap_or_default();
        (
            name.strip_prefix("builtins.").unwrap_or(&name).to_owned(),
            known,
        )
    }

    fn is(&self, expr: &Expr, names: &[&str]) -> bool {
        let (name, known) = self.origin(expr);
        known && names.contains(&name.as_str())
    }

    /// Whether `call` is of one of the functions `names`, by what its name is, or of one taken straight from
    /// `__import__('its module')`.
    fn is_call_of(&self, call: &ExprCall, names: &[&str]) -> bool {
        if self.is(&call.func, names) {
            return true;
        }
        let Expr::Attribute(ExprAttribute { value, attr, .. }) = &*call.func else {
            return false;
        };
        let Expr::Call(taken) = &**value else {
            return false;
        };
        match (
            &*taken.arguments.args,
            self.is(&taken.func, &["__import__"]),
        ) {
            ([Expr::StringLiteral(module)], true) => {
                names.contains(&format!("{}.{attr}", module.value.to_str()).as_str())
            }
            _ => false,
        }
    }
}

/// Whether `expr` is the name `name`.
fn is_name(expr: &Expr, name: &str) -> bool {
    matches!(expr, Expr::Name(expr) if expr.id == name)
}

struct Walk<'a> {
    names: Names<'a>,
    how: PathUse,
}

impl Walk<'_> {
    /// `__path__ = extend_path(__path__, __name__)`, and nothing else on either side.
    fn extends(&mut self, assign: &StmtAssign) {
        let ([target], Expr::Call(call)) = (&*assign.targets, &*assign.value) else {
            return;
        };
        let arguments = &call.arguments;
        let [path, name] = &*arguments.args else {
            return;
        };
        if is_name(target, PATH)
            && is_name(path, PATH)
            && is_name(name, "__name__")
            && arguments.keywords.is_empty()
            && self.names.is_call_of(call, &["pkgutil.extend_path"])
        {
            self.how = PathUse::Adds;
        }
    }

    /// `declare_namespace(__name__)`, and nothing else.
    fn declares(&mut self, call: &ExprCall) {
        let arguments = &call.arguments;
        let is_own_name = matches!(&*arguments.args, [name] if is_name(name, "__name__"));
        if is_own_name
            && arguments.keywords.is_empty()
            && self
                .names
                .is_call_of(call, &["pkg_resources.declare_namespace"])
        {
            self.how = PathUse::Adds;
        }
    }
}

impl<'a> Visitor<'a> for Walk<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::Assign(assign) = stmt {
            self.extends(assign);
        }
        visitor::walk_stmt(self, stmt);
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if let Expr::Call(call) = expr {
            self.declares(call);
        }
        visitor::walk_expr(self, expr);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LATEST: PyVersion = PyVersion::Py315;

    #[test]
    fn the_two_namespace_forms_add_to_the_path() {
        for source in [
            "from pkgutil import extend_path\n__path__ = extend_path(__path__, __name__)",
            "import pkgutil\n__path__ = pkgutil.extend_path(__path__, __name__)",
            "__path__ = __import__('pkgutil').extend_path(__path__, __name__)",
            "__import__('pkg_resources').declare_namespace(__name__)",
            "import pkg_resources\npkg_resources.declare_namespace(__name__)",
            "try:\n    __import__('pkg_resources').declare_namespace(__name__)\nexcept ImportError:\n    pass",
        ] {
            assert_eq!(read(source, LATEST), PathUse::Adds, "{source}");
        }
    }

    /// The source as written: what else a package does with its path, or may do without naming it, is not followed.
    #[test]
    fn nothing_else_a_package_does_with_its_path_is_followed() {
        for source in [
            "",
            "'''What __path__ holds.'''\n# __path__ = []\n",
            "for each in __path__: print(each)",
            "__path__.append('x')",
            "__path__.extend(['x'])",
            "__path__ += ['x']",
            "__path__ = []",
            "__path__.insert(0, 'x')",
            "del __path__",
            "__path__ = extend_path(__path__, __name__)",
            "from pkgutil import extend_path\n__path__ = extend_path([], __name__)",
            "from pkgutil import extend_path\nother = extend_path(__path__, __name__)",
            "from pkgutil import extend_path\n__path__ = extend_path(__path__, __name__, more=1)",
            "import pkg_resources\npkg_resources.declare_namespace(__name__, more=1)",
            "from pkgutil import extend_path\n__path__ = ['x'] + extend_path(__path__, __name__)",
            "from x import declare_namespace\ndeclare_namespace(__name__)",
            "import pkg_resources\npkg_resources.declare_namespace('other')",
            "import sys\nsys.modules[__name__].__path__ = []",
            "setattr(this, '__path__', [])",
            "globals()['__path__'] = []",
            "globals().update(names)",
            "exec(text)",
            "__spec__.submodule_search_locations.clear()",
            "from x import *",
        ] {
            assert_eq!(read(source, LATEST), PathUse::Reads, "{source}");
        }
    }

    #[test]
    fn a_source_that_does_not_parse_is_not_read() {
        assert_eq!(read("__path__ = (", LATEST), PathUse::NotRead);
    }
}

//! What a name in a call or a reference resolves to (plan 0686, task 19; spike 0693): how CPython's
//! compiled code looks it up, the scope whose binding that lookup reads, and what that binding is.
//! One owner for the policy: the scope tree is `scopes.rs`'s, the facts' fields are made here.

use std::collections::{BTreeMap, BTreeSet};

use ruff_text_size::TextSize;
use serde::Serialize;

use super::{Assigned, Block, Imported, Node, Occurrence, Resolved, shown};

/// How CPython's compiled code looks a name up, by its instruction (spike 0693).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Lookup {
    /// `LOAD_FAST`: a local of the code (a function's, or a comprehension's own).
    Fast,
    /// `LOAD_DEREF` of a cell the code owns.
    Cell,
    /// `LOAD_DEREF` of a closure over a function around it.
    Free,
    /// `LOAD_GLOBAL`: the module's names, then the builtins.
    Global,
    /// `LOAD_NAME`: the module's or the class's names, then the module's, then the builtins.
    Name,
    /// `LOAD_FROM_DICT_OR_GLOBALS`: the class's names, then the module's.
    ClassOrGlobal,
    /// `LOAD_FROM_DICT_OR_DEREF`: the class's names, then a closure.
    ClassOrFree,
}

impl Lookup {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Lookup::Fast => "fast",
            Lookup::Cell => "cell",
            Lookup::Free => "free",
            Lookup::Global => "global",
            Lookup::Name => "name",
            Lookup::ClassOrGlobal => "class_or_global",
            Lookup::ClassOrFree => "class_or_free",
        }
    }
}

/// What a name in a call or a reference resolves to (plan 0686, task 19), through the scopes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Origin {
    /// Imported, from this dotted name.
    Import(String),
    /// Bound by no scope of the module: a builtin, or a name that is not defined.
    Unbound,
    /// Bound otherwise than by an import: assigned, a parameter, a definition.
    Local,
    /// Not resolved, for this reason: `star-import`, `relative-import`, `imported-twice`.
    Declined(Declined),
}

/// What binds a name where it is read, as the scopes say it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Binder {
    /// It is no dotted name.
    #[default]
    NoName,
    /// An import: one the scopes resolve, a relative one, or one written twice.
    Import,
    /// An assignment, a parameter, a definition.
    Local,
    /// No scope: a builtin, or a name that nothing defines.
    Unbound,
    /// No scope, and the module has a `*` import that may.
    StarImport,
}

/// Why a name is not resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Declined {
    /// No scope binds it, and the module has a `*` import.
    StarImport,
    /// Relative, resolved to a file by task 24.
    RelativeImport,
    /// From different places.
    ImportedTwice,
}

impl Declined {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Declined::StarImport => "star-import",
            Declined::RelativeImport => "relative-import",
            Declined::ImportedTwice => "imported-twice",
        }
    }
}

/// A name where it is written: the path of the scope it is in (`top/outer/inner`), how CPython
/// looks it up (`None` where the compiler never evaluates it), what it resolves to, and where the
/// imports that bind it are written.
#[derive(Debug)]
pub(crate) struct Place {
    pub scope: String,
    pub lookup: Option<Lookup>,
    pub origin: Origin,
    pub imports: Vec<TextSize>,
    /// What the assignments of the scope whose binding it reads give it.
    pub assigned: BTreeSet<Assigned>,
    /// Where the definitions are written that a class's body or a function around it gives it.
    pub defs: Vec<TextSize>,
    /// Whether its class's body has bound it by then ([`Own::in_its_class`]).
    pub in_its_class: bool,
}

/// What a class's body or a function gives a name that is read in it, where that is a class, a function or the class's own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Own {
    /// The `class` and the `def` statements of that body whose name it may be, each by its index in the module's definitions:
    /// of a class's body, where names are read as the statements run, those that have ended by then.
    #[serde(rename = "own_defs", skip_serializing_if = "Vec::is_empty")]
    pub defs: Vec<usize>,
    /// Whether it is the class's own for certain: a statement directly in its body has bound it by then, so nothing that the
    /// module or a function around calls by the name is read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub in_its_class: bool,
    /// Where those definitions are written, until their indices are known.
    #[serde(skip)]
    pub(crate) def_at: Vec<TextSize>,
}

/// Where a call or a reference is, and what its dotted name names (plan 0686, task 19): its
/// first name resolved, by how CPython's compiled code looks it up, to what binds it (spike 0693).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resolution {
    /// The path of the scope it is in: `top`, `top/outer/inner`.
    pub scope: String,
    /// How CPython's compiled code looks its first name up: `fast`, `cell`, `free`, `global`,
    /// `name`, `class_or_global`, `class_or_free`; `None` where the compiler never evaluates it
    /// (an annotation in a function's body, or under `from __future__ import annotations`), or
    /// when it is no dotted name.
    pub lookup: Option<&'static str>,
    /// What binds the first name: `import`, `local`, or `none` (no scope binds it: a builtin, a
    /// name not defined, or one a `*` import may give); `None` when it is no dotted name.
    pub bound: Option<&'static str>,
    /// What it names: the import's origin and the rest of the dotted name (`os.environ` for
    /// `env` after `from os import environ as env`), when an import binds the name it reads,
    /// whatever else binds it too; the name as written when no scope binds it; `None` for a local
    /// alone (an assignment, a parameter), or when it is no dotted name.
    pub qualified: Option<String>,
    /// Why it is not resolved: `star-import` (no scope binds it and the module has a `*` import),
    /// `relative-import` (resolved to a file by task 24), or `imported-twice` (from different
    /// places).
    pub declined: Option<&'static str>,
    /// What binds it, as `bound` and `declined` write it, for the walk of names to match exhaustively.
    #[serde(skip)]
    pub(crate) binder: Binder,
    /// Whether it is looked up as a function's own (`fast`, `cell`, `free`, `class_or_free`).
    #[serde(skip)]
    pub(crate) in_a_function: bool,
    /// The imports that bind it, by their index in the module's imports (a relative one's, and
    /// each of a name imported twice, among them).
    pub imports: Vec<usize>,
    /// The names that assignments give it in the scope whose binding it reads (`get = os.getenv`), each by its index in
    /// the module's references.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aliases: Vec<usize>,
    /// Whether an assignment there gives it what no name says: what a call gives, an item, one of a `for`'s.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub opaque: bool,
    /// Whether something there gives it a value that no one name says: what `opaque` is, a tuple, a parameter's. A definition,
    /// an import and another name say what it is, and a literal is nothing that others name.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub value: bool,
    /// Where those imports' and those aliases' names are written, until their indices are known.
    #[serde(skip)]
    pub(crate) import_at: Vec<TextSize>,
    #[serde(skip)]
    pub(crate) alias_at: Vec<TextSize>,
    /// The calls of a dotted name whose value assignments give it there (`k = importlib.import_module("m")`, `k = f()`), each
    /// by its index in the module's calls: the name is the module of each that is a function which imports a module by name,
    /// with the name written out (bug 1009).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held: Vec<usize>,
    /// Whether nothing else there gives it what no name says: no item, no `for`'s, no tuple, no parameter's value.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub held_alone: bool,
    #[serde(skip)]
    pub(crate) held_at: Vec<TextSize>,
    /// Whether the call written there is the one that something is taken of in its own expression: of the calls that start
    /// at that place (`__import__("os").system("ls")` and its `__import__("os")`), the one within, which is the last.
    #[serde(skip)]
    pub(crate) held_within: bool,
    /// What the class's body or the function it is read in gives it; `None` for most names, which are the module's, a builtin's
    /// or a value.
    #[serde(flatten)]
    pub own: Option<Box<Own>>,
}

impl Resolution {
    /// Whether it is its class's own for certain ([`Own::in_its_class`]).
    pub(crate) fn in_its_class(&self) -> bool {
        self.own.as_ref().is_some_and(|own| own.in_its_class)
    }
}

/// The resolution of a call or a reference whose first name is at `at` (`parts`: its dotted
/// name's names, `None` when it is none).
#[expect(
    clippy::expect_used,
    reason = "the scope walk places every name the facts walk meets: both walk the whole module"
)]
pub(crate) fn resolution(
    bindings: &Bindings,
    at: TextSize,
    parts: Option<&[String]>,
) -> Resolution {
    let Some(parts) = parts else {
        return Resolution {
            scope: String::new(),
            lookup: None,
            bound: None,
            qualified: None,
            declined: None,
            binder: Binder::NoName,
            in_a_function: false,
            imports: Vec::new(),
            aliases: Vec::new(),
            opaque: false,
            value: false,
            import_at: Vec::new(),
            alias_at: Vec::new(),
            held: Vec::new(),
            held_alone: false,
            held_at: Vec::new(),
            held_within: false,
            own: None,
        };
    };
    let place = bindings
        .names
        .get(&at)
        .expect("every name of a dotted name is placed");
    let joined = |first: &str| {
        std::iter::once(first)
            .chain(parts.iter().skip(1).map(String::as_str))
            .collect::<Vec<_>>()
            .join(".")
    };
    let (bound, qualified, declined) = match &place.origin {
        Origin::Import(from) => ("import", Some(joined(from)), None),
        Origin::Unbound => ("none", Some(parts.join(".")), None),
        Origin::Local => ("local", None, None),
        Origin::Declined(Declined::StarImport) => ("none", None, Some("star-import")),
        Origin::Declined(reason @ (Declined::RelativeImport | Declined::ImportedTwice)) => {
            ("import", None, Some(reason.as_str()))
        }
    };
    // What binds it and how it is looked up, said by one exhaustive match each, so that the walk of names is told of a new
    // kind by the compiler (the architect's re-check of task 93, N1).
    let binder = match &place.origin {
        Origin::Import(_)
        | Origin::Declined(Declined::RelativeImport | Declined::ImportedTwice) => Binder::Import,
        Origin::Unbound => Binder::Unbound,
        Origin::Local => Binder::Local,
        Origin::Declined(Declined::StarImport) => Binder::StarImport,
    };
    let in_a_function = match place.lookup {
        Some(Lookup::Fast | Lookup::Cell | Lookup::Free | Lookup::ClassOrFree) => true,
        Some(Lookup::Global | Lookup::Name | Lookup::ClassOrGlobal) | None => false,
    };
    Resolution {
        scope: place.scope.clone(),
        lookup: place.lookup.map(Lookup::as_str),
        bound: Some(bound),
        qualified,
        declined,
        binder,
        in_a_function,
        imports: Vec::new(),
        aliases: Vec::new(),
        opaque: place.assigned.contains(&Assigned::Other) || is_held(&place.assigned),
        value: place.assigned.contains(&Assigned::Other)
            || place.assigned.contains(&Assigned::Value)
            || is_held(&place.assigned),
        held: Vec::new(),
        held_alone: is_held(&place.assigned) && held_alone(&place.assigned),
        held_at: held_of(&place.assigned),
        held_within: false,
        own: (place.in_its_class || !place.defs.is_empty()).then(|| {
            Box::new(Own {
                defs: Vec::new(),
                in_its_class: place.in_its_class,
                def_at: place.defs.clone(),
            })
        }),
        import_at: place.imports.clone(),
        alias_at: place
            .assigned
            .iter()
            .filter_map(|given| match given {
                Assigned::Name(at) => Some(*at),
                Assigned::Other
                | Assigned::Value
                | Assigned::Held(_)
                | Assigned::Definition { .. } => None,
            })
            .collect(),
    }
}

/// Whether an assignment gives what no name says: what a call gives, an item, one of a `for`'s.
fn is_opaque(given: &Assigned) -> bool {
    matches!(given, Assigned::Other | Assigned::Held(_))
}

/// Whether one of them is what a call that may import a module by name gives, which no name says either.
fn is_held(assigned: &BTreeSet<Assigned>) -> bool {
    assigned
        .iter()
        .any(|given| matches!(given, Assigned::Held(_)))
}

/// Whether nothing but calls of a dotted name gives a name what no name says.
fn held_alone(assigned: &BTreeSet<Assigned>) -> bool {
    let other = |given: &Assigned| matches!(given, Assigned::Other | Assigned::Value);
    !assigned.iter().any(other)
}

/// The calls of a dotted name whose value a name is given.
fn held_of(assigned: &BTreeSet<Assigned>) -> Vec<TextSize> {
    let held = assigned.iter().filter_map(|given| match given {
        Assigned::Held(at) => Some(*at),
        _ => None,
    });
    held.collect()
}

/// Where calls and names are, by offset.
#[derive(Debug, Default)]
pub(crate) struct Bindings {
    pub names: BTreeMap<TextSize, Place>,
    pub calls: BTreeMap<TextSize, String>,
    /// What assignments give each name of the module, in its own code or in a function that declares the name global.
    pub of_the_module: Vec<(String, BTreeSet<Assigned>)>,
    /// Each import that binds a name of the module, in its own code or in a function or a class that declares the name
    /// global, with where the name is written.
    pub module_imports: Vec<(String, TextSize)>,
}

impl Bindings {
    /// The names that assignments give a module's own, each with where that is written.
    pub(crate) fn module_aliases(&self) -> impl Iterator<Item = (&str, TextSize)> {
        self.of_the_module.iter().flat_map(|(name, given)| {
            given.iter().filter_map(move |given| match given {
                Assigned::Name(at) => Some((name.as_str(), *at)),
                Assigned::Other
                | Assigned::Value
                | Assigned::Held(_)
                | Assigned::Definition { .. } => None,
            })
        })
    }

    /// The module's own names that are given what a call of a dotted name gives, each with where the call is written.
    pub(crate) fn module_held(&self) -> impl Iterator<Item = (&str, TextSize)> {
        self.of_the_module.iter().flat_map(|(name, given)| {
            let held = held_of(given).into_iter();
            held.map(move |at| (name.as_str(), at))
        })
    }

    /// The module's own names that an assignment gives a value no one name says, each once and in order.
    pub(crate) fn module_values(&self) -> BTreeSet<&str> {
        let valued = |given: &Assigned| is_opaque(given) || *given == Assigned::Value;
        let each = self.of_the_module.iter();
        each.filter(|(_, given)| given.iter().any(valued))
            .map(|(name, _)| name.as_str())
            .collect()
    }
}

pub(super) struct Resolver<'w> {
    /// The imports that bind a module's name from a function that declares it global.
    pub(super) global_imports: &'w BTreeMap<String, Vec<Imported>>,
    /// What assignments there give it.
    pub(super) global_assigned: &'w BTreeMap<String, BTreeSet<Assigned>>,
}

impl Resolver<'_> {
    /// Places each name and each call of `node` and of the scopes in it, `chain` being the scopes
    /// around `node`.
    pub(super) fn place_all<'n>(
        &self,
        node: &'n Node,
        chain: &mut Vec<&'n Node>,
        bindings: &mut Bindings,
    ) {
        chain.push(node);
        let path = chain
            .iter()
            .filter(|scope| shown(scope))
            .map(|scope| scope.name.as_str())
            .collect::<Vec<_>>()
            .join("/");
        for occurrence in &node.names {
            let (lookup, binder, fallback) = self.lookup(occurrence, chain);
            let (origin, imports) = self.bound_by(&occurrence.name, binder, fallback, chain);
            // A class's name is the class's once it binds it, and until then the one around it.
            let read = [binder, fallback].into_iter().flatten();
            let assigned = read.flat_map(|at| self.given_in(&occurrence.name, at, chain));
            let assigned: BTreeSet<Assigned> = assigned.collect();
            bindings.names.insert(
                occurrence.at,
                Place {
                    scope: path.clone(),
                    lookup,
                    origin,
                    imports,
                    defs: defined_in([binder, fallback], occurrence, chain),
                    in_its_class: binder
                        .is_some_and(|binder| is_settled(at(chain, binder), occurrence)),
                    assigned,
                },
            );
        }
        for at in &node.calls {
            bindings.calls.insert(*at, path.clone());
        }
        for child in &node.children {
            self.place_all(child, chain, bindings);
        }
        chain.pop();
    }

    /// How CPython looks up `occurrence`, written in the last scope of `chain`; the index in
    /// `chain` of the scope whose binding it reads (0, the module, when none does; `None` for a
    /// cell of the compiler's own); and for a class's names, the scope it falls back to when the
    /// class has not bound it yet.
    fn lookup(
        &self,
        occurrence: &Occurrence,
        chain: &[&Node],
    ) -> (Option<Lookup>, Option<usize>, Option<usize>) {
        let name = occurrence.name.as_str();
        if !occurrence.evaluated {
            // Never compiled: resolved by the table of the scope it is written in.
            let visible = chain.iter().rposition(|scope| shown(scope)).unwrap_or(0);
            let binder = match at(chain, visible).resolved.get(name) {
                Some(Resolved::Local | Resolved::Cell) => Some(visible),
                Some(Resolved::Free) => free_binder(name, chain, visible),
                _ => Some(0),
            };
            return (None, binder, None);
        }
        // The code it is compiled in: the nearest scope that is not an inlined comprehension.
        let unit_at = chain.iter().rposition(|scope| !scope.inlined).unwrap_or(0);
        let unit = at(chain, unit_at);
        let comprehensions = chain.get(unit_at + 1..).unwrap_or_default();
        let in_inlined = !comprehensions.is_empty();
        // The compiler compiles an inlined comprehension with its own scope for a name where the
        // two differ (`TweakInlinedComprehensionScopes`), and a name it binds as a hidden fast
        // local of a module or a class.
        let mut scope = unit.resolved.get(name).copied();
        let mut fast_hidden = false;
        let mut owner = unit_at;
        let with_name = comprehensions
            .iter()
            .enumerate()
            .filter_map(|(step, comprehension)| {
                Some((step, comprehension, *comprehension.resolved.get(name)?))
            });
        for (step, comprehension, inner) in with_name {
            let in_class_block = step == 0 && unit.block == Block::Class;
            let differs = Some(inner) != scope
                && inner != Resolved::Free
                && !(inner == Resolved::Cell && scope == Some(Resolved::Free));
            if differs || in_class_block {
                scope = Some(inner);
            }
            let used = comprehension.uses.get(name).copied().unwrap_or_default();
            if used.assigned && !used.nonlocal {
                owner = unit_at + 1 + step;
                fast_hidden |= !unit.function_like();
            } else if in_class_block {
                fast_hidden = true;
            }
        }
        let by_name = || {
            if unit.block == Block::Class && in_inlined {
                Lookup::Global
            } else {
                Lookup::Name
            }
        };
        let lookup = match scope {
            Some(Resolved::Free | Resolved::Cell)
                if (unit.block == Block::Class && !in_inlined) || unit.can_see_class =>
            {
                Lookup::ClassOrFree
            }
            Some(Resolved::Cell) => Lookup::Cell,
            Some(Resolved::Free) => Lookup::Free,
            Some(Resolved::Local) if unit.function_like() || fast_hidden => Lookup::Fast,
            Some(Resolved::GlobalImplicit) if unit.function_like() && unit.can_see_class => {
                Lookup::ClassOrGlobal
            }
            Some(Resolved::GlobalImplicit) if unit.function_like() => Lookup::Global,
            Some(Resolved::GlobalExplicit) => Lookup::Global,
            _ => by_name(),
        };
        let class_at = || {
            if unit.block == Block::Class {
                Some(unit_at)
            } else {
                chain.iter().rposition(|scope| scope.block == Block::Class)
            }
        };
        let binds = |index: usize| {
            at(chain, index)
                .uses
                .get(name)
                .is_some_and(|used| used.binds())
        };
        let class = class_at().filter(|class| binds(*class));
        let (binder, fallback) = match lookup {
            Lookup::Fast | Lookup::Cell => (Some(owner), None),
            Lookup::Free => (free_binder(name, chain, unit_at), None),
            Lookup::Global => (Some(0), None),
            Lookup::Name if binds(unit_at) => (Some(unit_at), Some(0)),
            Lookup::Name => (Some(0), None),
            Lookup::ClassOrGlobal => class.map_or((Some(0), None), |class| (Some(class), Some(0))),
            Lookup::ClassOrFree => {
                let free = free_binder(name, chain, unit_at);
                class.map_or((free, None), |class| (Some(class), free))
            }
        };
        // Once the class has bound it, nothing around the class is read.
        let is_the_classes = binder.is_some_and(|binder| is_settled(at(chain, binder), occurrence));
        (Some(lookup), binder, fallback.filter(|_| !is_the_classes))
    }

    /// What `name` is, and where the imports that bind it are written: the scope at `binder` in
    /// `chain` being the one whose binding it reads, and the one at `fallback` the one a class's
    /// name is read from until the class binds it.
    fn bound_by(
        &self,
        name: &str,
        binder: Option<usize>,
        fallback: Option<usize>,
        chain: &[&Node],
    ) -> (Origin, Vec<TextSize>) {
        let Some(binder) = binder else {
            return (Origin::Local, Vec::new());
        };
        let answer = self.bound_in(name, binder, chain);
        // A class's name bound otherwise than by an import is read from the scope it falls back
        // to until the class binds it: whatever that scope's answer is but a local, it is read
        // (spike 0693, decision 3).
        match (answer, fallback) {
            ((Origin::Local, _), Some(fallback)) => match self.bound_in(name, fallback, chain) {
                (Origin::Local, _) => (Origin::Local, Vec::new()),
                fallen => fallen,
            },
            (answer, _) => answer,
        }
    }

    /// What the assignments of the scope at `index` in `chain` give `name`.
    fn given_in(&self, name: &str, index: usize, chain: &[&Node]) -> Vec<Assigned> {
        let scope = at(chain, index);
        let own = scope.assigned.get(name).into_iter().flatten();
        let parameter = scope.uses.get(name).is_some_and(|used| used.parameter);
        let by_functions = (index == 0)
            .then(|| self.global_assigned.get(name))
            .flatten();
        own.chain(by_functions.into_iter().flatten())
            .copied()
            .chain(parameter.then_some(Assigned::Value))
            .collect()
    }

    /// What `name` is as the scope at `index` in `chain` binds it.
    fn bound_in(&self, name: &str, index: usize, chain: &[&Node]) -> (Origin, Vec<TextSize>) {
        let module = at(chain, 0);
        let node = at(chain, index);
        let mut imported: Vec<&Imported> = node.imports.get(name).into_iter().flatten().collect();
        if index == 0 {
            imported.extend(self.global_imports.get(name).into_iter().flatten());
        }
        let places: Vec<TextSize> = imported.iter().map(|(_, place)| *place).collect();
        let origins: BTreeSet<&Option<String>> =
            imported.iter().map(|(origin, _)| origin).collect();
        // A name an import binds is read as the import, whatever else binds it (spike 0693).
        let origin = match origins.into_iter().collect::<Vec<_>>().as_slice() {
            [Some(origin)] => Origin::Import(origin.clone()),
            [] if node.uses.get(name).is_some_and(|used| used.binds()) => Origin::Local,
            [] if module.star => Origin::Declined(Declined::StarImport),
            [] => Origin::Unbound,
            origins if origins.iter().any(|origin| origin.is_none()) => {
                Origin::Declined(Declined::RelativeImport)
            }
            _ => Origin::Declined(Declined::ImportedTwice),
        };
        (origin, places)
    }
}

/// Where the classes and the functions are written that the scopes at `read` in `chain` define by the name of `occurrence`, but
/// for the module's: in a class's body, those that have ended where it is written.
fn defined_in(read: [Option<usize>; 2], occurrence: &Occurrence, chain: &[&Node]) -> Vec<TextSize> {
    let scopes = read.into_iter().flatten().filter(|index| *index != 0);
    let given = scopes.flat_map(|index| {
        let scope = at(chain, index);
        let in_a_class = scope.block == Block::Class;
        let given = scope.assigned.get(&occurrence.name).into_iter().flatten();
        given.filter_map(move |given| match given {
            Assigned::Definition { at, end } if !in_a_class || *end <= occurrence.at => Some(*at),
            _ => None,
        })
    });
    given.collect()
}

/// Whether `scope`, a class's body, has bound the name of `occurrence` where that is written, and no statement has unbound it
/// since: a name of its own, and none that it declares `global` or `nonlocal`.
fn is_settled(scope: &Node, occurrence: &Occurrence) -> bool {
    let bound = scope.settled.get(&occurrence.name);
    let used = scope.uses.get(&occurrence.name);
    let is_another = used.is_some_and(|used| used.nonlocal || used.declared_global);
    let unbound = scope.unbound.get(&occurrence.name);
    let is_unbound = unbound.is_some_and(|start| *start <= occurrence.at);
    !is_another && !is_unbound && bound.is_some_and(|end| *end <= occurrence.at)
}

/// The scope of `chain` at `index`, the module when there is none.
#[expect(
    clippy::expect_used,
    reason = "a chain always holds the module: `place_all` pushes it first"
)]
fn at<'n>(chain: &[&'n Node], index: usize) -> &'n Node {
    chain
        .get(index)
        .or(chain.first())
        .copied()
        .expect("a scope chain holds its module")
}

/// The index in `chain` of the nearest scope around the one at `from` that binds `name` for a
/// closure: a class's names are not seen. A type parameter's scope is among them; `None` for a
/// cell of the compiler's own (`__class__`).
fn free_binder(name: &str, chain: &[&Node], from: usize) -> Option<usize> {
    chain
        .get(..from)
        .unwrap_or_default()
        .iter()
        .rposition(|scope| {
            scope.block != Block::Class
                && matches!(
                    scope.resolved.get(name),
                    Some(Resolved::Local | Resolved::Cell)
                )
        })
}

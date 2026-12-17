//! What a name in a call or a reference resolves to (plan 0686, task 19; spike 0693): how CPython's
//! compiled code looks it up, the scope whose binding that lookup reads, and what that binding is.
//! One owner for the policy: the scope tree is `scopes.rs`'s, the facts' fields are made here.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ruff_text_size::TextSize;
use serde::{Serialize, Serializer};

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
    Declined(&'static str),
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
    /// What the scope whose binding it reads gives it, where that is anything: one that is given much is shared by every read.
    pub given: Option<Arc<Given>>,
}

/// How many things a name is given before its reads share them.
const MUCH: usize = 8;

/// What names are given that many of their reads may ask for, each by the scopes it is read from.
type Shared<'n> = BTreeMap<(&'n str, [Option<usize>; 2]), Option<Arc<Given>>>;

/// What a scope gives one of its names, and the tuples of it.
#[derive(Debug, Default)]
pub(crate) struct Given {
    pub(super) assigned: BTreeSet<Assigned>,
    tuples: Option<Arc<TuplesAt>>,
}

impl Given {
    fn of(assigned: BTreeSet<Assigned>) -> Given {
        let tuples = TuplesAt::of(&assigned);
        let tuples = (!tuples.is_empty()).then(|| Arc::new(tuples));
        Given { assigned, tuples }
    }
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
    /// What tuples there give it, shared by every read of it.
    #[serde(flatten, serialize_with = "shared")]
    pub tuples: Option<Arc<Tuples>>,
    /// Whether something there gives it a value that nothing says: what `opaque` is, but for a sum that is read, a
    /// parameter's, what a list or another display holds, or what binds it and is none of the forms that are read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub value: bool,
    /// Whether it is given, beside what is said of it here, what says itself what it is: a definition, a literal.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub plain: bool,
    /// Where those imports' and those aliases' names are written, until their indices are known.
    #[serde(skip)]
    pub(crate) import_at: Vec<TextSize>,
    #[serde(skip)]
    pub(crate) alias_at: Vec<TextSize>,
    #[serde(skip)]
    pub(crate) tuples_at: Option<Arc<TuplesAt>>,
}

fn shared<S: Serializer>(tuples: &Option<Arc<Tuples>>, serializer: S) -> Result<S::Ok, S::Error> {
    let none = Tuples::default();
    tuples.as_deref().unwrap_or(&none).serialize(serializer)
}

/// The tuples that a name is given, each by what it holds in order: the index of each name in the module's references, a
/// name of a tuple in its turn perhaps; `None` for what is no name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Tuples {
    /// Those that it is assigned, in order: more than one where which it has is not known.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tuples: Vec<Vec<Option<usize>>>,
    /// Those that are added to it (`+=`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<Vec<Option<usize>>>,
}

/// [`Tuples`] by where each name is written, until their indices are known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TuplesAt {
    tuples: Vec<Vec<Option<TextSize>>>,
    added: Vec<Vec<Option<TextSize>>>,
}

impl TuplesAt {
    fn of(assigned: &BTreeSet<Assigned>) -> TuplesAt {
        let mut held: BTreeMap<TextSize, Vec<Option<TextSize>>> = BTreeMap::new();
        for given in assigned {
            if let Assigned::Holds { tuple, at, .. } = given {
                held.entry(*tuple).or_default().push(*at);
            }
        }
        let mut tuples = TuplesAt::default();
        for given in assigned {
            if let Assigned::Tuple { tuple, added } = given {
                let all = if *added {
                    &mut tuples.added
                } else {
                    &mut tuples.tuples
                };
                all.push(held.remove(tuple).unwrap_or_default());
            }
        }
        tuples
    }

    pub(crate) fn by_index(&self, index: impl Fn(&TextSize) -> Option<usize>) -> Tuples {
        let of = |tuples: &Vec<Vec<Option<TextSize>>>| {
            let each = tuples.iter();
            let held = |held: &Vec<Option<TextSize>>| {
                let each = held.iter();
                each.map(|at| at.as_ref().and_then(&index)).collect()
            };
            each.map(held).collect()
        };
        Tuples {
            tuples: of(&self.tuples),
            added: of(&self.added),
        }
    }

    fn is_empty(&self) -> bool {
        self.tuples.is_empty() && self.added.is_empty()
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
            imports: Vec::new(),
            aliases: Vec::new(),
            opaque: false,
            tuples: None,
            value: false,
            plain: false,
            import_at: Vec::new(),
            alias_at: Vec::new(),
            tuples_at: None,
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
        Origin::Declined(reason @ "star-import") => ("none", None, Some(*reason)),
        Origin::Declined(reason) => ("import", None, Some(*reason)),
    };
    let assigned = || place.given.iter().flat_map(|given| &given.assigned);
    let is_given = |each: Assigned| assigned().any(|given| *given == each);
    Resolution {
        scope: place.scope.clone(),
        lookup: place.lookup.map(Lookup::as_str),
        bound: Some(bound),
        qualified,
        declined,
        imports: Vec::new(),
        aliases: Vec::new(),
        opaque: is_given(Assigned::Other) || is_given(Assigned::Sum),
        tuples: None,
        tuples_at: place.given.as_ref().and_then(|given| given.tuples.clone()),
        value: is_given(Assigned::Other) || is_given(Assigned::Value),
        plain: is_given(Assigned::Plain),
        import_at: place.imports.clone(),
        alias_at: assigned()
            .filter_map(|given| match given {
                Assigned::Name(at) => Some(*at),
                _ => None,
            })
            .collect(),
    }
}

/// Where calls and names are, by offset.
#[derive(Debug, Default)]
pub(crate) struct Bindings {
    pub names: BTreeMap<TextSize, Place>,
    pub calls: BTreeMap<TextSize, String>,
    /// What each name of the module is given, in its own code or in a function that declares the name global.
    pub of_the_module: BTreeMap<String, BTreeSet<Assigned>>,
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
                _ => None,
            })
        })
    }

    /// The module's own names that tuples give what they hold, in order: a name that functions give some too, once.
    pub(crate) fn module_tuples(&self) -> BTreeMap<&str, TuplesAt> {
        let each = self.of_the_module.iter();
        let held = each.map(|(name, given)| (name.as_str(), TuplesAt::of(given)));
        held.filter(|(_, held)| !held.is_empty()).collect()
    }

    /// The module's own names that an assignment gives a value no one name says, each once and in order.
    pub(crate) fn module_values(&self) -> BTreeSet<&str> {
        let valued = |given: &Assigned| matches!(given, Assigned::Other | Assigned::Value);
        let each = self.of_the_module.iter();
        each.filter(|(_, given)| given.iter().any(valued))
            .map(|(name, _)| name.as_str())
            .collect()
    }

    /// The module's own names that are given a definition or a literal, and something else too, each once and in order.
    pub(crate) fn module_plain(&self) -> BTreeSet<&str> {
        let is_imported = |name: &String| self.module_imports.iter().any(|(of, _)| of == name);
        let each = self.of_the_module.iter();
        each.filter(|(name, given)| {
            given.contains(&Assigned::Plain) && (given.len() > 1 || is_imported(name))
        })
        .map(|(name, _)| name.as_str())
        .collect()
    }
}

/// What each name of `module` is given, by its own code and by the functions that declare it global. One that is bound by
/// what is none of the forms read here has a value that nothing says.
pub(super) fn of_the_module(
    module: &Node,
    by_functions: &BTreeMap<String, BTreeSet<Assigned>>,
    imports: &BTreeMap<String, Vec<Imported>>,
) -> BTreeMap<String, BTreeSet<Assigned>> {
    let mut all = module.assigned.clone();
    for (name, given) in by_functions {
        all.entry(name.clone()).or_default().extend(given);
    }
    for (name, _) in module.uses.iter().filter(|(_, used)| used.assigned) {
        if !module.imports.contains_key(name) && !imports.contains_key(name) {
            let given = all.entry(name.clone()).or_default();
            if given.is_empty() {
                given.insert(Assigned::Value);
            }
        }
    }
    all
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
        let mut known = Shared::new();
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
            let read = [binder, fallback];
            let given = self.given_in(
                &occurrence.name,
                read,
                chain,
                !imports.is_empty(),
                &mut known,
            );
            bindings.names.insert(
                occurrence.at,
                Place {
                    scope: path.clone(),
                    lookup,
                    origin,
                    imports,
                    given,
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
        (Some(lookup), binder, fallback)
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

    /// What the scopes at `read` in `chain`, whose binding a read of `name` has, give it; the same for each read of it there,
    /// and shared by them where it is much. `imported`: whether an import gives it too.
    fn given_in<'n>(
        &self,
        name: &'n str,
        read: [Option<usize>; 2],
        chain: &[&Node],
        imported: bool,
        known: &mut Shared<'n>,
    ) -> Option<Arc<Given>> {
        if let Some(given) = known.get(&(name, read)) {
            return given.clone();
        }
        let (mut assigned, mut is_plain) = (BTreeSet::new(), false);
        for index in read.into_iter().flatten() {
            let scope = at(chain, index);
            let own = scope.assigned.get(name);
            let by_functions = (index == 0)
                .then(|| self.global_assigned.get(name))
                .flatten();
            let is_given = own.is_some() || by_functions.is_some();
            for given in own.into_iter().chain(by_functions).flatten() {
                if *given == Assigned::Plain {
                    is_plain = true;
                } else {
                    assigned.insert(*given);
                }
            }
            let Some(used) = scope.uses.get(name) else {
                continue;
            };
            if used.parameter || !is_given && used.assigned && self.is_unread(name, index, chain) {
                assigned.insert(Assigned::Value);
            }
        }
        // What says itself what it is, is said beside something else alone.
        if assigned.is_empty() && !(is_plain && imported) {
            return None;
        }
        if is_plain {
            assigned.insert(Assigned::Plain);
        }
        let is_much = assigned.len() > MUCH;
        let given = Some(Arc::new(Given::of(assigned)));
        if is_much {
            known.insert((name, read), given.clone());
        }
        given
    }

    /// Whether the scope at `index` in `chain`, where no assignment gives `name` anything, binds it by what is none of the forms
    /// read here, and not by an import. A type's parameters and what a comprehension runs over are of scopes of their own.
    fn is_unread(&self, name: &str, index: usize, chain: &[&Node]) -> bool {
        let scope = at(chain, index);
        let is_another = scope
            .uses
            .get(name)
            .is_some_and(|used| used.nonlocal || index != 0 && used.declared_global);
        let imported = scope.imports.contains_key(name)
            || index == 0 && self.global_imports.contains_key(name);
        !is_another && !imported && scope.block != Block::Hidden && !scope.comprehension()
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
            [] if module.star => Origin::Declined("star-import"),
            [] => Origin::Unbound,
            origins if origins.iter().any(|origin| origin.is_none()) => {
                Origin::Declined("relative-import")
            }
            _ => Origin::Declined("imported-twice"),
        };
        (origin, places)
    }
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

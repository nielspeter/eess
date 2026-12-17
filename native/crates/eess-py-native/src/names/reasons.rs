//! Why it is not known whether a name is one that a rule asks for (plan 0686, task 93): the words of a cause. They are read once
//! the answers are settled, from the name down to where its ways part, and the first by its words is given, so that they turn
//! on nothing but the source.
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

use super::walk::{Bound, GoalId, Id, Lies, Node, Seeking, Walk};
use super::ways::Word;

/// What is wanted of a node: that it is one of the names asked for, or one of some modules, of which that is taken.
#[derive(Clone, PartialEq, Eq, Hash)]
enum Want {
    Asked(GoalId),
    Modules(Rc<BTreeSet<Word>>),
}

impl Seeking<'_, '_, '_> {
    /// Why `id` may be what is asked for and may be another; `None` where no statement says.
    pub(super) fn why(&self, id: Id) -> Option<Word> {
        let (mut why, mut met) = (BTreeSet::new(), HashSet::new());
        let mut waiting = vec![(id, Want::Asked(super::walk::ALL))];
        while let Some((id, want)) = waiting.pop() {
            if !met.insert((id, want.clone())) {
                continue;
            }
            match want {
                Want::Asked(goal) => self.why_asked(id, goal, &mut why, &mut waiting),
                Want::Modules(modules) => {
                    let on = self.walk.why_modules(id, &modules, &mut why);
                    let on = on
                        .into_iter()
                        .map(|(id, modules)| (id, Want::Modules(modules)));
                    waiting.extend(on);
                }
            }
        }
        why.pop_first()
    }

    fn why_asked(
        &self,
        id: Id,
        goal: GoalId,
        why: &mut BTreeSet<Word>,
        waiting: &mut Vec<(Id, Want)>,
    ) {
        let said = self.said_of(id, goal);
        let (true, Some(node)) = (said.may_be(), self.walk.modules.names.node(id)) else {
            return;
        };
        let may_be = |id: Id, goal: GoalId| self.said_of(id, goal).may_be();
        match &*node {
            Node::Itself(names) => {
                why.extend(names.iter().filter_map(|name| self.named(goal, name)?.1));
            }
            Node::Dotted(name) => {
                let placed = self.walk.placed(id, name);
                let named = placed.spelled.iter();
                why.extend(named.filter_map(|name| self.named(goal, name)?.1));
                if let Lies::In(of) | Lies::Module(Some(Bound { name: of, .. })) = &placed.lies {
                    waiting.push((*of, Want::Asked(goal)));
                }
            }
            Node::Part(of, part) => {
                let mut modules = BTreeSet::new();
                for module in self.walk.ground(*of).modules.keys() {
                    let taken = self.walk.modules.names.dotted(&format!("{module}.{part}"));
                    if may_be(taken, goal) {
                        modules.insert(module.clone());
                        waiting.push((taken, Want::Asked(goal)));
                    }
                }
                if !modules.is_empty() {
                    waiting.push((*of, Want::Modules(modules.into())));
                }
                if let Some(left) = self.left(goal, part) {
                    waiting.push((*of, Want::Asked(left)));
                }
            }
            Node::Read { .. } | Node::OfAModule { .. } => {
                let leads = self.walk.leads(id, &node);
                for (to, way) in &leads.ways {
                    let of = self.said_of(*to, goal);
                    if of.may_be() {
                        waiting.push((*to, Want::Asked(goal)));
                    }
                    if of.may_be() || way.stand.counts && (of.other || of.module) {
                        why.extend(way.why.clone());
                    }
                }
                if said.other || said.module {
                    why.extend(leads.parted.clone());
                }
            }
        }
    }
}

impl Walk<'_, '_> {
    /// Why `id` may be the module `module` and may be another.
    pub(super) fn why_the_module(&self, id: Id, module: &Word) -> Option<Word> {
        let (mut why, mut met) = (BTreeSet::new(), HashSet::new());
        let mut waiting = vec![(id, Rc::new(BTreeSet::from([module.clone()])))];
        while let Some((id, modules)) = waiting.pop() {
            if met.insert((id, modules.clone())) {
                waiting.extend(self.why_modules(id, &modules, &mut why));
            }
        }
        why.pop_first()
    }

    /// Why `id` may be one of `modules` and may be another, as far as its own ways say; and what else says it.
    fn why_modules(
        &self,
        id: Id,
        modules: &Rc<BTreeSet<Word>>,
        why: &mut BTreeSet<Word>,
    ) -> Vec<(Id, Rc<BTreeSet<Word>>)> {
        let (ground, mut on) = (self.ground(id), Vec::new());
        let may_be = |id: Id| {
            let held = &self.ground(id).modules;
            modules.iter().any(|module| held.contains_key(module))
        };
        let (true, Some(node)) = (may_be(id), self.modules.names.node(id)) else {
            return on;
        };
        match &*node {
            Node::Itself(_) => {}
            Node::Dotted(name) => match &self.placed(id, name).lies {
                Lies::In(of) => on.push((*of, modules.clone())),
                Lies::Module(Some(bound)) if bound.besides => {
                    if modules.contains(name) {
                        let (package, last) = name.rsplit_once('.').unwrap_or_default();
                        let binds = format!(
                            "`{package}` binds `{last}` to something else than its module `{name}`"
                        );
                        why.insert(binds.into());
                    }
                    on.push((bound.name, modules.clone()));
                }
                Lies::Module(_) | Lies::Elsewhere => {}
            },
            Node::Part(of, part) => {
                let taken = |module: &Word| self.modules.names.dotted(&format!("{module}.{part}"));
                let held = self.ground(*of);
                let held: BTreeMap<&Word, Id> = held
                    .modules
                    .keys()
                    .map(|module| (module, taken(module)))
                    .filter(|(_, taken)| may_be(*taken))
                    .collect();
                on.extend(held.values().map(|taken| (*taken, modules.clone())));
                on.push((*of, Rc::new(held.into_keys().cloned().collect())));
            }
            Node::Read { .. } | Node::OfAModule { .. } => {
                let leads = self.leads(id, &node);
                for (to, way) in &leads.ways {
                    let held = self.ground(*to);
                    let is_one = held.modules.keys().any(|module| modules.contains(module));
                    if is_one {
                        on.push((*to, modules.clone()));
                    }
                    let is_all = held.modules.keys().all(|module| modules.contains(module));
                    if is_one || way.stand.counts && (held.other || !is_all) {
                        why.extend(way.why.clone());
                    }
                }
                if ground.other
                    || ground
                        .modules
                        .keys()
                        .any(|module| !modules.contains(module))
                {
                    why.extend(leads.parted.clone());
                }
            }
        }
        on
    }
}

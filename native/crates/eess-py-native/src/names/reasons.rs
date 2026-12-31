//! Why it is not known whether a name is one that a rule asks for (plan 0686, task 93): the words of a cause. They are read once
//! the answers are settled, from the name down to where its ways part, and the first by its words is given, so that they turn
//! on nothing but the source.
use std::collections::{BTreeSet, HashSet};

use super::Asks;
use super::nodes::{Id, Node};
use super::sought::{NONE, Sought};
use super::walk::{Bound, GoalId, Lies, Said, Seeking};
use super::ways::Word;

/// Whether a name may be one that is asked for, or is one of several of the project's own classes, where those are asked for too
/// ([`Asks::ItOrOurs`]): which of them it is may decide.
fn is_open(said: &Said) -> bool {
    said.may_be() || said.ours.len() > 1
}

impl Seeking<'_, '_, '_> {
    /// Why `id` may be one of `goal` and may be another; `None` where no statement says.
    pub(super) fn why(&self, id: Id, goal: GoalId) -> Option<Word> {
        let (mut why, mut met) = (BTreeSet::new(), HashSet::new());
        let mut waiting = vec![(id, goal)];
        while let Some((id, goal)) = waiting.pop() {
            if met.insert((id, goal)) {
                self.why_here(id, goal, &mut why, &mut waiting);
            }
        }
        why.pop_first()
    }

    /// Takes in what the node `id` itself says of it, and what else says it.
    fn why_here(
        &self,
        id: Id,
        goal: GoalId,
        why: &mut BTreeSet<Word>,
        waiting: &mut Vec<(Id, GoalId)>,
    ) {
        let said = self.said(id, goal);
        let (true, Some(node)) = (is_open(&said), self.walk.modules.names.node(id)) else {
            return;
        };
        match &*node {
            // One of what a body defines is open by the whole of its name alone, and by each that it has.
            Node::Itself(names) | Node::OfItsBody(names) => {
                why.extend(names.iter().filter_map(|name| self.named(goal, name)?.1));
            }
            Node::Dotted(name) => {
                let placed = self.walk.placed(id, name);
                let named = placed.spelled.iter();
                why.extend(named.filter_map(|name| self.named(goal, name)?.1));
                if let Lies::In(of) | Lies::Module(Some(Bound { name: of, .. })) = &placed.lies {
                    waiting.push((*of, goal));
                }
                if let (Lies::Module(Some(Bound { besides: true, .. })), Some((package, last))) =
                    (&placed.lies, name.rsplit_once('.'))
                {
                    let binds = format!(
                        "`{package}` binds `{last}` to something else than its module `{name}`"
                    );
                    why.extend(self.named(goal, name).map(|_| binds.into()));
                }
            }
            Node::Part(of, part) => {
                let mut modules = Vec::new();
                for module in self.walk.ground(*of).modules.keys() {
                    let taken = self.walk.modules.names.dotted(&format!("{module}.{part}"));
                    if is_open(&self.said(taken, goal)) {
                        modules.push(module.clone());
                        waiting.push((taken, goal));
                    }
                }
                if !modules.is_empty() {
                    waiting.push((*of, self.one_of(&modules)));
                }
                let nothing = (self.asks == Asks::ItOrOurs).then_some(NONE);
                let left = self.left(goal, part).or(nothing);
                waiting.extend(left.map(|left| (*of, left)));
            }
            Node::Read { .. } | Node::OfAModule { .. } => {
                let leads = self.walk.leads(id, &node);
                for (to, way) in &leads.ways {
                    let of = self.said(*to, goal);
                    if is_open(&of) {
                        waiting.push((*to, goal));
                    }
                    let is_another = of.other || of.module || !of.ours.is_empty();
                    if of.may_be() || way.stand.counts && is_another {
                        why.extend(way.why.clone());
                    }
                }
                if said.other || said.module || !said.ours.is_empty() {
                    why.extend(leads.parted.clone());
                }
            }
        }
    }

    /// That a name is one of `modules`, as a goal.
    pub(super) fn one_of(&self, modules: &[Word]) -> GoalId {
        let sought = modules.iter().map(|module| Sought {
            node: self.walk.modules.names.dotted(module),
            order: self.walk.order,
            of: None,
            why: None,
        });
        let mut goals = self.goals.borrow_mut();
        goals.add(self.walk, sought.collect(), &[])
    }
}

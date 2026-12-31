//! Why it is not known whether a name is one that a rule asks for (plan 0686, task 93): the words of a cause. They are read once
//! the answers are settled, from the name down to where its ways part, and the first by its words is given, so that they turn
//! on nothing but the source.
use std::collections::{BTreeSet, HashSet};

use super::nodes::{Id, Node};
use super::sought::Sought;
use super::walk::{Bound, GoalId, Lies, Seeking};
use super::ways::Word;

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
        let (true, Some(node)) = (said.may_be(), self.walk.modules.names.node(id)) else {
            return;
        };
        match &*node {
            Node::Itself(names) => {
                why.extend(names.iter().filter_map(|name| self.named(goal, name)?.1));
            }
            Node::OfItsBody(names) => {
                let named = names.iter();
                why.extend(named.filter_map(|name| self.named_whole(goal, name)?.1));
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
                    if self.said(taken, goal).may_be() {
                        modules.push(module.clone());
                        waiting.push((taken, goal));
                    }
                }
                if !modules.is_empty() {
                    waiting.push((*of, self.one_of(&modules)));
                }
                waiting.extend(self.left(goal, part).map(|left| (*of, left)));
            }
            Node::Read { .. } | Node::OfAModule { .. } => {
                let leads = self.walk.leads(id, &node);
                for (to, way) in &leads.ways {
                    let of = self.said(*to, goal);
                    if of.may_be() {
                        waiting.push((*to, goal));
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

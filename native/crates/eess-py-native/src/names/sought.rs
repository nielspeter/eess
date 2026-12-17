//! The names a rule asks for, each as the project's own modules give it (plan 0686, task 93): `app.old`, which `app` takes from
//! `app.legacy`, is `app.legacy.old` too, and a read of either is found.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::rc::Rc;

use super::walk::{GoalId, Id, Lies, Node, Said, Walk};
use super::ways::{To, Word};
use super::{last_part, plain, prefixes};
use crate::modules::Modules;
use crate::resolve::{Found, ModuleOrigin, Order};

/// One name asked for, as the project's modules give it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct Sought {
    pub node: Id,
    pub order: Order,
    /// Which of the names it is, by its place among them.
    pub of: usize,
    /// Why it may be another.
    pub why: Option<Word>,
}

/// What is asked for, or what is left of it where its last parts are matched.
#[derive(Debug, Default)]
pub(super) struct Goal {
    pub sought: Vec<Sought>,
    /// Each name that one of them has.
    pub names: HashMap<String, (usize, Option<Word>)>,
}

/// What a rule asks for, and what was answered for it.
#[derive(Debug, Default)]
pub(super) struct Goals {
    pub goals: Vec<Rc<Goal>>,
    ids: HashMap<Vec<Sought>, GoalId>,
    pub left: HashMap<(GoalId, Word), Option<GoalId>>,
    /// The last part of each name.
    pub lasts: HashSet<Word>,
    pub said: HashMap<(Id, GoalId, Order), Said>,
}

impl Goals {
    /// What a rule asks for by `names`.
    pub(super) fn of(names: &[String], modules: &Modules<'_>) -> Goals {
        let each = names.iter().enumerate().flat_map(|(of, name)| {
            let orders = modules.resolver.orders_deciding(name).into_iter();
            orders.map(move |order| (of, name, order))
        });
        let sought: Vec<Sought> = each
            .map(|(of, name, order)| Sought {
                node: modules.names.dotted(name),
                order,
                of,
                why: None,
            })
            .collect();
        let walk = Walk {
            modules,
            order: Order::default(),
        };
        let mut goals = Goals::default();
        let all = goals.add(walk, sought, names);
        if let Some(all) = goals.goals.get(all) {
            goals.lasts = all.lasts(modules);
        }
        goals
    }

    /// Takes in what is asked for: each of `sought`, with all that the project's modules take it from. `names`: as the rule
    /// writes them.
    pub(super) fn add(
        &mut self,
        walk: Walk<'_, '_>,
        sought: Vec<Sought>,
        names: &[String],
    ) -> GoalId {
        if let Some(known) = self.ids.get(&sought) {
            return *known;
        }
        // Which order of the roots decides what is asked for is none of what a read turns on.
        let (goal, _) = walk
            .modules
            .resolver
            .turning_on(|| walk.goal(sought.clone(), names));
        self.goals.push(Rc::new(goal));
        let id = self.goals.len() - 1;
        self.ids.insert(sought, id);
        id
    }
}

impl Goal {
    /// The last part of each name that is asked for.
    fn lasts(&self, modules: &Modules<'_>) -> HashSet<Word> {
        let names = self.names.keys().map(|name| last_part(name).into());
        let taken =
            self.sought
                .iter()
                .filter_map(|sought| match &*modules.names.node(sought.node)? {
                    Node::Part(_, part) => Some(part.clone()),
                    _ => None,
                });
        names.chain(taken).collect()
    }
}

/// What is left to look at of what a rule asks for: what is certain first, then what may be, by the words of why.
#[derive(Default)]
struct Waiting {
    certain: Vec<Sought>,
    doubted: BTreeSet<(Word, usize, Id, Order)>,
}

impl Waiting {
    fn add(&mut self, sought: Sought) {
        match sought.why {
            None => self.certain.push(sought),
            Some(why) => {
                let doubted = (why, sought.of, sought.node, sought.order);
                self.doubted.insert(doubted);
            }
        }
    }

    fn next(&mut self) -> Option<Sought> {
        self.certain.pop().or_else(|| {
            let (why, of, node, order) = self.doubted.pop_first()?;
            Some(Sought {
                node,
                order,
                of,
                why: Some(why),
            })
        })
    }
}

impl Walk<'_, '_> {
    /// The goal of `sought`: each with all that gives it what it is in the project's own modules, each once. What it takes from
    /// elsewhere is none of what is asked for.
    pub(super) fn goal(&self, sought: Vec<Sought>, names: &[String]) -> Goal {
        let mut waiting = Waiting::default();
        // The first of the names that a rule writes is looked at first.
        for each in sought.into_iter().rev() {
            waiting.add(each);
        }
        let (mut goal, mut met) = (Goal::default(), HashSet::new());
        while let Some(sought) = waiting.next() {
            if !met.insert((sought.node, sought.order)) {
                continue;
            }
            let walk = Walk {
                order: sought.order,
                ..*self
            };
            walk.look_at(&sought, names, &mut goal.names, &mut waiting);
            goal.sought.push(sought);
        }
        goal
    }

    /// Takes in the names of one thing asked for, and what gives it what it is.
    fn look_at(
        &self,
        sought: &Sought,
        written: &[String],
        names: &mut HashMap<String, (usize, Option<Word>)>,
        waiting: &mut Waiting,
    ) {
        let kept = &self.modules.names;
        let Some(node) = kept.node(sought.node) else {
            return;
        };
        let mut named = |name: &str| {
            let of = (sought.of, sought.why.clone());
            names.entry(plain(name).to_owned()).or_insert(of);
        };
        let asked = written.get(sought.of).map_or("a name", String::as_str);
        let mut to = |node: Id, why: Option<&Word>| {
            let why = why.map(|why| format!("the rule asks for `{asked}`, and {why}").into());
            waiting.add(Sought {
                node,
                why: sought.why.clone().or(why),
                ..sought.clone()
            });
        };
        match &*node {
            Node::Itself(names) => names.iter().for_each(|name| named(name)),
            Node::Dotted(name) => {
                let placed = self.placed(sought.node, name);
                placed.spelled.iter().for_each(|name| named(name));
                match &placed.lies {
                    Lies::In(of) => to(*of, None),
                    Lies::Module(Some(bound)) if bound.besides => to(bound.name, None),
                    Lies::Module(_) | Lies::Elsewhere => {}
                }
            }
            Node::Part(of, part) => {
                for (module, stand) in &self.ground(*of).modules {
                    let name = format!("{module}.{part}");
                    if self.is_the_projects(&name) {
                        let why = || self.why_the_module(*of, module);
                        let why = stand.doubted.then(why).flatten();
                        to(kept.dotted(&name), why.as_ref());
                    }
                }
            }
            Node::Read { .. } | Node::OfAModule { .. } => {
                let leads = self.leads(sought.node, &node);
                let several = leads
                    .ways
                    .iter()
                    .filter(|(_, way)| way.is_certain())
                    .count()
                    > 1;
                for (node, way) in &leads.ways {
                    let is_ours = match &way.to {
                        To::Dotted(name) => self.is_the_projects(name),
                        To::Itself(names) => names.iter().any(|name| self.is_the_projects(name)),
                        To::Read(_) => true,
                    };
                    if is_ours {
                        let parted = leads
                            .parted
                            .as_ref()
                            .filter(|_| several && way.is_certain());
                        to(*node, way.why.as_ref().or(parted));
                    }
                }
            }
        }
    }

    /// Whether the dotted name `name` is one of a module of the project.
    fn is_the_projects(&self, name: &str) -> bool {
        let found = prefixes(name).skip(1).find_map(|module| {
            match self.modules.resolver.find_in(module, self.order) {
                Found::File { path, .. } => Some(path),
                _ => None,
            }
        });
        let place = found.map(|path| self.modules.place(&path, false));
        place.is_some_and(|place| place.owner == Some(ModuleOrigin::Project))
    }

    /// What is left of the thing asked for `node` where `part` is taken off its end; none where it ends in another.
    pub(super) fn before(&self, node: Id, part: &str) -> Vec<Id> {
        let kept = &self.modules.names;
        match kept.node(node).as_deref() {
            Some(Node::Part(of, last)) if **last == *part => vec![*of],
            Some(Node::Dotted(name)) => {
                let placed = self.placed(node, name);
                let names = placed.spelled.iter().filter(|name| last_part(name) == part);
                // `open` is `builtins.open`.
                let before = |name: &String| {
                    name.rsplit_once('.')
                        .map_or("builtins", |(before, _)| before)
                        .to_owned()
                };
                let before: BTreeSet<String> = names.map(before).collect();
                before.iter().map(|name| kept.dotted(name)).collect()
            }
            _ => Vec::new(),
        }
    }
}

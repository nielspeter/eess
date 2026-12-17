//! What a name that the code reads means, asked by the rules (plan 0686, tasks 39 and 93): whether it is one of the names that
//! a rule asks for, and what it is whatever is asked for.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use super::sought::Goals;
use super::walk::{Everywhere, Id, Said, Seeking, Walk, everywhere, node_of};
use super::ways::{Gap, Word};
use super::{Asked, Asks, Names, OfItsOwn, Read, last_part};
use crate::modules::Modules;
use crate::resolve::first_name;

/// What one read means, in the file that it is in.
pub(crate) struct Meant<'m, 'p> {
    modules: &'m Modules<'p>,
    file: PathBuf,
    written: String,
    id: Id,
    names: Rc<Everywhere>,
}

impl<'m, 'p> Meant<'m, 'p> {
    /// Of `read`, in the file at `file`; `None` for a read of no name.
    pub(crate) fn of(
        read: Read<'_>,
        file: &Path,
        own: OfItsOwn,
        modules: &'m Modules<'p>,
    ) -> Option<Self> {
        let id = node_of(read, file, own, modules)?;
        Some(Meant {
            modules,
            file: file.to_path_buf(),
            written: read.parts.join("."),
            id,
            names: everywhere(id, file, modules),
        })
    }

    /// Whether it may be a value that no one name says: a parameter's, a tuple, what a call gives.
    pub(crate) fn may_be_a_value(&self) -> bool {
        self.names.value
    }

    /// The classes and the functions of the project that it may be, each by its file and its qualname.
    pub(crate) fn definitions(&self) -> &BTreeSet<(PathBuf, Word)> {
        &self.names.defined
    }

    /// Whether it is one of `asked`, under each order of the roots.
    pub(crate) fn is_one_of(&self, asked: &Asked) -> Names {
        if let Some(known) = asked.answered.borrow().get(&self.id) {
            return known.clone();
        }
        let answer = self.judge(asked);
        asked.answered.borrow_mut().insert(self.id, answer.clone());
        answer
    }

    fn seeking<'a>(&self, asked: &'a Asked, order: crate::resolve::Order) -> Seeking<'a, 'm, 'p> {
        Seeking {
            walk: Walk {
                modules: self.modules,
                order,
            },
            asks: asked.asks,
            goals: &asked.goals,
        }
    }

    fn judge(&self, asked: &Asked) -> Names {
        let may = self
            .seeking(asked, crate::resolve::Order::default())
            .may_be_named(&self.names);
        if !may {
            return Names::No;
        }
        let ask = |order| (order, self.seeking(asked, order).said(self.id));
        let asking = self.modules.under_orders(&self.file, false, ask);
        let (all, every) = asking.unwrap_or_default();
        if !every {
            let why = "too many roots hold modules of one name to try every order of them";
            return Names::Open(format!("{why}, for `{}`", self.written));
        }
        let certain = all.iter().filter(|(_, said)| said.is_certain());
        let certain: Vec<usize> = certain.filter_map(|(_, said)| said.asked).collect();
        if let (Some(first), true) = (certain.iter().min(), certain.len() == all.len()) {
            return asked
                .names
                .get(*first)
                .cloned()
                .map_or(Names::No, Names::Yes);
        }
        if !certain.is_empty() {
            let why = "which module it comes from turns on which root comes first";
            return Names::Open(why.to_owned());
        }
        if all.iter().any(|(_, said): &(_, Said)| said.may_be()) {
            let why = all
                .iter()
                .filter_map(|(order, _)| self.seeking(asked, *order).why(self.id));
            let why = why.min().map_or_else(
                || "it may be more than one thing".to_owned(),
                |why| why.to_string(),
            );
            return Names::Open(why);
        }
        self.in_a_gap(asked)
            .map_or(Names::No, |why| Names::Open(why.to_string()))
    }

    /// Why one of `asked` may be what it takes of a module that is not known: whatever the module is, this it defines. But
    /// where the module's name settles that it does not.
    fn in_a_gap(&self, asked: &Asked) -> Option<Word> {
        let mut gaps: BTreeMap<(&Word, &Word, bool), BTreeSet<&Word>> = BTreeMap::new();
        for gap in self.names.gaps.iter().flatten() {
            let Gap {
                why,
                module,
                missing,
                part,
                last,
                ..
            } = gap;
            if *last || asked.asks == Asks::WhatItHolds {
                let parts = gaps.entry((why, module, *missing)).or_default();
                parts.extend(part);
            }
        }
        let open = gaps.into_iter().find(|((_, module, missing), parts)| {
            let held = asked.names.iter().zip(&asked.held);
            let held =
                held.filter(|(name, _)| parts.iter().any(|part| ***part == *last_part(name)));
            let held: Vec<String> = held.map(|(_, held)| held.clone()).collect();
            let declared = |name: &str| asked.missing.contains(name);
            !held.is_empty()
                && !(*missing && self.modules.settles(&held, &first_name(module), &declared))
        });
        open.map(|((why, ..), _)| why.clone())
    }
}

/// What was answered for a rule: what is left of what it asks for, and what each name it met is.
pub(super) type Answered = RefCell<HashMap<Id, Names>>;
pub(super) type Asking = RefCell<Goals>;

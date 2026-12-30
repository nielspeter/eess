//! What a name that the code reads means, asked by the rules (plan 0686, tasks 39 and 93): whether it is one of the names that
//! a rule asks for, and what it is whatever is asked for.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::nodes::{Id, node_of};
use super::sought::{Goals, MOST_GOALS};
use super::walk::{ALL, Everywhere, Said, Seeking, Walk, everywhere};
use super::ways::{Gap, Word};
use super::{Asks, MORE, Names, OfItsOwn, Read, Valued, last_part, plain, prefixes};
use crate::imports::why_its_own_is_lacked;
use crate::modules::{Modules, Settled};
use crate::resolve::{Found, Order, first_name};

/// The names a rule asks for, and what was answered for it.
#[derive(Debug)]
pub(crate) struct Asked {
    /// As the rule writes them.
    names: Vec<String>,
    /// The module each lies in.
    held: Vec<String>,
    /// Those modules of them that the rule declares missing (`.expectMissing()`).
    missing: BTreeSet<String>,
    asks: Asks,
    /// Whether what is taken of a module of the project's own that is not found may be one of these, by whatever name.
    of_the_lacked: bool,
    /// Each as the project's modules give it.
    goals: RefCell<Goals>,
    /// What each read it was asked of is.
    answered: RefCell<HashMap<Id, Names>>,
}

impl Asked {
    /// Why some reads were not asked all of what is asked for: there was too much to look for (ADR-016).
    pub(crate) fn ran_out(&self) -> Option<String> {
        let names = self.names.iter().map(|name| format!("`{name}`"));
        let names = names.collect::<Vec<_>>().join(", ");
        self.goals.borrow().ran_out.then(|| {
            format!(
                "what is left of {names} once a read's last parts are taken off is more than {MOST_GOALS} sets of names to look for, so some reads were not asked all of it: a loop of the project's own takes one of them apart; ask for a name that no loop of the project takes apart"
            )
        })
    }

    /// Whether what is said to be `answer` is one of these: `No` is not known once there was too much to look for.
    pub(crate) fn unless_it_ran_out(&self, answer: Names) -> Names {
        match answer {
            Names::No => self.ran_out().map_or(Names::No, Names::Open),
            known => known,
        }
    }

    /// `missing`: the names that the rule declares missing.
    pub(crate) fn of<'m>(
        names: &[String],
        missing: impl Iterator<Item = &'m String>,
        asks: Asks,
        modules: &Modules<'_>,
    ) -> Asked {
        let held = |name: &String| module_of_name(name, modules);
        let missing = missing.filter(|name| names.contains(name));
        Asked {
            names: names.to_vec(),
            held: names.iter().map(held).collect(),
            missing: missing.map(held).collect(),
            asks,
            of_the_lacked: false,
            goals: Goals::of(names, modules).into(),
            answered: RefCell::default(),
        }
    }

    /// Asked too of what is taken of a module of the project's own that is not found, which may be one of these by whatever name.
    pub(crate) fn of_the_lacked_too(self) -> Asked {
        Asked {
            of_the_lacked: true,
            ..self
        }
    }
}

/// The module a dotted name a rule writes lies in: the longest one that is found, or all but its last part.
fn module_of_name(name: &str, modules: &Modules<'_>) -> String {
    let builtins = &modules.resolver.environment().builtin_names;
    let first = first_name(plain(name));
    // A dotted name of a module that is found is that module's, whatever builtin the module is named as (`format.py`).
    let of_a_module = name.contains('.') && !matches!(modules.find_named(&first), Found::NotFound);
    if builtins.contains(&first) && !of_a_module || first == "__builtins__" {
        return "builtins".to_owned();
    }
    let held = prefixes(name).find(|prefix| {
        !matches!(
            modules.find_named(prefix),
            Found::NotFound | Found::Declined { .. }
        )
    });
    held.or(name.rsplit_once('.').map(|(module, _)| module))
        .unwrap_or(name)
        .to_owned()
}

/// What a read may be, for a rule that goes on from what defines it.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ItOrOurs {
    /// Whether it may be one of the names asked for.
    pub(crate) it: bool,
    /// The classes and the functions of the project's own that it may be, each by its file and its qualname.
    pub(crate) ours: BTreeSet<(PathBuf, Word)>,
    /// Whether it may be something that is none of these.
    pub(crate) other: bool,
}

/// What one read means, in the file that it is in.
pub(crate) struct Meant<'m, 'p> {
    modules: &'m Modules<'p>,
    file: PathBuf,
    written: String,
    id: Id,
    names: Arc<Everywhere>,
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

    /// Of a dotted name that a rule writes, which is read in no file.
    pub(crate) fn of_a_name(name: &str, modules: &'m Modules<'p>) -> Self {
        let (id, file) = (modules.names.dotted(name), PathBuf::new());
        Meant {
            modules,
            written: name.to_owned(),
            id,
            names: everywhere(id, &file, modules),
            file,
        }
    }

    /// Whether it may be a value that no one name says, or something of one.
    pub(crate) fn valued(&self) -> Valued {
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
        let answer = match self.judge(asked) {
            Names::No if asked.of_the_lacked => self.lacked(asked).map_or(Names::No, Names::Open),
            known => known,
        };
        asked.answered.borrow_mut().insert(self.id, answer.clone());
        answer
    }

    /// Which of the project's own classes and functions it may be, beside what `asked` asks for ([`Asks::ItOrOurs`]).
    pub(crate) fn it_or_ours(&self, asked: &Asked) -> ItOrOurs {
        let ask = |order| self.seeking(asked, order).said(self.id, ALL);
        let asking = self.modules.under_orders(&self.file, false, ask);
        // Under more orders than are tried it may be anything.
        let (all, every) = asking.unwrap_or_default();
        let mut found = ItOrOurs {
            other: !every,
            ..ItOrOurs::default()
        };
        for said in &all {
            let certain = said.asked.is_some() || !said.ours.is_empty();
            found.it |= said.may_be();
            found.other |= said.module || said.other || !certain;
            let ours = said.ours.iter().filter_map(|(file, name)| {
                let file = self.modules.names.file(*file)?;
                Some((file.path.clone(), name.clone()))
            });
            found.ours.extend(ours);
        }
        found
    }

    fn seeking<'a>(&self, asked: &'a Asked, order: Order) -> Seeking<'a, 'm, 'p> {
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
            .seeking(asked, Order::default())
            .may_be_named(&self.names);
        if !may {
            return Names::No;
        }
        let ask = |order| (order, self.seeking(asked, order).said(self.id, ALL));
        let asking = self.modules.under_orders(&self.file, false, ask);
        let (all, every) = asking.unwrap_or_default();
        if !every {
            let why = "too many roots hold modules of one name to try every order of them";
            return Names::Open(format!("{why}, for `{}`", self.written));
        }
        let certain = all.iter().filter(|(_, said)| said.is_certain());
        let certain: Vec<usize> = certain.filter_map(|(_, said)| said.asked).collect();
        if let (Some(first), true) = (certain.iter().min(), certain.len() == all.len()) {
            let name = asked.names.get(*first).cloned();
            return name.map_or(Names::No, Names::Yes);
        }
        if !certain.is_empty() {
            let why = "which module it comes from turns on which root comes first";
            return Names::Open(why.to_owned());
        }
        if all.iter().any(|(_, said): &(_, Said)| said.may_be()) {
            let why = all
                .iter()
                .filter_map(|(order, _)| self.seeking(asked, *order).why(self.id, ALL));
            return Names::Open(why.min().as_deref().unwrap_or(MORE).to_owned());
        }
        self.in_a_gap(asked)
            .map_or(Names::No, |why| Names::Open(why.to_string()))
    }

    /// Why it may be anything: a module of the project's own that it is taken of is not found, or is found and not read.
    fn lacked(&self, asked: &Asked) -> Option<String> {
        // Whether one of the names asked for is a module's own: then which module a name is is what is asked. A name of
        // `builtins` is the name alone.
        let is_a_module = |name: &String| module_of_name(plain(name), self.modules) == plain(name);
        let of_a_module = asked.names.iter().any(is_a_module);
        let gaps = self.names.gaps.iter().flat_map(|gaps| gaps.iter());
        let whys = gaps.filter_map(|gap| match &gap.lacked {
            Some(lacked) => why_its_own_is_lacked(self.modules, &gap.module, lacked),
            // A module of the project that is found and not read (bug 1000), or one that a call imports and does not write
            // out: what is taken of it, and the module itself only where a module is asked for.
            None => {
                (gap.unread && (gap.part.is_some() || of_a_module)).then(|| gap.why.to_string())
            }
        });
        whys.min()
    }

    /// Why one of `asked` may be what it takes of a module that is not known: whatever the module is, this it defines. But
    /// where the module's name settles that it does not.
    fn in_a_gap(&self, asked: &Asked) -> Option<Word> {
        let mut gaps: BTreeMap<(&Word, &Word, bool), BTreeSet<&Word>> = BTreeMap::new();
        for gap in self.names.gaps.iter().flat_map(|gaps| gaps.iter()) {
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
                && !(*missing
                    && self.modules.settles(&held, &first_name(module), &declared) == Settled::Yes)
        });
        open.map(|((why, ..), _)| why.clone())
    }
}

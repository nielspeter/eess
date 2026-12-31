//! What a name in the project's code means, for a filter or a condition that asks by name (plan 0686, tasks 35, 39 and 93;
//! spike 0759): whether a read is one of the names that a rule asks for, and whether that is certain.
//!
//! A name is followed through an import, through the assignment of another name (`get = os.getenv`), and through each
//! module of the project that takes it from elsewhere (`from app.compat import getenv`). It is not followed through an
//! object (`self.get`), a parameter and its default, nor a module that is not the project's, whose source is not read.
//!
//! [`ways`] reads what gives one name what it is, [`walk`] follows that over the [`nodes`] and answers, [`sought`] is what a rule asks for,
//! [`reasons`] why an answer is not known, and [`meant`] what the rules ask.
mod meant;
mod nodes;
mod reasons;
mod sought;
#[cfg(test)]
pub(crate) mod tests;
mod walk;
mod ways;

use std::collections::BTreeSet;

pub(crate) use meant::{Asked, ItOrOurs, Meant, Other};
pub(crate) use nodes::Kept;
pub(crate) use walk::MOST_TOLD;
pub(crate) use ways::Word;

use crate::facts::{Call, Reference, Resolution};
use crate::modules::Modules;
use crate::resolve::{Found, Order};

/// A dotted name as a module reads it: its parts, and what binds the first.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Read<'f> {
    pub parts: &'f [String],
    pub resolved: &'f Resolution,
}

impl<'f> From<&'f Reference> for Read<'f> {
    fn from(read: &'f Reference) -> Self {
        Read {
            parts: &read.parts,
            resolved: &read.resolved,
        }
    }
}

impl<'f> Read<'f> {
    /// What `call` calls, where that is a dotted name: what another gives (`f()()`, `names[0]()`) is none.
    pub(crate) fn of_call(call: &'f Call) -> Option<Self> {
        Some(Read {
            parts: call.parts.as_ref()?,
            resolved: &call.resolved,
        })
    }
}

/// Why a name is not known, where no statement of the source says.
const MORE: &str = "it may be more than one thing";

/// Whether a read names what is asked for where it names it alone, or where it names what is in it too: `os.environ.get`
/// reads `os.environ`, and calls nothing of that name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Asks {
    It,
    WhatItHolds,
    /// It, or a class or a function of the project's own, which is another for every other word: for a rule that goes on from
    /// what defines the name ([`Meant::it_or_ours`]). What of all that binds a name counts is the same for every word.
    ItOrOurs,
}

/// The last part of a dotted name.
pub(crate) fn last_part(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// `builtins.x` and `x` are one name.
fn plain(name: &str) -> &str {
    name.strip_prefix("builtins.").unwrap_or(name)
}

/// Whether a read names what is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Names {
    /// The one it names, as the rule writes it.
    Yes(String),
    No,
    /// It may, and why that is not known.
    Open(String),
}

/// Whether a read may give a value that no one name says: a parameter's, a tuple, what a call gives.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Valued {
    #[default]
    No,
    /// It may be something of such a value: `held.Error`, where `held` is what a call gives.
    OfOne,
    /// It may be such a value itself.
    Itself,
}

/// A dotted name and each it starts with, the longest first.
pub(crate) fn prefixes(name: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(Some(name), |name| {
        name.rsplit_once('.').map(|(prefix, _)| prefix)
    })
}

/// Every name `name` has: the longest module it starts with, by each name of that module's file.
fn spelled(name: &str, order: Order, modules: &Modules<'_>) -> BTreeSet<String> {
    let mut names = BTreeSet::from([name.to_owned()]);
    for prefix in prefixes(name) {
        let found = modules.resolver.find_in(prefix, order);
        if matches!(found, Found::File { .. } | Found::Namespace { .. }) {
            let rest = &name[prefix.len()..];
            let module = modules.module(prefix, &found);
            names.extend(module.names.iter().map(|module| format!("{module}{rest}")));
            break;
        }
    }
    names
}

/// How a name that the module itself binds, and that no import and no other name gives it, is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum OfItsOwn {
    /// As it is written too, for a rule may ask for it so (`name.setter`).
    AsWritten,
    /// By the module's name alone: a local `get` is none of what a rule asks for by another module's.
    ByItsModule,
}

/// Some names as a reason lists them.
fn listed(names: &BTreeSet<&String>) -> String {
    let each: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
    match each.as_slice() {
        [first @ .., _, _] if first.len() > 1 => {
            format!("{} and {} others", each[..2].join(", "), each.len() - 2)
        }
        all => all.join(" and "),
    }
}

//! The corpora a request names itself (`corpora`, plan 0686's task 82): what each name of its plan
//! stands for, by the ticket its host loaded it under (`load`) and the key of its content.
//!
//!   "corpora": {"c0": {"ticket": 7, "key": "2afd…"}}
//!
//! A host's requests may be answered by any of several links, and a rule may be carried into another
//! process. So nothing is asked of what a link was told earlier: a link that has not met a ticket
//! makes what it holds of it from the store (`cmd::loaded`), and a ticket is believed only with the
//! key of the corpus it names, for another process counts its tickets from 0 as this one does. A
//! request without `corpora` reads the corpora handed over by id (`corpus`), as before.
use std::collections::HashMap;
use std::sync::Arc;

use serde_json::Value;

use crate::cmd::loaded;
use crate::judge::{Corpora, Held, corpus_refs};

/// Why the corpora a request names are not there to judge on: what is wrong, in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unheld {
    /// The ticket names a corpus here, and not the one the rule was written over.
    OfAnotherProcess(String),
    /// No corpus has the ticket here.
    Released(String),
    /// The request does not say what a name of its plan stands for.
    Unread(String),
}

impl Unheld {
    pub fn words(&self) -> &str {
        match self {
            Unheld::OfAnotherProcess(why) | Unheld::Released(why) | Unheld::Unread(why) => why,
        }
    }
}

/// What a link holds of the corpora named by ticket: each made once, and let go with its ticket.
#[derive(Default)]
pub struct Named {
    held: HashMap<u64, Arc<Held>>,
}

impl Named {
    /// The corpora `request` names, by the names of its plan; `None` where it has no `corpora`.
    pub fn of(&mut self, request: &Value) -> Result<Option<Corpora>, Unheld> {
        self.let_go();
        let Some(given) = request.get("corpora") else {
            return Ok(None);
        };
        let unread = |why: String| Unheld::Unread(format!("{why} (`corpora`)"));
        let given = given
            .as_object()
            .ok_or_else(|| unread("the corpora of a request that are not an object".into()))?;
        let mut corpora = Corpora::new();
        for (name, of) in given {
            let (Some(ticket), Some(key)) = (of["ticket"].as_u64(), of["key"].as_str()) else {
                return Err(unread(format!(
                    "the corpus `{name}` without the ticket and the key its load answered"
                )));
            };
            corpora.insert(name.clone(), self.corpus(name, ticket, key)?);
        }
        match corpus_refs(&request["plan"])
            .into_iter()
            .find(|name| !corpora.contains_key(name))
        {
            Some(name) => Err(unread(format!(
                "the plan names the corpus `{name}`, and the request does not say which that is"
            ))),
            None => Ok(Some(corpora)),
        }
    }

    fn corpus(&mut self, name: &str, ticket: u64, key: &str) -> Result<Arc<Held>, Unheld> {
        let loaded = loaded::loaded(ticket).ok_or_else(|| {
            Unheld::Released(format!(
                "the corpus `{name}` is not held here: it was given back, or it was loaded in another process; load it in the process that judges"
            ))
        })?;
        if loaded.key() != key {
            return Err(Unheld::OfAnotherProcess(format!(
                "the corpus `{name}` is another one here than the rule was written over: it was loaded in another process; load it in the process that judges"
            )));
        }
        if let Some(held) = self.held.get(&ticket) {
            return Ok(Arc::clone(held));
        }
        let held = Arc::new(loaded.held().map_err(Unheld::Unread)?);
        self.held.insert(ticket, Arc::clone(&held));
        Ok(held)
    }

    /// Lets go of each corpus whose ticket its host gave back, to this link or to another.
    pub fn let_go(&mut self) {
        if !self.held.is_empty() {
            self.held
                .retain(|ticket, _| loaded::loaded(*ticket).is_some());
        }
    }

    /// How many corpora are held, for a test.
    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.held.len()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A text corpus loaded, as a request names it.
    fn named(root: &str, text: &str) -> Value {
        let request =
            json!({ "op": "load", "root": root, "options": {}, "texts": { "a.md": text } });
        let run = eess_kernel::Invocation::default();
        let said = loaded::load(&request, &run, &mut loaded::KeptParses::new());
        json!({ "ticket": said["ticket"], "key": said["key"] })
    }

    fn of(corpora: Value) -> Value {
        let names: Vec<Value> = corpora
            .as_object()
            .unwrap()
            .keys()
            .map(|name| json!({ "corpus": name }))
            .collect();
        json!({ "plan": { "chain": [{ "name": "links", "args": names }] }, "corpora": corpora })
    }

    /// A link makes what it judges on once for a corpus, and keeps none that its host gave back.
    #[test]
    fn a_corpus_is_held_once_and_let_go_with_its_ticket() {
        let mut held = Named::default();
        let (one, two) = (named("/held-1", "# 1\n"), named("/held-2", "# 2\n"));
        let corpora = held
            .of(&of(json!({ "c0": one, "c1": one, "c2": two })))
            .unwrap()
            .unwrap();
        assert_eq!((corpora.len(), held.count()), (3, 2));
        assert!(Arc::ptr_eq(&corpora["c0"], &corpora["c1"]));
        // Given back to another link: this one learns it from the store, at the next request it reads.
        loaded::release(&one);
        assert!(held.of(&json!({ "plan": {} })).unwrap().is_none());
        assert_eq!(held.count(), 1);
        loaded::release(&two);
        held.let_go();
        assert_eq!(held.count(), 0);
    }
}

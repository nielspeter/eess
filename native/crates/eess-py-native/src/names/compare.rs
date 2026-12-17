//! The names asked both ways (plan 0686, task 93): while the two stand beside each other, each question that a rule asks is
//! answered by both, and where they differ it is written to the file that `EESS_PY_NAMES_DIFFER` names. With
//! `EESS_PY_NAMES=walk` the walk's answer is the rule's. It goes with the older form.
use std::fmt::Debug;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;

use super::{Meant, OfItsOwn, Read};
use crate::facts::Resolution;
use crate::modules::Modules;

/// What a name was read from, for the other form to be asked too.
pub(crate) struct Origin {
    pub parts: Vec<String>,
    pub resolved: Resolution,
    pub file: PathBuf,
    pub own: OfItsOwn,
}

impl Origin {
    pub(crate) fn meant<'m, 'p>(&self, modules: &'m Modules<'p>) -> Option<Meant<'m, 'p>> {
        let read = Read {
            parts: &self.parts,
            resolved: &self.resolved,
        };
        Meant::of(read, &self.file, self.own, modules)
    }
}

fn differ() -> Option<&'static str> {
    static FILE: OnceLock<Option<String>> = OnceLock::new();
    FILE.get_or_init(|| std::env::var("EESS_PY_NAMES_DIFFER").ok())
        .as_deref()
}

fn walks() -> bool {
    static WALKS: OnceLock<bool> = OnceLock::new();
    *WALKS.get_or_init(|| std::env::var("EESS_PY_NAMES").is_ok_and(|form| form == "walk"))
}

/// Whether the older form is asked nothing.
pub(crate) fn walks_alone() -> bool {
    walks() && differ().is_none()
}

/// The answer to one question, `what`, by the older form (`old`) and by the walk.
pub(crate) fn both<T: Debug + PartialEq>(
    what: &str,
    origin: &Origin,
    old: impl FnOnce() -> T,
    walk: impl FnOnce() -> T,
) -> T {
    let Some(file) = differ() else {
        return if walks() { walk() } else { old() };
    };
    let (old, new) = (old(), walk());
    let opened = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(file);
    if let Ok(mut file) = opened {
        let line = if old == new {
            "1\n".to_owned()
        } else {
            let said = serde_json::json!({
                "what": what,
                "file": origin.file,
                "read": origin.parts.join("."),
                "scope": origin.resolved.scope,
                "old": format!("{old:?}"),
                "new": format!("{new:?}"),
            });
            format!("{said}\n")
        };
        // A comparison that cannot be written is seen by its missing lines.
        drop(file.write_all(line.as_bytes()));
    }
    if walks() { new } else { old }
}

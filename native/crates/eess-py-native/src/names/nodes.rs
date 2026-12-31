//! The nodes of a project's names (plan 0686, task 93): each thing the source writes a name by, told from every other and made
//! once, and what is kept of each.
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::walk::{ByOrder, Everywhere, Ground, Leads, Placed};
use super::ways::{Gap, Told, Word};
use super::{OfItsOwn, Read};
use crate::facts::Facts;
use crate::modules::Modules;
use crate::project;
use crate::resolve::Order;

/// A node, by its place among those of the project.
pub(super) type Id = u32;
pub(super) type FileId = u32;
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) enum Node {
    /// A name as a file reads it, by all that its ways are read from.
    Read {
        file: FileId,
        first: Word,
        told: Told,
    },
    /// A name of a module of the project, as others take it of the module, found by its name.
    OfAModule {
        file: FileId,
        module: Word,
        package: bool,
        first: Word,
    },
    /// What a dotted name is.
    Dotted(Word),
    /// A name that is itself and no other, by each name that it has.
    Itself(Vec<String>),
    /// The same, of what the body that reads it defines ([`To::OfItsBody`]).
    OfItsBody(Vec<String>),
    /// What is taken of another.
    Part(Id, Word),
}

/// The facts of a file: one that the project holds, or one that is read for what others take of it.
pub(super) enum Source {
    Held(Arc<Facts>),
    Read(std::sync::Arc<Facts>),
}

impl Deref for Source {
    type Target = Facts;

    fn deref(&self) -> &Facts {
        match self {
            Source::Held(facts) => facts,
            Source::Read(facts) => facts,
        }
    }
}

pub(super) struct File {
    pub path: PathBuf,
    /// `None` for a module that is not the project's, or has no facts.
    pub facts: Option<Source>,
}

/// What is kept of a project's names whatever a rule asks for, for every rule that is judged of it.
#[derive(Default)]
pub(crate) struct Kept {
    held: OnceCell<HashMap<PathBuf, Arc<Facts>>>,
    files: RefCell<Vec<Arc<File>>>,
    by_path: RefCell<HashMap<PathBuf, FileId>>,
    nodes: RefCell<Vec<Arc<Node>>>,
    ids: RefCell<HashMap<Arc<Node>, Id>>,
    pub(super) leads: ByOrder<Leads>,
    pub(super) placed: ByOrder<Placed>,
    /// Of each file, what is not known of its `*` imports.
    pub(super) stars: ByOrder<Vec<Vec<Gap>>>,
    pub(super) grounds: RefCell<HashMap<(Id, Order), Arc<Ground>>>,
    pub(super) everywhere: RefCell<HashMap<Id, Arc<Everywhere>>>,
}

impl Kept {
    /// How many answers it holds: its nodes and files, and what each node is and leads to, under each order.
    pub(crate) fn len(&self) -> usize {
        let nodes = self.nodes.borrow().len() + self.files.borrow().len();
        let walked = self.leads.borrow().len() + self.placed.borrow().len();
        let walked = walked + self.stars.borrow().len();
        let known = self.grounds.borrow().len() + self.everywhere.borrow().len();
        nodes + walked + known
    }

    pub(super) fn node(&self, id: Id) -> Option<Arc<Node>> {
        self.nodes.borrow().get(id as usize).cloned()
    }

    pub(super) fn id(&self, node: Node) -> Id {
        if let Some(id) = self.ids.borrow().get(&node) {
            return *id;
        }
        let (node, mut nodes) = (Arc::new(node), self.nodes.borrow_mut());
        let id = Id::try_from(nodes.len()).unwrap_or(Id::MAX);
        nodes.push(node.clone());
        self.ids.borrow_mut().insert(node, id);
        id
    }

    pub(super) fn dotted(&self, name: &str) -> Id {
        self.id(Node::Dotted(name.into()))
    }

    pub(super) fn file(&self, id: FileId) -> Option<Arc<File>> {
        self.files.borrow().get(id as usize).cloned()
    }

    pub(super) fn file_at(&self, path: &Path, modules: &Modules<'_>) -> FileId {
        if let Some(id) = self.by_path.borrow().get(path) {
            return *id;
        }
        let held = self.held.get_or_init(|| {
            let files = modules.project.files.iter();
            let held = files.filter_map(|file| match &file.read {
                project::Read::Facts(facts) => Some((file.absolute.clone(), Arc::clone(facts))),
                _ => None,
            });
            held.collect()
        });
        let facts = match held.get(path) {
            Some(facts) => Some(Source::Held(Arc::clone(facts))),
            None => modules.facts_at(path).map(Source::Read),
        };
        let mut files = self.files.borrow_mut();
        let id = FileId::try_from(files.len()).unwrap_or(FileId::MAX);
        let path = path.to_path_buf();
        self.by_path.borrow_mut().insert(path.clone(), id);
        files.push(Arc::new(File { path, facts }));
        id
    }

    /// The node of what is read in a file, taken of a name there part by part; `None` for no name.
    pub(super) fn read(&self, file: FileId, read: Read<'_>, own: OfItsOwn) -> Option<Id> {
        let (first, rest) = read.parts.split_first()?;
        let first = self.id(Node::Read {
            file,
            first: first.as_str().into(),
            told: Told::of(read.resolved, own),
        });
        Some(rest.iter().fold(first, |of, part| {
            self.id(Node::Part(of, part.as_str().into()))
        }))
    }
}

/// The node of what `read`, in the file at `file`, reads.
pub(super) fn node_of(
    read: Read<'_>,
    file: &Path,
    own: OfItsOwn,
    modules: &Modules<'_>,
) -> Option<Id> {
    let kept = &modules.names;
    kept.read(kept.file_at(file, modules), read, own)
}

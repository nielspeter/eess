//! `beFreeOfCycles`: the modules that import themselves by way of others (plan 0686, task 38). A module is the file
//! it is, by whatever path it is reached, and what each import loads is [`crate::modules`]'s to say
//! ([`crate::modules::Named::loads`]); here those are the links of one graph over the project's files.
//!
//! An import that leads back to its own module by links that are certain is found wrong. Where it leads back only by
//! one that is not known, whether it is on a cycle is not known either, so that link is a cause: a cycle that may be
//! there never passes.
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::PyVersion;
use crate::facts::{AllOp, Facts, Import};
use crate::imports::{self, Importing};
use crate::modules::{Depends, Either, Modules, Named, Place, Thing};
use crate::project::{self, PyFile, Read};
use crate::resolve::{ModuleOrigin, Order, first_name};
use crate::scopes::{Scope, ScopeKind};

mod reads;

use reads::Reading;

/// What the condition says of one place: a finding, or a cause.
#[derive(Debug)]
pub(crate) struct Said {
    pub at: Arc<Spot>,
    pub line: usize,
    pub message: String,
    pub cause: bool,
}

/// A file as a finding names it.
#[derive(Debug)]
pub(crate) struct Spot {
    /// Its path from the working directory, as a message says it.
    pub file: String,
    /// The module it is, or its path where it is none.
    pub element: String,
    /// Its path as it is read.
    absolute: PathBuf,
}

impl Spot {
    /// What a finding of this file names as its `file` ([`project::named`]).
    pub(crate) fn named(&self) -> String {
        project::named(&self.absolute)
    }
}

/// One place where a file imports another of the project's, or may.
#[derive(Debug)]
struct Link {
    at: Arc<Spot>,
    line: usize,
    written: String,
    /// Whether it is a read that counts as an import ([`reads`]), and no import.
    read: bool,
    /// Whether it is made only later: in a function, or lazily.
    later: bool,
    /// The files it depends on, in each way it can be read: one of these sets, and which is not known.
    ways: Vec<BTreeSet<usize>>,
    /// Whether it may depend on a file nobody can name.
    any: bool,
    /// Why which it is is not known, where it is not, and the line that says it: of a read that starts from an import that is not
    /// known, the import's.
    why: Option<(usize, String)>,
}

impl Link {
    fn new(at: &Arc<Spot>, line: usize, written: String) -> Link {
        Link {
            at: at.clone(),
            line,
            written,
            read: false,
            later: false,
            ways: Vec::new(),
            any: false,
            why: None,
        }
    }

    /// The files it depends on whichever way it is read.
    fn certain(&self) -> BTreeSet<usize> {
        let mut ways = self.ways.iter();
        let first = ways.next().cloned().unwrap_or_default();
        ways.fold(first, |all, way| all.intersection(way).copied().collect())
    }

    /// Every file it depends on one way or another.
    fn possible(&self) -> BTreeSet<usize> {
        self.ways.iter().flatten().copied().collect()
    }
}

/// One file of the project.
#[derive(Debug)]
struct Node {
    /// As a finding names it.
    path: String,
    /// Whether some import can name it: a file that is no module is imported by nothing.
    importable: bool,
    links: Vec<Link>,
    /// Why what it imports is not read, and the line that says so.
    unread: Option<(Arc<Spot>, usize, String)>,
}

/// The links of a module whose end is not known, each by its index.
type OpenLinks = Arc<Vec<usize>>;

/// The project's files and what each imports.
pub(crate) struct Cycles<'r, 'p> {
    modules: &'r Modules<'p>,
    /// Whether what a module imports only later, and not as it is loaded, is left out.
    ignoring_deferred: bool,
    /// The condition that ignores deferred imports, as the rule's host writes it.
    ignoring: String,
    nodes: Vec<Node>,
    index: BTreeMap<PathBuf, usize>,
    /// The files not walked that an import reaches, each still to be read.
    reached: VecDeque<(usize, Arc<Place>)>,
    /// What each file imports for certain, and what imports it.
    to: Vec<BTreeSet<usize>>,
    from: Vec<BTreeSet<usize>>,
    /// The cluster of files that lead to each other, certainly or perhaps, that each is in; and how many each holds.
    cluster: Vec<usize>,
    sizes: BTreeMap<usize, usize>,
    /// What [`Cycles::open`] answered.
    open: RefCell<BTreeMap<(usize, bool), OpenLinks>>,
}

impl<'r, 'p> Cycles<'r, 'p> {
    pub(crate) fn new(
        modules: &'r Modules<'p>,
        ignoring_deferred: bool,
        words: &eess_kernel::words::Words,
    ) -> Self {
        let project = modules.project;
        let mut graph = Cycles {
            modules,
            ignoring_deferred,
            ignoring: words.with_option("beFreeOfCycles", "ignoring", "deferred-imports"),
            nodes: Vec::new(),
            index: BTreeMap::new(),
            reached: VecDeque::new(),
            to: Vec::new(),
            from: Vec::new(),
            cluster: Vec::new(),
            sizes: BTreeMap::new(),
            open: RefCell::new(BTreeMap::new()),
        };
        // Every file the walk kept first, so that each is read once, as the walk read it.
        let at: Vec<usize> = project
            .files
            .iter()
            .map(|file| graph.node(&modules.place(&file.absolute, false)))
            .collect();
        graph.reached.clear();
        for (file, node) in project.files.iter().zip(at) {
            graph.read(file, node);
        }
        while let Some((node, place)) = graph.reached.pop_front() {
            graph.read_reached(node, &place);
        }
        graph.settle();
        graph
    }

    /// The node of the file at `place`: the source beside an extension, which is the module with it.
    fn node(&mut self, place: &Arc<Place>) -> usize {
        // A compiled module is named by the source beside it, where its imports are written.
        let source = self.modules.resolver.source_beside(&place.file);
        let file = source.clone().unwrap_or_else(|| place.file.clone());
        if let Some(node) = self.index.get(&file) {
            return *node;
        }
        let place = &source.map_or_else(|| place.clone(), |file| self.modules.place(&file, false));
        let node = self.nodes.len();
        self.nodes.push(Node {
            path: place.paths.first().map_or_else(
                || self.modules.shown(&place.file),
                |path| project::from_cwd(&self.modules.project.root, path),
            ),
            importable: !place.names.is_empty(),
            links: Vec::new(),
            unread: None,
        });
        self.index.insert(file, node);
        self.reached.push_back((node, place.clone()));
        node
    }

    fn spot(&self, file: &str, absolute: &Path) -> Arc<Spot> {
        let module = self.modules.resolver.module_of(absolute);
        Arc::new(Spot {
            file: file.to_owned(),
            element: module.map_or_else(|| file.to_owned(), |(module, _)| module),
            absolute: absolute.to_path_buf(),
        })
    }

    fn read(&mut self, file: &PyFile, node: usize) {
        let at = self.spot(&file.file, &file.absolute);
        match &file.read {
            Read::Facts(facts) => self.link(node, &at, facts),
            read => {
                let message = file.not_read(self.modules.words).unwrap_or_default();
                self.nodes[node].unread = Some((at, read.line(), message));
            }
        }
    }

    /// Reads a file the walk did not keep that an import reaches: what the project's `ignore` leaves out is judged by
    /// no rule, and a cycle goes through it all the same. A compiled one is never read, and taken to import none of
    /// the project's.
    fn read_reached(&mut self, node: usize, place: &Place) {
        let path = self.nodes[node].path.clone();
        let source = self.modules.resolver.source_beside(&place.file);
        let source = source.unwrap_or_else(|| place.file.clone());
        let first = place.paths.first();
        let absolute =
            first.map_or_else(|| source.clone(), |path| self.modules.under_the_root(path));
        let at = self.spot(&path, &absolute);
        // By its path under the root, which a link may lead to: by the file it is, it would be none of the project's.
        if let Some(facts) = self.modules.facts_at(&absolute) {
            self.link(node, &at, &facts);
        } else if source.extension().is_some_and(|suffix| suffix == "py") {
            let (line, message) = self.modules.why_no_facts(&absolute, &path);
            self.nodes[node].unread = Some((at, line, message));
        }
    }

    /// The links of the file `at`, whose facts are `facts`.
    fn link(&mut self, node: usize, at: &Arc<Spot>, facts: &Facts) {
        let mut known = Known::default();
        for importing in imports::importing(&at.absolute, facts, self.modules) {
            // What is imported for type checking alone never runs: it is how such a cycle is broken.
            let import = importing.import.as_ref();
            if import.is_some_and(|import| import.context.type_checking) {
                continue;
            }
            let later = self.runs_later(&importing, &at.absolute, facts);
            if self.ignoring_deferred && later {
                continue;
            }
            let mut link = Link::new(at, importing.line, importing.written.clone());
            link.later = later;
            match &importing.import {
                Some(import) => self.depend(&mut link, import),
                None => {
                    link.any = true;
                    link.why = Some((link.line, self.unnamed(&importing.written, later)));
                }
            }
            if let Some(statement) = importing.at {
                known.statements.insert(statement, link.why.clone());
            }
            if link.any || link.ways.iter().any(|way| !way.is_empty()) {
                self.nodes[node].links.push(link);
            }
        }
        self.link_reads(node, at, facts, known);
    }

    /// The links that the reads of the file `at` make ([`reads`]). What an import statement of the file leads to already, or an earlier
    /// read, is not said twice.
    fn link_reads(&mut self, node: usize, at: &Arc<Spot>, facts: &Facts, mut known: Known) {
        let ignoring = self.ignoring_deferred;
        let is_later = |scope: &str| is_in_a_function(&facts.scopes, scope);
        let made_later = |import: &Import| self.is_made_later(import, &at.absolute, facts);
        let made = (is_later, made_later);
        let readings = reads::through_imports(&at.absolute, facts, self.modules, made, ignoring);
        let mut leads = Leads::default();
        for link in &self.nodes[node].links {
            leads.add(link);
        }
        for reading in readings {
            let led = leads.by_then(reading.later);
            let link = self.read_link(at, facts, reading, &mut known, &led.certain);
            if !led.holds(&link) {
                leads.add(&link);
                self.nodes[node].links.push(link);
            }
        }
    }

    /// The link that `reading` makes: it depends on what each import it counts as does, but for the files that the module is `led` to
    /// for certain. `known`: the links of the imports that the reads of the file asked of.
    fn read_link(
        &mut self,
        at: &Arc<Spot>,
        facts: &Facts,
        reading: Reading<'_>,
        known: &mut Known,
        led: &BTreeSet<usize>,
    ) -> Link {
        let mut link = Link::new(at, reading.line, reading.written);
        (link.read, link.later) = (true, reading.later);
        link.ways.push(BTreeSet::new());
        let not_known = format!("what `{}` reads is not known", link.written);
        // A name that the module gives another value too may be that one.
        let mut doubt = reading.given.map(|name| {
            let why = format!(
                "{not_known}: this module gives `{name}` another value too; give that a name of its own"
            );
            (link.line, why)
        });
        // A read starts from what its import gives: where that is not known, nor is what is read, and the cause is the import's.
        for index in reading.by {
            let Some(import) = facts.imports.get(index) else {
                continue;
            };
            let statement = known.statements.entry(index).or_insert_with(|| {
                let mut link = Link::new(at, import.line, imports::statement(import));
                self.depend(&mut link, import);
                link.why
            });
            doubt = doubt.or_else(|| statement.clone());
        }
        for import in reading.counts_as {
            let key = (import.module.clone(), import.name.clone());
            let one = known.counted.entry(key).or_insert_with(|| {
                let mut one = Link::new(at, link.line, String::new());
                one.read = true;
                self.depend(&mut one, &import);
                one
            });
            doubt = doubt.or_else(|| {
                let (_, why) = one.why.as_ref()?;
                let why = why.replacen("what `` imports is not known", &not_known, 1);
                Some((link.line, why))
            });
            // What the module is led to already is no way of the read's own.
            let own = one.ways.iter().map(|way| way - led);
            let mut own: Vec<BTreeSet<usize>> = own.collect();
            if doubt.is_some() {
                own.push(BTreeSet::new());
            }
            link.ways = both(&link.ways, &own);
            link.any |= one.any;
            link.why = link.why.or_else(|| doubt.clone());
        }
        link
    }

    /// Why what `written` imports is not known, where no name says it, and what helps: a cycle is asked of the whole project,
    /// so leaving the module out of the rule does not.
    fn unnamed(&self, written: &str, later: bool) -> String {
        let ignoring = &self.ignoring;
        let else_ = match (later, self.ignoring_deferred) {
            (true, _) => format!(
                ", or ask with `{ignoring}`, which leaves out every import made in a function"
            ),
            (false, true) => {
                "; where it cannot be one, make it in a function, whose imports this rule leaves out"
                    .to_owned()
            }
            (false, false) => format!(
                "; where it cannot be one, make it in a function, and ask with `{ignoring}`, which leaves out every import made in one"
            ),
        };
        format!(
            "what `{written}` imports is not known: it imports a module by name when it runs, and a cycle goes through every module of the project, the rule's or not; write an import statement{else_}"
        )
    }

    /// Reads what `import` depends on into `link`, under each order of the roots.
    fn depend(&mut self, link: &mut Link, import: &Import) {
        let at = link.at.clone();
        let (readings, every) = self.modules.readings(&at.absolute, import);
        // One reason under every order is the reason. Where the orders have reasons of their own (bug 0927), or one has none (bug 0790),
        // which root comes first decides, as the import rules say it.
        let mut reasons = BTreeSet::new();
        for named in &readings {
            let (ways, any, why) = self.ways(named, link);
            link.ways.extend(ways);
            link.any |= any;
            reasons.insert(why);
        }
        let mut doubt = if reasons.len() > 1 {
            Some(format!(
                "what `{}` imports is not known: {}",
                link.written,
                imports::turns_on_the_roots(self.modules, &readings)
            ))
        } else {
            reasons.pop_first().flatten()
        };
        link.ways.sort();
        link.ways.dedup();
        if !every {
            // An order that is not tried may lead elsewhere, whatever each that is leads to.
            link.any = true;
            link.ways.push(BTreeSet::new());
            doubt = Some(format!(
                "what `{}` imports is not known: {}",
                link.written,
                imports::TOO_MANY
            ));
        }
        if link.ways.len() > 1 && doubt.is_none() {
            doubt = Some(format!(
                "what `{}` imports is not known: {}",
                link.written,
                imports::turns_on_the_roots(self.modules, &readings)
            ));
        }
        let doubt = doubt.filter(|_| link.any || link.ways.len() > 1);
        link.why = doubt.map(|why| (link.line, why));
    }

    /// The files that an import which names `named` depends on, in each way it can be read; whether it may depend on
    /// any other; and why which is not known.
    fn ways(&mut self, named: &Named, link: &Link) -> (Vec<BTreeSet<usize>>, bool, Option<String>) {
        let importing = link.at.absolute.as_path();
        let (mut certain, mut ways) = (BTreeSet::new(), Vec::new());
        let (mut any, mut why) = (false, None);
        for dependency in named.loads() {
            let (files, may_be_any) = self.files_of(dependency.thing, importing);
            any |= may_be_any;
            let doubtful = dependency.depends == Depends::Perhaps && !files.is_empty();
            if doubtful || may_be_any {
                why = why.or_else(|| match dependency.runs_only {
                    true => Some(self.cause(&link.written, dependency.thing, importing)),
                    false => self.why(named, link, dependency.thing),
                });
            }
            let one_of_two = !dependency.runs_only
                && named.takes_either().is_some()
                && matches!(dependency.thing, Thing::Module(_));
            if one_of_two {
                // The package or its module: the one is a way where the other is none of the project's files.
                ways.push(files);
            } else if doubtful {
                ways.extend(files.into_iter().map(|file| BTreeSet::from([file])));
                let bound_instead = named.star_takes_either(dependency.thing).is_some();
                ways.extend((bound_instead || may_be_none(dependency.thing)).then(BTreeSet::new));
            } else {
                certain.extend(files);
            }
        }
        if ways.is_empty() {
            ways.push(BTreeSet::new());
        }
        for way in &mut ways {
            way.extend(&certain);
        }
        (ways, any, why)
    }

    /// Why what an import depends on by `thing` is not known; `None` where the rest of what it names says that.
    fn why(&self, named: &Named, link: &Link, thing: &Thing) -> Option<String> {
        let written = &link.written;
        let either = named
            .takes_either()
            .or_else(|| named.star_takes_either(thing));
        match (either, thing) {
            (Some(either), Thing::Module(_)) => {
                let Either {
                    package, module, ..
                } = either;
                let instead = either.set.map_or_else(
                    || format!("`{package}` may bind that name to something else than its module `{module}`"),
                    |set| format!("{set}, so it may take that and not the module `{module}`"),
                );
                // An import of the package would be one more of what a read asks too early.
                let how = match link.read {
                    true => format!("write `from {module} import …` for what it takes of that"),
                    false => format!("import the module as `{module}`"),
                };
                Some(format!(
                    "what `{written}` imports is not known: {instead}; {how}, or give one of them another name"
                ))
            }
            (None, Thing::Module(module)) if module.is_known() => None,
            _ => Some(self.cause(written, thing, &link.at.absolute)),
        }
    }

    /// Why what an import names by `thing` is not known. An import that nothing holds leads to no file of the project unless one
    /// bears its name ([`Cycles::missing`]), so what bears it is named: what has the name's first part, or, where a folder of
    /// the path holds that part, the file that has the whole. A relative import is of the package its file is in, whatever other
    /// root is given.
    fn cause(&self, written: &str, thing: &Thing, importing: &Path) -> String {
        let names: &[String] = match thing {
            Thing::Unplaced {
                names,
                missing: true,
                ..
            } => names,
            _ => &[],
        };
        let bearer = names.first().and_then(|name| self.modules.bears(name));
        let bearer = bearer.or_else(|| {
            names.iter().find_map(|name| {
                let whole = self.modules.bearing(name, importing, &[]);
                let path = whole.iter().find_map(|place| place.paths.first())?;
                Some(self.modules.borne_whole(path, name))
            })
        });
        imports::cause(self.modules, written, thing, bearer.as_ref())
    }

    /// The project's files `thing` is, or may be where that is not known; and whether it may be any of them. What is
    /// installed, and the standard library, import none of the project's. A namespace package holds no code.
    fn files_of(&mut self, thing: &Thing, importing: &Path) -> (BTreeSet<usize>, bool) {
        let (places, any) = match thing {
            Thing::Module(module) => {
                let mut places = module.rivals.clone();
                if !module.namespace {
                    places.extend(module.places.iter().cloned());
                }
                let inside = module.replaced.as_ref().and_then(|package| {
                    module
                        .name
                        .strip_prefix(package.as_str())?
                        .strip_prefix('.')
                });
                places.extend(inside.iter().flat_map(|name| self.modules.bearers_of(name)));
                (places, false)
            }
            Thing::May { modules, .. } => {
                let places = modules.iter().flat_map(|module| module.places.clone());
                (places.collect(), false)
            }
            Thing::Perhaps {
                rivals, elsewhere, ..
            } => (rivals.iter().chain(elsewhere).cloned().collect(), false),
            Thing::Unplaced { names, .. } => self.missing(names, importing),
        };
        // What lies where the walk does not read may import any of the project's.
        let hidden = |place: &Arc<Place>| place.behind.is_some() || place.unread.is_some();
        let any = any || places.iter().any(hidden);
        let ours = |place: &&Arc<Place>| {
            !hidden(place)
                && (place.owner == Some(ModuleOrigin::Project) || !place.paths.is_empty())
        };
        let files = places.iter().filter(ours);
        (files.map(|place| self.node(place)).collect(), any)
    }

    /// The project's files that a module nobody finds may be, by the names it would have, and whether it may be a file
    /// that is not there yet, or not read, which may import any. One that is none of the project's, as far as its name
    /// says, is a package that is not installed, which imports none of it.
    fn missing(&self, names: &[String], importing: &Path) -> (Vec<Arc<Place>>, bool) {
        let modules = self.modules;
        let Some(name) = names.first().filter(|name| first_name(name) != "__main__") else {
            return (Vec::new(), true);
        };
        // Under a root nobody gave, or in a folder that a build gives its first name.
        let borne = |name: &String| modules.bearing(name, importing, &[]);
        let mut places: Vec<Arc<Place>> = names.iter().flat_map(borne).collect();
        places.extend(names.iter().flat_map(|name| modules.unread_bearing(name)));
        let over = std::iter::successors(Some(name.as_str()), |name| {
            name.rsplit_once('.').map(|(over, _)| over)
        });
        for over in over {
            let found = modules.resolver.found_in_any(over);
            let found = found.iter().filter(|found| !modules.is_empty(found));
            let found: Vec<_> = found.map(|found| modules.module(over, found)).collect();
            if !found.is_empty() {
                let ours = |place: &Arc<Place>| {
                    matches!(place.owner, None | Some(ModuleOrigin::Project))
                        || !place.paths.is_empty()
                };
                // A package of the project's own lacks it; a module that is no package holds none.
                let lacks = found
                    .iter()
                    .filter(|module| module.package || module.namespace);
                let any = lacks.flat_map(|module| &module.places).any(ours);
                return (places, any);
            }
            if over != name && !borne(&over.to_owned()).is_empty() {
                return (places, true);
            }
        }
        places.extend(
            names
                .iter()
                .filter_map(|name| name.split_once('.'))
                .flat_map(|(_, inside)| modules.renamed(inside, importing)),
        );
        (places, !modules.project.unreadable.is_empty())
    }

    /// Whether an import is made only later, and not as its module is loaded: in a function, or `lazy`, as it is written
    /// or by a literal `__lazy_modules__` above it (PEP 810, Python 3.15).
    fn runs_later(&self, importing: &Importing<'_>, file: &Path, facts: &Facts) -> bool {
        if let Some(scope) = importing.scope {
            return is_in_a_function(&facts.scopes, scope);
        }
        let import = importing.import.as_ref();
        import.is_some_and(|import| self.is_made_later(import, file, facts))
    }

    /// Whether the import statement `import` is.
    fn is_made_later(&self, import: &Import, file: &Path, facts: &Facts) -> bool {
        if import.context.function || import.lazy {
            return true;
        }
        if import.eager || self.modules.version < PyVersion::Py315 {
            return false;
        }
        // The module as `from m import x` and `import a.b` are asked of: `m`, and `a.b`.
        let module = || self.modules.resolve(file, import, Order::default()).module;
        lazily_imported(facts, import.line)
            .is_some_and(|listed| module().is_some_and(|module| listed.contains(module.as_str())))
    }

    /// Finds what leads to what, once every file is read.
    fn settle(&mut self) {
        let count = self.nodes.len();
        self.to = vec![BTreeSet::new(); count];
        self.from = vec![BTreeSet::new(); count];
        // One more node stands for the file nobody can name: what may import any leads to it, and it to each.
        let mut perhaps: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); count + 1];
        for (node, file) in self.nodes.iter().enumerate() {
            for link in &file.links {
                for to in link.certain() {
                    self.to[node].insert(to);
                    self.from[to].insert(node);
                }
                perhaps[node].extend(link.possible());
                if link.any {
                    perhaps[node].insert(count);
                }
            }
            if file.unread.is_some() {
                perhaps[node].insert(count);
            }
            if file.importable {
                perhaps[count].insert(node);
            }
        }
        self.cluster = clusters(&perhaps);
        for cluster in &self.cluster[..count] {
            *self.sizes.entry(*cluster).or_default() += 1;
        }
    }

    /// What the condition says of the module at `file`.
    pub(crate) fn judge(&self, file: &PyFile) -> Vec<Said> {
        let real = &self.modules.place(&file.absolute, false).file;
        let node = self.index.get(real).copied();
        // A file that no other leads to and back is on no cycle, whatever it imports.
        let Some(node) = node.filter(|node| self.sizes[&self.cluster[*node]] > 1) else {
            return Vec::new();
        };
        let (mut said, mut open) = (Vec::new(), false);
        let far = self.far_from(node);
        let links = self.nodes[node].links.iter();
        for link in links.filter(|link| link.at.file == file.file) {
            match self.leads_back(node, link, &far) {
                Some(to) => said.push(Said {
                    at: link.at.clone(),
                    line: link.line,
                    message: self.cycle(node, link, to, &far),
                    cause: false,
                }),
                None => open |= self.may_lead_back(node, link),
            }
        }
        if open {
            let mut causes = self.not_known(node, false);
            if causes.is_empty() {
                // Each link on the way leads back to its own module whichever way it is read, and not each way to this
                // one: what is certain of them is not of it.
                causes = self.not_known(node, true);
            }
            said.extend(causes);
        }
        said
    }

    /// How many links each file is from `node`, by certain ones; `UNSEEN` for one that does not lead there.
    fn far_from(&self, node: usize) -> Vec<usize> {
        let mut far = vec![UNSEEN; self.nodes.len()];
        far[node] = 0;
        let mut queue = VecDeque::from([node]);
        while let Some(near) = queue.pop_front() {
            for from in &self.from[near] {
                if far[*from] == UNSEEN {
                    far[*from] = far[near] + 1;
                    queue.push_back(*from);
                }
            }
        }
        far
    }

    /// The file by which `link`, of `node`, leads back to it, where it does whichever way it is read: the first by its
    /// path of several. `far`: how far each file is from `node`.
    fn leads_back(&self, node: usize, link: &Link, far: &[usize]) -> Option<usize> {
        let back = |to: &&usize| **to != node && far[**to] != UNSEEN;
        let every = link.ways.iter().all(|way| way.iter().any(|to| back(&to)));
        let to = link.ways.iter().flatten().filter(back);
        let first = to.min_by_key(|to| &self.nodes[**to].path).copied();
        first.filter(|_| every)
    }

    /// Whether `link`, of `node`, may lead back to it: one that may be any file does, where another file is in the node's
    /// cluster, and [`Cycles::judge`] asks of no other node.
    fn may_lead_back(&self, node: usize, link: &Link) -> bool {
        let same = |to: &usize| *to != node && self.cluster[*to] == self.cluster[node];
        link.any || link.possible().iter().any(same)
    }

    /// The links of `node` that are not known and may lead back to it, each by its place among them; `decided`: those
    /// too that lead back whichever way they are read.
    fn open(&self, node: usize, decided: bool) -> Arc<Vec<usize>> {
        let key = (node, decided);
        if let Some(open) = self.open.borrow().get(&key) {
            return open.clone();
        }
        let links = &self.nodes[node].links;
        let is_open = |link: &Link| link.why.is_some() && self.may_lead_back(node, link);
        let mut open: Vec<usize> = (0..links.len()).filter(|at| is_open(&links[*at])).collect();
        if !decided && !open.is_empty() {
            let far = self.far_from(node);
            open.retain(|at| self.leads_back(node, &links[*at], &far).is_none());
        }
        let open = Arc::new(open);
        self.open.borrow_mut().insert(key, open.clone());
        open
    }

    /// What leaves open whether `node` is on a cycle: each link that is not known, of it and of each file it leads to
    /// for certain, that may lead back; and each of those files that is not read. `decided`: [`Cycles::open`]'s.
    fn not_known(&self, node: usize, decided: bool) -> Vec<Said> {
        let (mut met, mut queue) = (vec![false; self.nodes.len()], VecDeque::from([node]));
        met[node] = true;
        let mut said = Vec::new();
        while let Some(at) = queue.pop_front() {
            let file = &self.nodes[at];
            for link in self.open(at, decided).iter().map(|link| &file.links[*link]) {
                let (line, message) = link.why.clone().unwrap_or_default();
                said.push(Said {
                    at: link.at.clone(),
                    line,
                    message,
                    cause: true,
                });
            }
            if let Some((at, line, message)) = &file.unread {
                said.push(Said {
                    at: at.clone(),
                    line: *line,
                    message: message.clone(),
                    cause: true,
                });
            }
            for to in &self.to[at] {
                if !met[*to] && self.cluster[*to] == self.cluster[node] {
                    met[*to] = true;
                    queue.push_back(*to);
                }
            }
        }
        said
    }

    /// What a finding says of `link`, of `node`, which leads back to it by `to`: the shortest way, the first by its
    /// files of several, each file with the line that imports the next.
    fn cycle(&self, node: usize, link: &Link, to: usize, far: &[usize]) -> String {
        let mut steps = vec![format!("`{}:{}`", link.at.file, link.line)];
        let mut at = to;
        while at != node {
            let nearest = self.to[at].iter().copied();
            let next = nearest
                .min_by_key(|to| (far[*to], &self.nodes[*to].path))
                .unwrap_or(node);
            let links = self.nodes[at].links.iter();
            let line = links
                .filter(|link| link.certain().contains(&next))
                .map(|link| link.line)
                .min();
            steps.push(format!(
                "`{}:{}`",
                self.nodes[at].path,
                line.unwrap_or_default()
            ));
            at = next;
        }
        steps.push(format!("`{}`", link.at.file));
        format!(
            "{}`{}` is in an import cycle: {}",
            if link.read { "the read of " } else { "" },
            link.written,
            steps.join(" → ")
        )
    }
}

/// What the reads of one file ask of its imports, each worked out once.
#[derive(Default)]
struct Known {
    /// Why what an import statement imports is not known, where it is not, by its index in the facts.
    statements: BTreeMap<usize, Option<(usize, String)>>,
    /// The link of an import that a read counts as, by its module and what it takes of it: written as nothing, for each read says it in its own words.
    counted: BTreeMap<(Option<String>, Option<String>), Link>,
}

/// What the links of a file lead to so far: for certain, one way or another, and whether to a file nobody can name.
#[derive(Default)]
struct Led {
    certain: BTreeSet<usize>,
    possible: BTreeSet<usize>,
    any: bool,
}

/// What the links of a file lead to so far, for a read made while its module loads and for one made later.
#[derive(Default)]
struct Leads {
    /// By the imports and the reads made while the module loads: one that a function makes has loaded nothing by then.
    loading: Led,
    every: Led,
}

impl Leads {
    fn add(&mut self, link: &Link) {
        self.every.add(link);
        if !link.later {
            self.loading.add(link);
        }
    }

    fn by_then(&self, later: bool) -> &Led {
        if later { &self.every } else { &self.loading }
    }
}

impl Led {
    fn add(&mut self, link: &Link) {
        self.certain.extend(link.certain());
        self.possible.extend(link.possible());
        self.any |= link.any;
    }

    /// Whether `link` leads nowhere else.
    fn holds(&self, link: &Link) -> bool {
        link.certain().is_subset(&self.certain)
            && link.possible().is_subset(&self.possible)
            && (self.any || !link.any)
    }
}

/// Each way in which what depends both on what is `one` way and on what is `other` can be read, once.
fn both(one: &[BTreeSet<usize>], other: &[BTreeSet<usize>]) -> Vec<BTreeSet<usize>> {
    let ways = one
        .iter()
        .flat_map(|way| other.iter().map(move |also| way | also));
    ways.collect::<BTreeSet<_>>().into_iter().collect()
}

/// What a walk of the files has not met.
const UNSEEN: usize = usize::MAX;

/// Whether what may be one of some files of the project may be none of them too: what is installed, which one of them
/// bears the name of, a name of an installed package, and what a `*` import does not take.
fn may_be_none(thing: &Thing) -> bool {
    match thing {
        Thing::Module(module) => !module.rivals.is_empty(),
        Thing::Perhaps { owner, .. } => *owner != Some(ModuleOrigin::Project),
        Thing::May { .. } => true,
        Thing::Unplaced { .. } => true,
    }
}

/// The modules a literal `__lazy_modules__` lists at `line`; `None` where it lists none, or is not read.
fn lazily_imported(facts: &Facts, line: usize) -> Option<BTreeSet<&str>> {
    let mut listed = None;
    for change in facts
        .lazy_modules
        .iter()
        .take_while(|change| change.line < line)
    {
        let names = change.names.as_ref()?.iter().map(String::as_str);
        match change.op {
            AllOp::Assign => listed = Some(names.collect()),
            // One that is not read gives no names, above.
            AllOp::AugAdd | AllOp::Extend | AllOp::Append | AllOp::Other => {
                listed.get_or_insert_with(BTreeSet::new).extend(names);
            }
        }
    }
    listed
}

/// Whether what is written in the scope at `path` (`top/outer/inner`) runs only when a function is called: whatever
/// scope of that path it is, one of those around it is a function's or a lambda's. A comprehension's and a generator
/// expression's is read as running where it stands.
fn is_in_a_function(top: &Scope, path: &str) -> bool {
    let mut at: Vec<(&Scope, bool)> = vec![(top, false)];
    for name in path.split('/').skip(1) {
        let inside = at.iter().flat_map(|(scope, later)| {
            let named = scope.children.iter().filter(|inner| inner.name == name);
            named.map(|inner| {
                let plain = inner.name.trim_matches(['<', '>']);
                let comprehension = plain.ends_with("comp") || plain == "genexpr";
                (
                    inner,
                    *later || inner.kind == ScopeKind::Function && !comprehension,
                )
            })
        });
        at = inside.collect();
    }
    !at.is_empty() && at.iter().all(|(_, later)| *later)
}

/// The cluster each node is in: the nodes that lead to each other by `to`, by the last of them found (Tarjan's walk,
/// kept on a list of its own, for a project's chain of imports is as long as it likes).
fn clusters(to: &[BTreeSet<usize>]) -> Vec<usize> {
    let (mut order, mut low) = (vec![UNSEEN; to.len()], vec![0; to.len()]);
    let mut cluster = vec![UNSEEN; to.len()];
    let (mut open, mut next) = (Vec::new(), 0);
    for start in 0..to.len() {
        if order[start] != UNSEEN {
            continue;
        }
        let mut walk = vec![(start, to[start].iter())];
        order[start] = next;
        low[start] = next;
        next += 1;
        open.push(start);
        while let Some((at, inside)) = walk.last_mut() {
            let at = *at;
            let Some(&to_here) = inside.next() else {
                walk.pop();
                if let Some((over, _)) = walk.last() {
                    low[*over] = low[*over].min(low[at]);
                }
                if low[at] == order[at] {
                    while let Some(member) = open.pop() {
                        cluster[member] = at;
                        if member == at {
                            break;
                        }
                    }
                }
                continue;
            };
            if order[to_here] == UNSEEN {
                order[to_here] = next;
                low[to_here] = next;
                next += 1;
                open.push(to_here);
                walk.push((to_here, to[to_here].iter()));
            } else if cluster[to_here] == UNSEEN {
                low[at] = low[at].min(order[to_here]);
            }
        }
    }
    cluster
}

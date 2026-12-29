//! Is an export used outside its file? Answered by resolving names across files: every import,
//! re-export, namespace member and import type is followed to the declaration it names.
//! No type checker, and no search of the project per export.
use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::project::{self, Project};
use crate::reader::{self, Facts, Matchers};

#[derive(Serialize)]
pub struct Verdict {
    pub file: String,
    pub name: String,
    /// `None` when the name could not be followed to a declaration in the program.
    pub used: Option<bool>,
    /// Where a finding about it is anchored: the export's own line in this file.
    pub line: u32,
    /// The name the declaration itself carries, where it has one.
    pub declared: Option<String>,
}

#[derive(PartialEq, Eq, Hash, Clone, Copy)]
enum Decl {
    Symbol(usize, u32),
    Module(usize),
    /// A file's `export default` of something with no name.
    Default(usize),
    /// A file's `export default <expression>`.
    Expression(usize),
    /// A member of the namespace a file exports as `export =` (finding 5792): referred to by a
    /// member read, never by an import or re-export of its name.
    Member(usize, u32),
    /// A CommonJS module's export, by its place among the file's (finding 5826).
    CommonJs(usize, usize),
    /// The value a CommonJS module assigns `module.exports`: referred to by each whole-value
    /// binding of the module in another file (finding 5857).
    Assigned(usize),
    /// A file's export of a whole module (`export * as N from`, an export of a namespace import),
    /// by its place among the file's exports: referred to by each import, re-export or member read
    /// of its name (eess bug 0671).
    Whole(usize, usize),
}

/// A file of the program: one the project holds, read with the project (its facts shared, its
/// edges the module's), or one the project reaches outside itself, read here (finding 4650).
enum Source<'p> {
    Held(&'p project::File),
    Read(Box<Facts>),
}

impl Source<'_> {
    fn facts(&self) -> &Facts {
        match self {
            Source::Held(file) => &file.facts,
            Source::Read(facts) => facts,
        }
    }
}

struct Program<'p> {
    files: Vec<Source<'p>>,
    index: HashMap<String, usize>,
    /// Per file: a specifier in a mode -> the file it resolves to, where that file is in the
    /// program (finding 5747: one specifier names two files where its imports' modes differ).
    targets: Vec<HashMap<(String, project::Mode), usize>>,
    /// The project's module resolution: what a file read here resolves its imports' modes by.
    resolution: crate::tsconfig::Resolution,
    /// Per file: the mode its import declarations are resolved in ([`project::file_mode`]).
    modes: Vec<project::Mode>,
    /// A default import of a CommonJS module is its whole value (finding 5826).
    synthetic_default: bool,
    /// `noLib`: no global `Object` refers to an `Object.defineProperty(exports, …)` export.
    no_lib: bool,
}

/// How a file uses a specifier, which gives the mode it is resolved in.
#[derive(Clone, Copy)]
enum Use {
    /// An import or re-export declaration, with the mode its `resolution-mode` attribute names
    /// (finding 5749).
    Declaration(Option<project::Mode>),
    /// An `import x = require()` (finding 5766).
    Require,
    /// An import type's member, with the mode its `resolution-mode` attribute names.
    Type(Option<project::Mode>),
    /// A member read of an `import()` call's value.
    Member,
    /// A name bound to a module's namespace (`await import()`, or typed as an import type's
    /// module): the file's first `import()` call of it, else its first edge of it.
    Call,
    /// A module handed on, by whichever edge names it first.
    Any,
}

/// Each edge of a file that names `specifier`: its kind and the mode it is resolved in.
fn edge_modes(
    source: &Source,
    specifier: &str,
    resolution: crate::tsconfig::Resolution,
    file: project::Mode,
) -> Vec<(&'static str, project::Mode)> {
    match source {
        Source::Held(file) => file
            .edges
            .iter()
            .filter(|e| e.specifier == specifier)
            .map(|e| (e.kind, e.mode))
            .collect(),
        Source::Read(facts) => facts
            .edges
            .iter()
            .filter(|e| e.specifier == specifier)
            .map(|e| {
                (
                    e.kind,
                    project::Mode::of(e.kind, e.written_mode, resolution, file),
                )
            })
            .collect(),
    }
}

/// How an import binding uses its specifier: as an `import x = require()`, or a declaration.
fn binding_use(binding: &reader::ImportBinding) -> Use {
    if binding.require {
        Use::Require
    } else {
        Use::Declaration(binding.written_mode)
    }
}

/// The mode a file's `use` of `specifier` is resolved in (finding 5747): a declaration's, an
/// import type's and a call's as their form and attribute give it; a bound namespace's and a
/// module handed on as the edge that names it gives it.
fn mode_of(
    source: &Source,
    specifier: &str,
    use_: Use,
    resolution: crate::tsconfig::Resolution,
    file: project::Mode,
) -> project::Mode {
    let of = |kind: &str, written| project::Mode::of(kind, written, resolution, file);
    match use_ {
        Use::Declaration(written) => of("import", written),
        Use::Require => of("require", None),
        Use::Type(written) => of("type-expression", written),
        Use::Member => of("dynamic", None),
        Use::Call | Use::Any => {
            let edges = edge_modes(source, specifier, resolution, file);
            let call = matches!(use_, Use::Call);
            edges
                .iter()
                .find(|(kind, _)| !call || *kind == "dynamic")
                .or_else(|| edges.first())
                .map_or_else(
                    || of(if call { "dynamic" } else { "import" }, None),
                    |(_, mode)| *mode,
                )
        }
    }
}

impl Program<'_> {
    fn facts(&self, file: usize) -> &Facts {
        self.files[file].facts()
    }
    fn target(&self, file: usize, specifier: &str, use_: Use) -> Option<usize> {
        let mode = mode_of(
            &self.files[file],
            specifier,
            use_,
            self.resolution,
            self.modes[file],
        );
        self.targets[file]
            .get(&(specifier.to_string(), mode))
            .copied()
    }
    /// The module a declaration's members are read from: a module, the module an
    /// `import x = require()` binds (finding 5766), or the one an `import M = r.N` names (finding
    /// 5791).
    fn module_of(&self, decl: Decl) -> Option<usize> {
        self.module_at(decl, 0)
    }
    fn module_at(&self, decl: Decl, depth: u32) -> Option<usize> {
        match decl {
            Decl::Module(module) => Some(module),
            Decl::Symbol(file, symbol) => {
                let facts = self.facts(file);
                if let Some(binding) = facts
                    .import_bindings
                    .iter()
                    .find(|b| b.symbol == symbol && b.require)
                {
                    return self.target(file, &binding.specifier, Use::Require);
                }
                let (_, root, path) = facts.entity_aliases.iter().find(|(a, ..)| *a == symbol)?;
                if depth > 32 {
                    return None;
                }
                let mut current = self.start_of(file, *root)?;
                for member in path {
                    let module = self.module_at(current, depth + 1)?;
                    current = self.resolve(module, member, 0)?;
                }
                self.module_at(current, depth + 1)
            }
            _ => None,
        }
    }
    /// What a name of file `x` a member read starts from is: an import's module or declaration, the
    /// module of a name bound to `await import()`, of one annotated with an imported alias of a
    /// module (finding 5778), or an `import M = r.N` (its module: [`Program::module_of`]).
    fn start_of(&self, x: usize, symbol: u32) -> Option<Decl> {
        let facts = self.facts(x);
        if let Some(binding) = facts.import_bindings.iter().find(|b| b.symbol == symbol) {
            let target = self.target(x, &binding.specifier, binding_use(binding))?;
            return if binding.namespace || (binding.imported.is_none() && self.synthetic(target)) {
                Some(Decl::Module(target))
            } else {
                self.resolve(target, binding.imported.as_deref().unwrap_or("default"), 0)
            };
        }
        if let Some((_, specifier)) = facts.dynamic_namespaces.iter().find(|(s, _)| *s == symbol) {
            // A name bound to what `await import('s')` gives is that module's namespace.
            return self.target(x, specifier, Use::Call).map(Decl::Module);
        }
        if let Some((_, import)) = facts.typed_by_import.iter().find(|(s, _)| *s == symbol) {
            return self.alias_module(x, *import).map(Decl::Module);
        }
        facts
            .entity_aliases
            .iter()
            .any(|(a, ..)| *a == symbol)
            .then_some(Decl::Symbol(x, symbol))
    }
    /// The exported alias of a whole module an import of file `x` names, where it names one:
    /// the alias's file, symbol, the specifier it is of, and its line.
    fn imported_alias(&self, x: usize, import: u32) -> Option<(usize, u32, &str, u32)> {
        let binding = self
            .facts(x)
            .import_bindings
            .iter()
            .find(|b| b.symbol == import)?;
        let target = self.target(x, &binding.specifier, binding_use(binding))?;
        let Decl::Symbol(file, symbol) =
            self.resolve(target, binding.imported.as_deref().unwrap_or("default"), 0)?
        else {
            return None;
        };
        self.facts(file)
            .exported_module_aliases
            .iter()
            .find(|(alias, ..)| *alias == symbol)
            .map(|(_, source, line)| (file, symbol, source.as_str(), *line))
    }
    /// Whether a default import of `target` is the module's whole value: a CommonJS module with no
    /// `__esModule` export, where the options allow a synthetic default (`canHaveSyntheticDefault`,
    /// finding 5826; under `node16` and `nodenext` alike, ts-morph's files carry no module format of
    /// their own: finding 5857).
    fn synthetic(&self, target: usize) -> bool {
        let facts = self.facts(target);
        let commonjs = &facts.commonjs;
        self.synthetic_default
            && (!commonjs.is_empty() || facts.commonjs_required.is_some())
            && !commonjs.iter().any(|e| e.name == "__esModule")
    }
    /// Whether a member read of a `require()` in a JavaScript file refers to `decl`: a CommonJS
    /// export written `exports.a = v`, `v` no alias (finding 5826; measured: an ES module's export
    /// and an alias's are not).
    fn required(&self, decl: Decl) -> bool {
        matches!(decl, Decl::CommonJs(file, at)
            if self.facts(file).commonjs.get(at).is_some_and(|e| matches!(e.form,
                reader::CommonJsForm::Property | reader::CommonJsForm::Static { .. })))
    }
    /// Whether an import or re-export of `decl`'s name refers to it: not a member of what
    /// `module.exports` assigns (an expando, a static), nor a name read through
    /// `module.exports = require()` (finding 5857).
    fn named(&self, target: usize, name: &str, decl: Decl) -> bool {
        let member = matches!(decl, Decl::CommonJs(file, at)
            if self.facts(file).commonjs.get(at).is_some_and(|e| matches!(e.form,
                reader::CommonJsForm::Expando | reader::CommonJsForm::Static { .. })));
        !member && !self.through_required(target, name)
    }
    /// Whether `file` answers `name` only through its `module.exports = require()` (finding 5857).
    fn through_required(&self, file: usize, name: &str) -> bool {
        let facts = self.facts(file);
        facts.commonjs_required.is_some()
            && !facts.exports.iter().any(|e| e.name == name)
            && !facts.commonjs.iter().any(|e| e.name == name)
    }
    /// What a member read `name` of `module` refers to: through `module.exports = require()`, only
    /// what a `require()`'s member reads (finding 5857).
    fn member(&self, module: usize, name: &str) -> Option<Decl> {
        let decl = self.resolve(module, name, 0);
        if self.through_required(module, name) {
            decl.filter(|d| self.required(*d))
        } else {
            decl
        }
    }
    /// The module an imported alias of one names (finding 5778).
    fn alias_module(&self, x: usize, import: u32) -> Option<usize> {
        let (file, _, source, _) = self.imported_alias(x, import)?;
        self.target(file, source, Use::Type(None))
    }
    fn resolve(&self, file: usize, name: &str, depth: u32) -> Option<Decl> {
        if depth > 32 {
            return None;
        }
        let facts = self.facts(file);
        if let Some(export) = facts.exports.iter().find(|e| e.name == name) {
            if let Some(symbol) = export.local {
                // A local that is itself an import is followed to where it comes from; an
                // `import x = require()` is a declaration of its own, as stock finds it (its
                // members are the module's: [`Program::module_of`]).
                if let Some(binding) = facts
                    .import_bindings
                    .iter()
                    .find(|b| b.symbol == symbol && !b.require)
                {
                    let target = self.target(file, &binding.specifier, binding_use(binding))?;
                    return if binding.namespace {
                        Some(Decl::Module(target))
                    } else {
                        self.resolve(
                            target,
                            binding.imported.as_deref().unwrap_or("default"),
                            depth + 1,
                        )
                    };
                }
                return Some(Decl::Symbol(file, symbol));
            }
            let Some(from) = export.from.as_deref() else {
                return Some(if export.imported.is_some() {
                    Decl::Expression(file)
                } else {
                    Decl::Default(file)
                });
            };
            let target = self.target(file, from, Use::Declaration(export.written_mode))?;
            return match export.imported.as_deref() {
                Some("*") => Some(Decl::Module(target)),
                Some(imported) => self.resolve(target, imported, depth + 1),
                None => None,
            };
        }
        // A CommonJS module's export (finding 5826).
        if let Some(at) = facts.commonjs.iter().position(|e| e.name == name) {
            return Some(Decl::CommonJs(file, at));
        }
        if name == "default" {
            return None;
        }
        // A JSDoc type a JavaScript module exports: stock asks the references of its tag, which
        // finds none, so it is unused wherever it is read (finding 5793).
        if facts.typedefs.iter().any(|(n, _)| n == name) {
            return Some(Decl::Expression(file));
        }
        // A member of the namespace the file exports as `export =` (finding 5792).
        if let Some((_, symbol, _)) = facts.assigned_members.iter().find(|(n, ..)| n == name) {
            return Some(Decl::Member(file, *symbol));
        }
        // `module.exports = require('s')`: `s`'s (finding 5857).
        if let Some(source) = &facts.commonjs_required {
            return self
                .target(file, source, Use::Require)
                .and_then(|target| self.resolve(target, name, depth + 1));
        }
        facts
            .exports
            .iter()
            .filter(|e| e.name == "*")
            .filter_map(|e| self.target(file, e.from.as_deref()?, Use::Declaration(e.written_mode)))
            .find_map(|target| self.resolve(target, name, depth + 1))
    }
    /// The export that makes `name` of `file` a whole module ([`Decl::Whole`]), followed through
    /// imports and re-exports as [`Program::resolve`] follows them; `None` where the name is no
    /// whole module.
    fn whole(&self, file: usize, name: &str, depth: u32) -> Option<Decl> {
        if depth > 32 {
            return None;
        }
        let facts = self.facts(file);
        if let Some(at) = facts.exports.iter().position(|e| e.name == name) {
            let export = &facts.exports[at];
            if let Some(symbol) = export.local {
                let binding = facts
                    .import_bindings
                    .iter()
                    .find(|b| b.symbol == symbol && !b.require)?;
                if binding.namespace {
                    return Some(Decl::Whole(file, at));
                }
                let target = self.target(file, &binding.specifier, binding_use(binding))?;
                return self.whole(
                    target,
                    binding.imported.as_deref().unwrap_or("default"),
                    depth + 1,
                );
            }
            let from = export.from.as_deref()?;
            return match export.imported.as_deref() {
                Some("*") => Some(Decl::Whole(file, at)),
                Some(imported) => {
                    let target = self.target(file, from, Use::Declaration(export.written_mode))?;
                    self.whole(target, imported, depth + 1)
                }
                None => None,
            };
        }
        if name == "default" || facts.commonjs.iter().any(|e| e.name == name) {
            return None;
        }
        if facts.typedefs.iter().any(|(n, _)| n == name)
            || facts.assigned_members.iter().any(|(n, ..)| n == name)
        {
            return None;
        }
        if let Some(source) = &facts.commonjs_required {
            return self
                .target(file, source, Use::Require)
                .and_then(|target| self.whole(target, name, depth + 1));
        }
        // The star [`Program::resolve`] takes the name from.
        facts
            .exports
            .iter()
            .filter(|e| e.name == "*")
            .filter_map(|e| self.target(file, e.from.as_deref()?, Use::Declaration(e.written_mode)))
            .find(|&target| self.resolve(target, name, 0).is_some())
            .and_then(|target| self.whole(target, name, depth + 1))
    }
    /// Notes what an import, re-export or member read of `name` of `target` refers to: what the
    /// name resolves to (`decl`) and, where that is a whole module, the export that makes it one
    /// ([`Decl::Whole`]).
    fn note_named(
        &self,
        target: usize,
        name: &str,
        decl: Option<Decl>,
        note: &mut dyn FnMut(Option<Decl>),
    ) {
        note(decl);
        if let Some(Decl::Module(_)) = decl {
            note(self.whole(target, name, 0));
        }
    }
    /// The names a file exports, each with the line that carries it in THAT file: a name an
    /// `export *` forwards is anchored at the star.
    fn names(&self, file: usize, seen: &mut HashSet<usize>, out: &mut Vec<(String, u32)>) {
        if !seen.insert(file) {
            return;
        }
        // A forwarded name is anchored at the file's FIRST `export *`, whichever star carries it.
        let first_star = self
            .facts(file)
            .exports
            .iter()
            .find(|e| e.name == "*")
            .map(|e| e.line);
        for export in &self.facts(file).exports {
            if export.name == "*" {
                if let Some(target) = export
                    .from
                    .as_deref()
                    .and_then(|s| self.target(file, s, Use::Declaration(export.written_mode)))
                {
                    let mut forwarded = Vec::new();
                    self.names(target, seen, &mut forwarded);
                    let anchor = first_star.unwrap_or(export.line);
                    out.extend(
                        forwarded
                            .into_iter()
                            .filter(|(n, _)| n != "default")
                            .map(|(n, _)| (n, anchor)),
                    );
                }
            } else {
                out.push((export.name.clone(), export.line));
            }
        }
        // A CommonJS module's exports, in the binder's order (finding 5826); an `export *` of it
        // forwards none of what `module.exports` assigns (finding 5857: stock forwards `export=`).
        let forwarded = seen.len() > 1;
        out.extend(
            self.facts(file)
                .commonjs
                .iter()
                .filter(|e| {
                    !forwarded
                        || !matches!(
                            e.form,
                            reader::CommonJsForm::Expando | reader::CommonJsForm::Static { .. }
                        )
                })
                .map(|e| (e.name.clone(), e.line)),
        );
        // A JavaScript module's JSDoc types, bound after its declarations (finding 5793).
        out.extend(self.facts(file).typedefs.iter().cloned());
        // The members of the namespace it exports as `export =` (finding 5792).
        out.extend(
            self.facts(file)
                .assigned_members
                .iter()
                .map(|(name, _, line)| (name.clone(), *line)),
        );
    }
}

/// What [`analyze`] answers of a project, and why `noUnusedExports()` cannot be judged over it,
/// where it cannot ([`undecided`]).
pub struct Analysis {
    pub verdicts: Vec<Verdict>,
    pub undecided: Option<String>,
}

/// The project's [`Analysis`], worked out once and kept with the project.
pub fn of(project: &Project) -> &Analysis {
    project.exports.get_or_init(|| {
        let program = program_of(project);
        let verdicts = verdicts(project, &program);
        let undecided = undecided_of(&program, &verdicts);
        Analysis {
            verdicts,
            undecided,
        }
    })
}

/// Why `noUnusedExports()` cannot be judged over the project, where it cannot: a module whose
/// value one of its files hands where only the type checker follows it (stored in an object,
/// returned, passed on, held as a promise, a name bound to it read as a value, an alias of its type
/// exported), and an export of it this analysis finds unused is read as a member in a file the
/// value reaches (that file, or one that imports it, directly or not), where that read may go
/// through the value (eess-ts asks `findReferencesAsNodes`, which follows it; finding 3851). An
/// export no such file reads as a member is unused whatever holds its module.
pub fn undecided(project: &Project) -> Option<String> {
    of(project).undecided.clone()
}

fn undecided_of(program: &Program, verdicts: &[Verdict]) -> Option<String> {
    let mut unused: HashMap<usize, Vec<&str>> = HashMap::new();
    for verdict in verdicts.iter().filter(|v| v.used == Some(false)) {
        if let Some(&file) = program.index.get(&verdict.file) {
            unused.entry(file).or_default().push(&verdict.name);
        }
    }
    if unused.is_empty() {
        return None;
    }
    // The names each file reads as a member, read again only where a module is handed on.
    let mut read: HashMap<usize, HashSet<String>> = HashMap::new();
    let mut importers: Option<Vec<Vec<usize>>> = None;
    for (x, target, specifier, line) in handed_on(program) {
        let Some(names) = unused.get(&target) else {
            continue;
        };
        // The value reaches the file that hands it on and, through its exports, every file that
        // imports that file, directly or not: a member read through it is in one of them.
        let importers = importers.get_or_insert_with(|| importers_of(program));
        for y in reaching(x, importers) {
            if y == target {
                continue;
            }
            let names_read = read
                .entry(y)
                .or_insert_with(|| member_names(program.facts(y)));
            if let Some(name) = names.iter().find(|n| names_read.contains(**n)) {
                return Some(format!(
                    "condition `noUnusedExports`: {}:{line} hands the module `{specifier}` on as a value, where only the type checker follows its uses, and its export `{name}` ({}) is read as a member in {}, which the value reaches (finding 3851)",
                    program.facts(x).file,
                    program.facts(target).file,
                    program.facts(y).file
                ));
            }
        }
    }
    None
}

/// Each module a file hands on as a value, where only the type checker follows its uses: the
/// file, the module, its specifier and the line. A module the reader saw handed on
/// (`escaped_modules`); one a name annotated with an imported alias of it hands on; and one whose
/// exported alias a file reads other than as a name's annotation, which hands it on from the
/// alias's file (finding 5778).
fn handed_on(program: &Program) -> Vec<(usize, usize, String, u32)> {
    let mut out = Vec::new();
    let mut aliased = false;
    for (x, source) in program.files.iter().enumerate() {
        let facts = source.facts();
        aliased |= !facts.exported_module_aliases.is_empty();
        for (specifier, line) in &facts.escaped_modules {
            if let Some(target) = program.target(x, specifier, Use::Any) {
                out.push((x, target, specifier.clone(), *line));
            }
        }
        for (import, line) in &facts.escaped_aliases {
            if let Some((file, _, source, _)) = program.imported_alias(x, *import)
                && let Some(target) = program.target(file, source, Use::Type(None))
            {
                out.push((x, target, source.to_string(), *line));
            }
        }
    }
    if !aliased {
        return out;
    }
    // An exported alias read other than as an annotation: by an import of it so read, or by an
    // import type's member that names it.
    let mut handed: HashSet<(usize, u32)> = HashSet::new();
    for (x, source) in program.files.iter().enumerate() {
        let facts = source.facts();
        for import in &facts.unmodeled_type_imports {
            if let Some((file, symbol, ..)) = program.imported_alias(x, *import) {
                handed.insert((file, symbol));
            }
        }
        for read in &facts.type_expression_uses {
            let use_ = match read.through {
                reader::Through::Type => Use::Type(read.written_mode),
                reader::Through::Call => Use::Member,
                reader::Through::Bound => Use::Call,
                reader::Through::Require => Use::Require,
            };
            if let Some(target) = program.target(x, &read.specifier, use_)
                && let Some(Decl::Symbol(file, symbol)) = program.resolve(target, &read.member, 0)
            {
                handed.insert((file, symbol));
            }
        }
    }
    for (file, symbol) in handed {
        if let Some((_, source, line)) = program
            .facts(file)
            .exported_module_aliases
            .iter()
            .find(|(alias, ..)| *alias == symbol)
            && let Some(target) = program.target(file, source, Use::Type(None))
        {
            out.push((file, target, source.clone(), *line));
        }
    }
    out
}

/// Per file of the program, the files that name it (import, re-export, `import()`, a type).
fn importers_of(program: &Program) -> Vec<Vec<usize>> {
    let mut importers: Vec<Vec<usize>> = vec![Vec::new(); program.files.len()];
    for (x, targets) in program.targets.iter().enumerate() {
        for &target in targets.values() {
            if !importers[target].contains(&x) {
                importers[target].push(x);
            }
        }
    }
    importers
}

/// `file` and every file that imports it, directly or through others.
fn reaching(file: usize, importers: &[Vec<usize>]) -> Vec<usize> {
    let mut seen: HashSet<usize> = HashSet::from([file]);
    let mut order = vec![file];
    let mut at = 0;
    while let Some(&next) = order.get(at) {
        at += 1;
        for &importer in &importers[next] {
            if seen.insert(importer) {
                order.push(importer);
            }
        }
    }
    order
}

/// Every name a file reads as a member of something: `x.name`, `x['name']`, `{ name } = x`,
/// `<X.name />`, `X.name` in a type, `X['name']` in a type. A member read through a module handed
/// on is one of them, or none is.
fn member_names(facts: &Facts) -> HashSet<String> {
    use oxc_ast::ast::*;
    use oxc_ast_visit::{Visit, walk};
    struct Names(HashSet<String>);
    impl<'a> Visit<'a> for Names {
        fn visit_static_member_expression(&mut self, it: &StaticMemberExpression<'a>) {
            self.0.insert(it.property.name.as_str().to_string());
            walk::walk_static_member_expression(self, it);
        }
        fn visit_computed_member_expression(&mut self, it: &ComputedMemberExpression<'a>) {
            if let Expression::StringLiteral(key) = &it.expression
                && let Some(key) = key.value.as_str()
            {
                self.0.insert(key.to_string());
            }
            walk::walk_computed_member_expression(self, it);
        }
        fn visit_binding_property(&mut self, it: &BindingProperty<'a>) {
            if let Some(name) = it.key.static_name()
                && let Some(name) = name.as_str()
            {
                self.0.insert(name.to_string());
            }
            walk::walk_binding_property(self, it);
        }
        fn visit_assignment_target_property_identifier(
            &mut self,
            it: &AssignmentTargetPropertyIdentifier<'a>,
        ) {
            self.0.insert(it.binding.name.as_str().to_string());
            walk::walk_assignment_target_property_identifier(self, it);
        }
        fn visit_assignment_target_property_property(
            &mut self,
            it: &AssignmentTargetPropertyProperty<'a>,
        ) {
            if let Some(name) = it.name.static_name()
                && let Some(name) = name.as_str()
            {
                self.0.insert(name.to_string());
            }
            walk::walk_assignment_target_property_property(self, it);
        }
        fn visit_jsx_member_expression(&mut self, it: &JSXMemberExpression<'a>) {
            self.0.insert(it.property.name.as_str().to_string());
            walk::walk_jsx_member_expression(self, it);
        }
        fn visit_ts_qualified_name(&mut self, it: &TSQualifiedName<'a>) {
            self.0.insert(it.right.name.as_str().to_string());
            walk::walk_ts_qualified_name(self, it);
        }
        fn visit_ts_indexed_access_type(&mut self, it: &TSIndexedAccessType<'a>) {
            if let TSType::TSLiteralType(literal) = &it.index_type
                && let TSLiteral::StringLiteral(key) = &literal.literal
                && let Some(key) = key.value.as_str()
            {
                self.0.insert(key.to_string());
            }
            walk::walk_ts_indexed_access_type(self, it);
        }
    }
    let allocator = oxc_allocator::Allocator::default();
    let mut names = Names(HashSet::new());
    // A file outside the project (one of it refused the project): a package's that cannot be read names
    // nothing, as one that is not there (bug 0952).
    let Ok(parsed) = crate::reader::json::parse(&allocator, &facts.source, &facts.file) else {
        return names.0;
    };
    names.visit_program(&parsed.program);
    names.0
}

/// Whether the file at `path` is a JavaScript file.
fn is_javascript(path: &str) -> bool {
    [".js", ".jsx", ".mjs", ".cjs"]
        .iter()
        .any(|e| path.ends_with(e))
}

pub fn analyze(project: &Project) -> Vec<Verdict> {
    let program = program_of(project);
    verdicts(project, &program)
}

/// Each export's verdict.
fn verdicts(project: &Project, program: &Program) -> Vec<Verdict> {
    let references = references(program);
    let mut verdicts = Vec::new();
    for file in &project.files {
        let Some(&f) = program.index.get(&file.path) else {
            continue;
        };
        // A JavaScript file the program does not take (a project the host holds selects one
        // without `allowJs`) has no symbol, so `getExportedDeclarations()` gives it no export
        // (finding 5581).
        if !project.takes_js.js && is_javascript(&file.path) {
            continue;
        }
        let mut names = Vec::new();
        program.names(f, &mut HashSet::new(), &mut names);
        let mut seen = HashSet::new();
        for (name, line) in names {
            if name == "default" || !seen.insert(name.clone()) {
                continue;
            }
            let resolved = program.resolve(f, &name, 0);
            let declared = match resolved {
                Some(Decl::Symbol(owner, symbol)) => program
                    .facts(owner)
                    .local_names
                    .iter()
                    .find(|(s, _)| *s == symbol)
                    .map(|(_, n)| n.clone()),
                _ => None,
            };
            let used = match resolved {
                // An export of a whole module: used where another file imports, re-exports or
                // reads its name (eess bug 0671; stock 8595143 asks the references of the
                // module's first token).
                Some(Decl::Module(_)) => Some(program.whole(f, &name, 0).is_some_and(|whole| {
                    references
                        .get(&whole)
                        .is_some_and(|files| files.iter().any(|x| *x != f))
                })),
                Some(Decl::CommonJs(owner, at)) => {
                    Some(commonjs_used(program, &references, f, owner, at))
                }
                // An export of a UMD module another file exports whole: TypeScript's search of its
                // references fails, which eess-ts reads as used (finding 5855).
                Some(Decl::Symbol(owner, _))
                    if program.facts(owner).umd && exported_whole(program, owner) =>
                {
                    Some(true)
                }
                // A class a decorator leads: the `@` has no references (finding 5827).
                Some(Decl::Symbol(owner, symbol))
                    if program.facts(owner).decorator_led.contains(&symbol) =>
                {
                    Some(false)
                }
                // A default export that is a bare expression has nothing a search can find.
                other => other.map(|decl| {
                    !matches!(decl, Decl::Expression(_))
                        && references
                            .get(&decl)
                            .is_some_and(|files| files.iter().any(|x| *x != f))
                }),
            };
            verdicts.push(Verdict {
                file: file.path.clone(),
                name,
                used,
                line,
                declared,
            });
        }
    }
    verdicts
}

/// Whether a file of the program exports `target` whole by `export * as N from` (finding 5855).
fn exported_whole(program: &Program, target: usize) -> bool {
    program.files.iter().enumerate().any(|(x, source)| {
        source.facts().exports.iter().any(|e| {
            e.name != "*"
                && e.imported.as_deref() == Some("*")
                && e.from.as_deref().is_some_and(|from| {
                    program.target(x, from, Use::Declaration(e.written_mode)) == Some(target)
                })
        })
    })
}

/// Whether file `f`'s export of the CommonJS export `at` of `owner` is used, as eess-ts answers it
/// (finding 5826): the references at its declaration's first token, any outside `f`.
fn commonjs_used(
    program: &Program,
    references: &HashMap<Decl, HashSet<usize>>,
    f: usize,
    owner: usize,
    at: usize,
) -> bool {
    let outside = |decl: Decl| {
        references
            .get(&decl)
            .is_some_and(|files| files.iter().any(|x| *x != f))
    };
    let Some(export) = program.facts(owner).commonjs.get(at) else {
        return false;
    };
    match export.form {
        // The export's references, its own declaration among them.
        reader::CommonJsForm::Property | reader::CommonJsForm::Alias => {
            owner != f || outside(Decl::CommonJs(owner, at))
        }
        // `exports`: each file that names the module.
        reader::CommonJsForm::Element => outside(Decl::Module(owner)),
        // `module`, or the local a shorthand names: its own file.
        reader::CommonJsForm::OwnFile => owner != f,
        // The default library's `Object`.
        reader::CommonJsForm::DefineProperty => !program.no_lib,
        // `f`'s references: each whole-value binding of the module (finding 5857).
        reader::CommonJsForm::Expando => owner != f || outside(Decl::Assigned(owner)),
        // Its own: a member read through the module, or the module's own read of it.
        reader::CommonJsForm::Static { read } => {
            outside(Decl::CommonJs(owner, at)) || (owner != f && read)
        }
    }
}

/// Whether a file is a declaration file: what a package gives an import its types from.
fn is_declaration(path: &str) -> bool {
    [".d.ts", ".d.mts", ".d.cts"]
        .iter()
        .any(|e| path.ends_with(e))
}

/// The program: the project's files and everything they reach outside node_modules, a package's
/// declaration file a file outside node_modules imports, and the declaration files such a file
/// imports or re-exports from, its own or another package's (finding 5702: a use through it reaches
/// the project's file, and an `export *` of the package forwards its names; finding 5764: a name a
/// project file re-exports from a package is followed to the package's declaration, which stock
/// holds, and reported unused where no other file refers to it). A file the project holds is taken
/// as the project read it, its facts shared; only a file it reaches outside itself is read here
/// (finding 4650: every file was read again, from disk, with the reader's whole walk).
fn program_of(project: &Project) -> Program<'_> {
    let resolver = crate::judging::resolver(
        &project.custom_conditions,
        project.maps_paths.then_some(project.config_path.as_str()),
    );
    // A project the host holds reaches its files through the texts it sent.
    let held_resolver = project
        .held
        .as_ref()
        .map(|program| program.resolver(project));
    let none = Matchers::none();
    let held: HashMap<&str, &project::File> =
        project.files.iter().map(|f| (f.path.as_str(), f)).collect();
    let mut files: Vec<Source> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    // Each file to read, and whether it is a package's declaration file.
    let mut frontier: Vec<(String, bool)> = project
        .files
        .iter()
        .map(|f| (f.path.clone(), false))
        .collect();
    let mut packages: HashSet<String> = HashSet::new();
    let mut resolved: Vec<HashMap<(String, project::Mode), String>> = Vec::new();
    let mut modes: Vec<project::Mode> = Vec::new();
    while !frontier.is_empty() {
        type Resolved = HashMap<(String, project::Mode), String>;
        let read: Vec<(Source, Resolved, bool, project::Mode)> =
            crate::pool::map(&frontier, |(path, package)| {
                // A file outside the project: from the disk, or, for a project the host holds, from
                // the texts it sent (or the disk beneath them, for one over the disk); a file its
                // program does not hold is none of the program's.
                let source = match (held.get(path.as_str()), &project.held) {
                    (Some(file), _) => Source::Held(file),
                    (None, None) => Source::Read(Box::new(reader::read(path, &none))),
                    (None, Some(program)) => Source::Read(Box::new(program.read(path, &none)?)),
                };
                let resolution = project.takes_js.resolution;
                // The file's module format (finding 5745), from the texts its program reads.
                let texts = |p: &str| match &project.held {
                    Some(program) => program.text(project, p),
                    None => crate::disk::disk_text(p),
                };
                let file = project::file_mode(path, resolution, &texts);
                let map = specifiers(&source)
                    .into_iter()
                    .flat_map(|s| {
                        modes_of(&source, s, resolution, file)
                            .into_iter()
                            .map(move |m| (s, m))
                    })
                    .filter_map(|(s, mode)| {
                        resolve_one(project, &resolver, held_resolver.as_ref(), path, s, mode)
                            // A file that waits on `jsx` is the import's where the project
                            // holds it (finding 5580).
                            .filter(|to| {
                                project.held.is_some()
                                    || !project.takes_js.wants_jsx(to)
                                    || held.contains_key(to.as_str())
                            })
                            .map(|to| ((s.to_string(), mode), to))
                    })
                    .collect::<HashMap<(String, project::Mode), String>>();
                Some((source, map, *package, file))
            })
            .into_iter()
            .flatten()
            .collect();
        let mut next: Vec<(String, bool)> = Vec::new();
        for (source, map, package, mode) in read {
            index.insert(source.facts().file.clone(), files.len());
            // The declaration files a package's file imports or re-exports from: a name it
            // forwards is declared there.
            let forwarded: HashSet<&str> = if package {
                let facts = source.facts();
                facts
                    .exports
                    .iter()
                    .filter_map(|e| e.from.as_deref())
                    .chain(facts.import_bindings.iter().map(|b| b.specifier.as_str()))
                    .collect()
            } else {
                HashSet::new()
            };
            for ((specifier, _), target) in &map {
                let inside = target.contains("/node_modules/");
                // Into node_modules: a package's declaration file a file outside it imports, and
                // those it imports or re-exports from.
                if inside
                    && !((!package || forwarded.contains(specifier.as_str()))
                        && is_declaration(target)
                        && packages.insert(target.clone()))
                {
                    continue;
                }
                if !index.contains_key(target)
                    && !next.iter().any(|(p, _)| p == target)
                    && !frontier.iter().any(|(p, _)| p == target)
                {
                    next.push((target.clone(), inside));
                }
            }
            files.push(source);
            resolved.push(map);
            modes.push(mode);
        }
        frontier = next
            .into_iter()
            .filter(|(p, _)| !index.contains_key(p))
            .collect();
    }
    let targets = resolved
        .iter()
        .map(|map| {
            map.iter()
                .filter_map(|(s, to)| index.get(to).map(|i| (s.clone(), *i)))
                .collect()
        })
        .collect();
    Program {
        files,
        index,
        targets,
        resolution: project.takes_js.resolution,
        modes,
        synthetic_default: project.takes_js.synthetic_default,
        no_lib: project.takes_js.no_lib,
    }
}

/// The file a specifier of `path` resolves to in `mode`: for a project the host holds, through
/// the texts it sent; else as the project's load resolves it.
fn resolve_one(
    project: &Project,
    resolver: &crate::project::Resolver,
    held_resolver: Option<&oxc_resolver::ResolverGeneric<crate::held::Held>>,
    path: &str,
    specifier: &str,
    mode: project::Mode,
) -> Option<String> {
    match (&project.held, held_resolver) {
        (Some(program), Some(resolver)) => {
            program.resolve_in(project, resolver, path, specifier, mode)
        }
        _ => crate::judging::resolve_imported_in(
            resolver,
            path,
            specifier,
            &project.takes_js,
            mode,
            &crate::disk::disk_text,
        ),
    }
}

/// The modes a file's specifier is resolved in: each of the edges that name it (finding 5747), or,
/// where none does, a declaration's.
fn modes_of(
    source: &Source,
    specifier: &str,
    resolution: crate::tsconfig::Resolution,
    file: project::Mode,
) -> Vec<project::Mode> {
    let mut modes: Vec<project::Mode> = Vec::new();
    for (_, mode) in edge_modes(source, specifier, resolution, file) {
        if !modes.contains(&mode) {
            modes.push(mode);
        }
    }
    if modes.is_empty() {
        modes.push(mode_of(
            source,
            specifier,
            Use::Declaration(None),
            resolution,
            file,
        ));
    }
    modes
}

/// Every specifier a file names: what it re-exports from, imports, names in a type expression,
/// and its module's edges (a held file's facts keep no edges of their own: the module's are the
/// reader's, the same specifiers, finding 4611).
fn specifiers<'s>(source: &'s Source) -> HashSet<&'s str> {
    let facts = source.facts();
    let mut specifiers: HashSet<&str> = HashSet::new();
    specifiers.extend(facts.exports.iter().filter_map(|e| e.from.as_deref()));
    specifiers.extend(facts.import_bindings.iter().map(|b| b.specifier.as_str()));
    specifiers.extend(
        facts
            .type_expression_uses
            .iter()
            .map(|u| u.specifier.as_str()),
    );
    match source {
        Source::Held(file) => {
            specifiers.extend(file.edges.iter().map(|e| e.specifier.as_str()));
        }
        Source::Read(facts) => {
            specifiers.extend(facts.edges.iter().map(|e| e.specifier.as_str()));
        }
    }
    specifiers
}

/// Every reference, as the declaration it names and the files it sits in.
fn references(program: &Program) -> HashMap<Decl, HashSet<usize>> {
    let mut references: HashMap<Decl, HashSet<usize>> = HashMap::new();
    // A declaration referred to from another file than its own reads it from.
    let mut declared_at: Vec<(Decl, usize)> = Vec::new();
    for (x, source) in program.files.iter().enumerate() {
        let facts = source.facts();
        let mut note = |decl: Option<Decl>| {
            if let Some(decl) = decl {
                references.entry(decl).or_default().insert(x);
            }
        };
        for binding in &facts.import_bindings {
            let Some(target) = program.target(x, &binding.specifier, binding_use(binding)) else {
                continue;
            };
            // A whole-value binding of a CommonJS module refers to what it assigns
            // `module.exports` (finding 5857): a namespace, a `require()` bound by a declaration,
            // an `import x = require()`, a synthetic default.
            let whole = if binding.imported.is_none() && !binding.namespace {
                program.synthetic(target)
            } else {
                binding.namespace && !facts.assigned_requires.contains(&binding.symbol)
            };
            if whole {
                note(Some(Decl::Assigned(target)));
            }
            if binding.namespace {
                continue;
            }
            // An `export =` namespace's member is no reference by its name (finding 5792), nor what
            // `module.exports` assigns (finding 5857).
            let name = binding.imported.as_deref().unwrap_or("default");
            let decl = program
                .resolve(target, name, 0)
                .filter(|d| !matches!(d, Decl::Member(..)) && program.named(target, name, *d));
            program.note_named(target, name, decl, &mut note);
        }
        for export in &facts.exports {
            let (Some(from), Some(imported)) = (&export.from, &export.imported) else {
                continue;
            };
            if imported == "*" {
                continue;
            }
            let Some(target) = program.target(x, from, Use::Declaration(export.written_mode))
            else {
                continue;
            };
            let decl = program
                .resolve(target, imported, 0)
                .filter(|d| !matches!(d, Decl::Member(..)) && program.named(target, imported, *d));
            program.note_named(target, imported, decl, &mut note);
        }
        for (symbol, path) in &facts.namespace_uses {
            namespace_use(program, x, *symbol, path, true, &mut note);
        }
        // A name a destructuring of a namespace binds is referred to where the member it reads is
        // declared (finding 5791: the checker's references of `c` in `const { c } = r` are the
        // member's).
        for (binding, symbol, path) in &facts.destructured {
            let mut last = None;
            let mut members = 0;
            namespace_use(program, x, *symbol, path, false, &mut |decl| {
                members += 1;
                last = decl;
            });
            if members == path.len()
                && let Some(decl) = last
                && file_of(decl) != x
            {
                declared_at.push((Decl::Symbol(x, *binding), file_of(decl)));
            }
        }
        for read in &facts.type_expression_uses {
            let (specifier, member) = (&read.specifier, &read.member);
            let use_ = match read.through {
                reader::Through::Type => Use::Type(read.written_mode),
                reader::Through::Call => Use::Member,
                reader::Through::Bound => Use::Call,
                reader::Through::Require => Use::Require,
            };
            let Some(target) = program.target(x, specifier, use_) else {
                continue;
            };
            let decl = program.member(target, member);
            // A `require()`'s member reads only `exports.a = v` (finding 5826).
            if read.through == reader::Through::Require {
                note(decl.filter(|d| program.required(*d)));
            } else {
                program.note_named(target, member, decl, &mut note);
            }
        }
        for (import, member) in &facts.typed_members {
            if let Some(module) = program.alias_module(x, *import) {
                let decl = program.member(module, member);
                program.note_named(module, member, decl, &mut note);
            }
        }
        for symbol in &facts.referenced {
            note(Some(Decl::Symbol(x, *symbol)));
        }
        // Naming a module at all is a reference to the module.
        for target in program.targets[x].values() {
            note(Some(Decl::Module(*target)));
        }
    }
    for (decl, file) in declared_at {
        references.entry(decl).or_default().insert(file);
    }
    references
}

/// The file a declaration is in.
fn file_of(decl: Decl) -> usize {
    match decl {
        Decl::Symbol(file, _)
        | Decl::Module(file)
        | Decl::Default(file)
        | Decl::Expression(file)
        | Decl::Member(file, _)
        | Decl::CommonJs(file, _)
        | Decl::Assigned(file)
        | Decl::Whole(file, _) => file,
    }
}

/// `binding.a.b` in file `x`: each member is looked up in the module the name before it turned out
/// to be, for as long as it keeps being a module, and noted; with `wholes`, a member that is a
/// whole module notes the export that makes it one too ([`Decl::Whole`]).
fn namespace_use(
    program: &Program,
    x: usize,
    symbol: u32,
    path: &[String],
    wholes: bool,
    note: &mut dyn FnMut(Option<Decl>),
) {
    let Some(start) = program.start_of(x, symbol) else {
        return;
    };
    // A `require()` in a JavaScript file reads, of a module, only what `exports.a = v` declares
    // (finding 5826): not an alias's export, nor an ES module's.
    let facts = program.facts(x);
    if is_javascript(&facts.file)
        && facts
            .import_bindings
            .iter()
            .any(|b| b.symbol == symbol && b.require)
    {
        if let (Decl::Module(module), Some(first)) = (start, path.first()) {
            note(
                program
                    .member(module, first)
                    .filter(|d| program.required(*d)),
            );
        }
        return;
    }
    let mut current = Some(start);
    for member in path {
        let Some(module) = current.and_then(|decl| program.module_of(decl)) else {
            break;
        };
        current = program.member(module, member);
        note(current);
        // A member that is a whole module: the export that makes it one is read too.
        if wholes && let Some(Decl::Module(_)) = current {
            note(program.whole(module, member, 0));
        }
    }
}

#[cfg(test)]
mod tests {
    /// The analysis takes the files the project holds as the project read them, and reads from
    /// disk only what the project reaches outside itself: a file changed on disk after the project
    /// read it is judged as the project holds it (finding 4650; before, every file was read again
    /// from disk, and the import removed below made `x` unused).
    #[test]
    fn the_analysis_reads_the_projects_files_as_the_project_holds_them() {
        let dir = std::env::temp_dir().join(format!("eess-ts-unused-held-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(dir.join("tsconfig.json"), r#"{ "include": ["src"] }"#).unwrap();
        std::fs::write(src.join("a.ts"), "export const x = 1\nexport const y = 2\n").unwrap();
        std::fs::write(
            src.join("b.ts"),
            "import { x } from './a'\nexport const z = x\n",
        )
        .unwrap();
        let cwd = std::fs::canonicalize(&dir)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let key =
            serde_json::json!({ "chain": [{ "name": "project", "args": ["tsconfig.json"] }] });
        let project = crate::loading::load(&key, &crate::reader::Matchers::none(), &cwd).unwrap();
        std::fs::write(src.join("b.ts"), "export const z = 1\n").unwrap();
        let verdicts: Vec<(String, Option<bool>)> = super::analyze(&project)
            .into_iter()
            .map(|v| (v.name, v.used))
            .collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            verdicts,
            [
                ("x".to_string(), Some(true)),
                ("y".to_string(), Some(false)),
                ("z".to_string(), Some(false)),
            ]
        );
    }

    fn used_of(project: &crate::project::Project) -> Vec<(String, String, Option<bool>)> {
        super::analyze(project)
            .into_iter()
            .map(|v| {
                let file = v.file.rsplit('/').next().unwrap_or_default().to_string();
                (file, v.name, v.used)
            })
            .collect()
    }

    /// A project the host holds in memory is analysed over its own files, as eess-ts's
    /// `findReferencesAsNodes` searches its in-memory ts-morph program: `./a` resolves to the held
    /// `a.ts`, which is on no disk, so `x` is used. Before, every specifier was resolved through
    /// the disk, `./a` was not found, and `x` was answered unused.
    #[test]
    fn a_held_project_in_memory_resolves_its_imports_among_its_own_files() {
        let held = serde_json::json!({
            "tsConfigPath": "/eess-unused-held-nowhere/tsconfig.json",
            "options": {},
            "disk": false,
            "files": [
                { "path": "/eess-unused-held-nowhere/src/a.ts", "text": "export const x = 1\nexport const y = 2\n" },
                { "path": "/eess-unused-held-nowhere/src/b.ts", "text": "import { x } from './a'\nimport { h } from './hidden'\nexport const z = x + h\n" },
            ],
            "also": [
                { "path": "/eess-unused-held-nowhere/src/hidden.ts", "text": "import { y } from './a'\nexport const h = y\n" },
            ],
        });
        let project = crate::held::load(&held).unwrap();
        assert_eq!(
            used_of(&project),
            [
                ("a.ts".to_string(), "x".to_string(), Some(true)),
                // Used by `hidden.ts`, a file of the ts-morph project the caller's
                // `getSourceFiles()` leaves out (`also`): read from the text the host sent.
                ("a.ts".to_string(), "y".to_string(), Some(true)),
                ("b.ts".to_string(), "z".to_string(), Some(false)),
            ]
        );
    }

    /// Per file and name of a held project, whether the analysis answers it used.
    fn verdicts_of(held: &serde_json::Value) -> impl Fn(&str, &str) -> Option<Option<bool>> {
        let used = used_of(&crate::held::load(held).unwrap());
        move |file, name| {
            used.iter()
                .find(|(f, n, _)| f == file && n == name)
                .map(|(_, _, u)| *u)
        }
    }

    /// A specifier a file names by an import and by an `import()` call is resolved in each one's
    /// mode (finding 5747): under `nodenext` the package's own name `w/x` is `x-cjs.ts` to the
    /// import and `x-esm.ts` to the call, and `./rel` is nothing to the call; a member read
    /// through the call's namespace uses `x-esm.ts`'s, as stock credits it.
    #[test]
    fn a_specifier_named_by_an_import_and_an_import_call_is_resolved_in_each_ones_mode() {
        let held = serde_json::json!({
            "tsConfigPath": "/w/tsconfig.json",
            "options": { "module": 199, "moduleResolution": 99 },
            "disk": false,
            "files": [
                { "path": "/w/src/main.ts", "text": "import { c } from 'w/x'\nimport { r1 } from './rel'\nexport async function f() { const m = await import('w/x'); const n = await import('./rel'); return [c, m.e, r1, n.r2] }\n" },
                { "path": "/w/src/rel.ts", "text": "export const r1 = 1\nexport const r2 = 2\n" },
                { "path": "/w/lib/x-cjs.ts", "text": "export const c = 1\nexport const e = 2\n" },
                { "path": "/w/lib/x-esm.ts", "text": "export const c = 1\nexport const e = 2\n" },
            ],
            "also": [
                { "path": "/w/package.json", "text": r#"{ "name": "w", "exports": { "./x": { "import": "./lib/x-esm.js", "require": "./lib/x-cjs.js" } } }"# },
            ],
        });
        let of = verdicts_of(&held);
        assert_eq!(of("x-cjs.ts", "c"), Some(Some(true)));
        assert_eq!(of("x-cjs.ts", "e"), Some(Some(false)));
        assert_eq!(of("x-esm.ts", "c"), Some(Some(false)));
        assert_eq!(of("x-esm.ts", "e"), Some(Some(true)));
        assert_eq!(of("rel.ts", "r2"), Some(Some(false)));
    }

    /// A type-only import and an import type are credited to the file their `resolution-mode`
    /// attribute resolves them to (finding 5749), one specifier two files.
    #[test]
    fn a_use_by_an_import_with_a_resolution_mode_is_credited_to_that_modes_file() {
        let main = [
            "import type { pesm } from 'w' with { 'resolution-mode': 'import' }",
            "import type { pcjs } from 'w' with { 'resolution-mode': 'require' }",
            "export type F = [typeof pesm, typeof pcjs, typeof import('w', { with: { 'resolution-mode': 'import' } }).pdef]",
            "",
        ]
        .join("\n");
        let both = "export const pesm = 1\nexport const pcjs = 2\nexport const pdef = 3\n";
        let held = serde_json::json!({
            "tsConfigPath": "/w/tsconfig.json",
            "options": { "module": 199, "moduleResolution": 99 },
            "disk": false,
            "files": [
                { "path": "/w/src/main.ts", "text": main },
                { "path": "/w/lib/esm.ts", "text": both },
                { "path": "/w/lib/cjs.ts", "text": both },
            ],
            "also": [
                { "path": "/w/package.json", "text": r#"{ "name": "w", "exports": { ".": { "import": "./lib/esm.js", "require": "./lib/cjs.js" } } }"# },
            ],
        });
        let of = verdicts_of(&held);
        assert_eq!(of("esm.ts", "pesm"), Some(Some(true)));
        assert_eq!(of("esm.ts", "pcjs"), Some(Some(false)));
        assert_eq!(of("esm.ts", "pdef"), Some(Some(true)));
        assert_eq!(of("cjs.ts", "pcjs"), Some(Some(true)));
        assert_eq!(of("cjs.ts", "pesm"), Some(Some(false)));
        assert_eq!(of("cjs.ts", "pdef"), Some(Some(false)));
    }

    /// A name re-exported from a package's declaration file is followed to its declaration there
    /// (finding 5764): unused where no other file refers to it, used where one imports it from the
    /// package, and so through a package that forwards another's names. Before, a package that led
    /// nowhere outside node_modules was left out of the program, and every such name was `None`.
    #[test]
    fn a_name_re_exported_from_a_package_is_followed_to_the_package_s_declaration() {
        let held = serde_json::json!({
            "tsConfigPath": "/w/tsconfig.json",
            "options": { "module": 99, "moduleResolution": 100 },
            "disk": false,
            "files": [
                { "path": "/w/src/main.ts", "text": "export type { a as E } from 'pk'\nexport { a as V } from 'pk'\nexport { w as W } from 'pk'\nexport { nested } from 'pk7'\n" },
                { "path": "/w/src/user.ts", "text": "import { w } from 'pk'\nexport const u = w\n" },
            ],
            "also": [
                { "path": "/w/node_modules/pk/package.json", "text": r#"{ "name": "pk", "types": "./i.d.ts" }"# },
                { "path": "/w/node_modules/pk/i.d.ts", "text": "export declare const a: number\nexport declare const w: number\n" },
                { "path": "/w/node_modules/pk7/package.json", "text": r#"{ "name": "pk7", "types": "./index.d.ts" }"# },
                { "path": "/w/node_modules/pk7/index.d.ts", "text": "export * from 'pk8'\n" },
                { "path": "/w/node_modules/pk8/package.json", "text": r#"{ "name": "pk8", "types": "./index.d.ts" }"# },
                { "path": "/w/node_modules/pk8/index.d.ts", "text": "export declare const nested: number\n" },
            ],
        });
        let of = verdicts_of(&held);
        assert_eq!(of("main.ts", "E"), Some(Some(false)));
        assert_eq!(of("main.ts", "V"), Some(Some(false)));
        assert_eq!(of("main.ts", "W"), Some(Some(true)));
        assert_eq!(of("main.ts", "nested"), Some(Some(false)));
    }

    /// A member read through `import x = require()` uses the module's export (finding 5766), in
    /// the mode of a `require` (under `bundler`, `x-cjs.ts`, not the import's `x-esm.ts`); the name
    /// it binds is a declaration of its own, unused where no other file refers to it. Before, the
    /// reader kept no binding for it, and `a` was answered unused.
    #[test]
    fn a_member_read_through_import_equals_uses_the_module_s_export() {
        let held = serde_json::json!({
            "tsConfigPath": "/w/tsconfig.json",
            "options": { "module": 99, "moduleResolution": 100 },
            "disk": false,
            "files": [
                { "path": "/w/src/main.ts", "text": "import r = require('w/x')\nexport const v = r.a\nimport s = require('./rel')\nexport { s }\n" },
                { "path": "/w/src/rel.ts", "text": "export const q = 1\n" },
                { "path": "/w/lib/x-cjs.ts", "text": "export const a = 1\nexport const b = 2\n" },
                { "path": "/w/lib/x-esm.ts", "text": "export const a = 1\n" },
            ],
            "also": [
                { "path": "/w/package.json", "text": r#"{ "name": "w", "exports": { "./x": { "import": "./lib/x-esm.js", "require": "./lib/x-cjs.js" } } }"# },
            ],
        });
        let of = verdicts_of(&held);
        assert_eq!(of("x-cjs.ts", "a"), Some(Some(true)));
        assert_eq!(of("x-cjs.ts", "b"), Some(Some(false)));
        assert_eq!(of("x-esm.ts", "a"), Some(Some(false)));
        assert_eq!(of("main.ts", "s"), Some(Some(false)));
    }

    /// A member of a module's namespace read by a destructuring, by a key written as a literal and
    /// through an `import M = r.N` or `import Q = r` is credited, as the checker credits it, and a
    /// name such a destructuring exports is referred to where the member is declared (finding
    /// 5791). Before, `c`, `dd`, `e`, `h` and `k` were answered unused.
    #[test]
    fn a_namespace_s_member_read_by_a_pattern_a_literal_key_or_an_entity_alias_is_credited() {
        let x: String = ["a", "b", "c", "d", "e", "h", "k"]
            .iter()
            .map(|n| format!("export const {n} = 1\n"))
            .collect();
        let main = [
            "import * as r from './x'",
            "import s = require('./y')",
            "export const { c, d: dd } = r",
            "export const t = r[`e`]",
            "import M = s.N",
            "export const v = M.h",
            "import Q = r",
            "export const q = Q.k",
            "",
        ]
        .join("\n");
        let held = serde_json::json!({
            "tsConfigPath": "/w/tsconfig.json",
            "options": { "module": 99, "moduleResolution": 100 },
            "disk": false,
            "files": [
                { "path": "/w/src/x.ts", "text": x },
                { "path": "/w/src/y.ts", "text": "export * as N from './x'\n" },
                { "path": "/w/src/main.ts", "text": main },
            ],
        });
        let of = verdicts_of(&held);
        for name in ["c", "d", "e", "h", "k"] {
            assert_eq!(of("x.ts", name), Some(Some(true)), "{name}");
        }
        assert_eq!(of("x.ts", "a"), Some(Some(false)));
        assert_eq!(of("main.ts", "c"), Some(Some(true)));
        assert_eq!(of("main.ts", "dd"), Some(Some(true)));
        assert_eq!(of("main.ts", "t"), Some(Some(false)));
    }

    /// An export of a whole module (`export * as N from`, an export of a namespace import) is used
    /// where another file imports, re-exports or reads its name (eess bug 0671, fixed in the native
    /// release; stock 8595143 judges it by the references of the module's first token, finding
    /// 5792): `ns` is unused though `user.ts` imports `x.ts` itself, `N` is used by `user.ts`'s
    /// import of it, `R` by a member read through a namespace import of `main.ts`, `S` by a
    /// re-export another file imports, and `T` through `export *`. The members of an `export =`
    /// namespace are its exports, credited by a member read and not by an import of their names.
    #[test]
    fn an_export_of_a_whole_module_is_used_where_its_name_is_imported_or_read() {
        let held = serde_json::json!({
            "tsConfigPath": "/w/tsconfig.json",
            "options": { "module": 99, "moduleResolution": 100 },
            "disk": false,
            "files": [
                { "path": "/w/src/x.ts", "text": "export const a = 1\n" },
                { "path": "/w/src/w.ts", "text": "export function w() { return 1 }\n" },
                { "path": "/w/src/y.ts", "text": "declare namespace m {\n  const q: number\n  const r: number\n}\nexport = m\n" },
                { "path": "/w/src/main.ts", "text": "import * as ns from './x'\nexport { ns }\nexport * as N from './w'\nexport { q } from './y'\nexport * as R from './w'\nexport * as S from './x'\nexport * as U from './x'\n" },
                { "path": "/w/src/star.ts", "text": "export * as T from './w'\n" },
                { "path": "/w/src/again.ts", "text": "export { S } from './main'\nexport * from './star'\n" },
                { "path": "/w/src/user.ts", "text": "import { a } from './x'\nimport { N } from './main'\nimport * as M from './main'\nimport { S, T } from './again'\nimport { q } from './y'\nimport m = require('./y')\nexport const u = [a, N, M.R, S, T, q, m.r]\n" },
            ],
        });
        let project = crate::held::load(&held).unwrap();
        let used = used_of(&project);
        let of = |file: &str, name: &str| {
            used.iter()
                .find(|(f, n, _)| f == file && n == name)
                .map(|(.., u)| *u)
        };
        assert_eq!(of("main.ts", "ns"), Some(Some(false)));
        assert_eq!(of("main.ts", "N"), Some(Some(true)));
        assert_eq!(of("main.ts", "R"), Some(Some(true)));
        assert_eq!(of("main.ts", "S"), Some(Some(true)));
        assert_eq!(of("main.ts", "U"), Some(Some(false)));
        assert_eq!(of("star.ts", "T"), Some(Some(true)));
        assert_eq!(of("again.ts", "S"), Some(Some(true)));
        assert_eq!(of("again.ts", "T"), Some(Some(true)));
        assert_eq!(of("main.ts", "q"), Some(Some(false)));
        assert_eq!(of("y.ts", "q"), Some(Some(false)));
        assert_eq!(of("y.ts", "r"), Some(Some(true)));
        assert_eq!(super::undecided(&project), None);
    }

    /// A module kept where the checker follows it is read through (finding 5778): in an object
    /// (`mods.a.f`, `const m = mods.a`), returned by a function (`(await lazy()).f`,
    /// `lazy().then((m) => m.f)`), and the type of a name or pattern annotated with an imported
    /// alias of it; the rule is judged. Before, each was a module handed on, and the rule was
    /// declined. A holder handed on itself still hands its modules on.
    #[test]
    fn a_module_kept_where_the_checker_follows_it_is_read_through() {
        let a: String = [
            "viaObjectProp",
            "viaMember",
            "viaReturned",
            "viaThen",
            "viaAlias",
            "viaPattern",
            "notNamed",
        ]
        .iter()
        .map(|n| format!("export function {n}(): number {{ return 1 }}\n"))
        .collect();
        let b = [
            "export async function run(): Promise<number> {",
            "  const mods = { a: await import('./a.js'), n: 1 }",
            "  const m = mods.a",
            "  const lazy = () => import('./a.js')",
            "  return mods.n + mods.a.viaObjectProp() + m.viaMember() + (await lazy()).viaReturned() + (await lazy().then((x) => x.viaThen()))",
            "}",
            "",
        ]
        .join("\n");
        let c = "import type { Exported } from './types.js'\nexport function exported(m: Exported, { viaPattern }: Exported): number { return m.viaAlias() + viaPattern() }\n";
        let held = |b: &str| {
            serde_json::json!({
                "tsConfigPath": "/w/tsconfig.json",
                "options": { "module": 199, "moduleResolution": 99 },
                "disk": false,
                "files": [
                    { "path": "/w/src/a.ts", "text": a },
                    { "path": "/w/src/b.ts", "text": b },
                    { "path": "/w/src/c.ts", "text": c },
                    { "path": "/w/src/types.ts", "text": "export type Exported = typeof import('./a.js')\n" },
                ],
            })
        };
        let project = crate::held::load(&held(&b)).unwrap();
        assert_eq!(super::undecided(&project), None);
        let used = used_of(&project);
        let of = |name: &str| {
            used.iter()
                .find(|(f, n, _)| f == "a.ts" && n == name)
                .map(|(.., u)| *u)
        };
        for name in [
            "viaObjectProp",
            "viaMember",
            "viaReturned",
            "viaThen",
            "viaAlias",
            "viaPattern",
        ] {
            assert_eq!(of(name), Some(Some(true)), "{name}");
        }
        assert_eq!(of("notNamed"), Some(Some(false)));
        // `f(mods)` hands the module on, and `viaObjectProp`, unused but for it, is declined.
        let handed = "function f(x: unknown): number { return x ? 1 : 0 }\nexport async function run(): Promise<number> {\n  const mods = { a: await import('./a.js') }\n  return f(mods) + mods.a.viaObjectProp()\n}\nexport const z = (y: { viaThen: () => number }) => y.viaThen()\n";
        let project = crate::held::load(&held(handed)).unwrap();
        assert!(super::undecided(&project).is_some_and(|why| why.contains("viaThen")));
    }

    /// The other side: a file on the disk that the held project does not hold is not in its
    /// program. `b.ts` imports `./c`, which only the disk has (it re-exports `x` from `./a`): the
    /// in-memory program does not resolve `./c`, so `x` is unused. Before, the disk resolved and
    /// read `c.ts`, and its re-export made `x` used.
    #[test]
    fn a_held_project_in_memory_does_not_reach_a_file_only_the_disk_has() {
        let dir = std::env::temp_dir().join(format!("eess-ts-unused-mem-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("a.ts"), "export const x = 1\n").unwrap();
        std::fs::write(src.join("c.ts"), "export { x } from './a'\n").unwrap();
        let root = std::fs::canonicalize(&dir)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let held = serde_json::json!({
            "tsConfigPath": format!("{root}/tsconfig.json"),
            "options": {},
            "disk": false,
            "files": [
                { "path": format!("{root}/src/a.ts"), "text": "export const x = 1\n" },
                { "path": format!("{root}/src/b.ts"), "text": "import { x } from './c'\nexport const z = x\n" },
            ],
        });
        let project = crate::held::load(&held).unwrap();
        let used = used_of(&project);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            used,
            [
                ("a.ts".to_string(), "x".to_string(), Some(false)),
                ("b.ts".to_string(), "z".to_string(), Some(false)),
            ]
        );
    }
}

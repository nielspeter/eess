//! A name followed to the class, the interface or the alias it is, across files (bug 1191): through the
//! file's own names and namespaces, its imports, and what another module hands out, by an `export`, by
//! `export =` or by `module.exports`.
//!
//! What names lead to is a graph, whose files may hand each other on, and a base is what can be reached in it.
//! The walk holds a list of what is still to be asked, the last first, and asks nothing twice. So it ends by
//! itself, with no depth, and what is met on a long way is not lost to a shorter one. The order is TypeScript's:
//! what a module has itself before what it hands on, and the first `export *` that has a name.
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use super::{At, Found, Heritage, Outside, RestFacts, TypeFact, World};
use crate::reader::leads::{Lead, Start};

/// How many names one question asks before it gives up, which is said ([`World::ran_out`]).
const MOST: usize = 200_000;

/// What a name is read as, for a type and a value may have one name: `interface X {}` beside `const X = Y`.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Meaning {
    /// After the `extends` of a class.
    Value,
    /// After `implements`, after the `extends` of an interface, in the type of a property.
    Type,
}

/// Answers a world keeps: a number in a file, or that there is none. A file is known by its address, for a
/// world reads each once.
type Answers<K> = Mutex<HashMap<K, Option<(Place, usize)>>>;

/// What a world was asked of bases, with the answers.
#[derive(Default)]
pub struct Followed {
    /// What a module was asked, and the symbol that it was.
    modules: Answers<(usize, Vec<String>, Meaning)>,
    /// The class that the `extends` of a class names, and the one that is its base ([`World::base_class`]).
    pub clauses: Answers<(usize, usize)>,
    pub bases: Answers<(usize, usize)>,
}

/// A file as an answer holds it.
#[derive(Clone)]
pub enum Place {
    /// By its number in the project.
    In(usize),
    Out(Arc<Outside>),
}

/// Dotted names still to be read, the first of them, and the others.
type Path = Option<Rc<Part>>;

struct Part {
    name: Rc<str>,
    /// Its number in the question, and the number of its name: two parts of one name are two.
    id: u32,
    word: u32,
    rest: Path,
    /// The [`Goal::floor`] of the rest, where one was looking for it when this name was put before it.
    rest_floor: Option<usize>,
}

/// What `path` is, asked of a name or of a module.
struct Goal<'p> {
    at: At<'p>,
    of: Of,
    path: Path,
    /// How many goals waited when the first name of `path` was first looked for. The later ones are other
    /// places to look for it: where one has the name, they are not asked.
    floor: Option<usize>,
    /// How many goals waited when the first of the objects that are asked by what they spread was reached.
    object: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Of {
    /// A name of the file, by its symbol.
    Name(u32),
    /// The file as a module; with no path, the value that the module is.
    Module,
    /// What the file hands on by its `export *`, from this one of its exports on.
    Stars(usize),
}

/// One name asked for.
struct Question<'w, 'p> {
    world: &'w World<'p>,
    meaning: Meaning,
    /// What is still to be asked, the next last.
    waiting: Vec<Goal<'p>>,
    /// The [`Goal::object`] of what is asked now, and of what that leads to.
    object: Option<usize>,
    /// What was asked: a file by its address, a name of it, or a name that it has as a module, and the part to be
    /// read after that. The question ends at the first answer, so what is asked again had none. And as long as that
    /// part is still to be read, what stands before it is being asked.
    asked: HashSet<(usize, Of, u32, u32)>,
    parts: u32,
    words: HashMap<Rc<str>, u32>,
    /// How many were asked, in each file, and how many may be.
    count: HashMap<usize, usize>,
    left: usize,
}

impl RestFacts {
    /// The interfaces and the alias of one symbol, wherever they stand in the file.
    pub fn declared(&self, symbol: u32) -> impl Iterator<Item = &TypeFact> {
        let types = self.types.iter().chain(&self.inner_types);
        types.filter(move |t| t.symbol == symbol)
    }
}

impl At<'_> {
    /// The file, by its address: one file is read once in a world.
    pub fn address(&self) -> usize {
        match self {
            At::In(file) => std::ptr::from_ref(*file) as usize,
            At::Out(outside) => Arc::as_ptr(outside) as usize,
        }
    }
}

impl<'p> World<'p> {
    /// The answer kept for `key`, else the one that `ask` gives, kept.
    pub fn once<K: Eq + std::hash::Hash>(
        &self,
        answers: &Answers<K>,
        key: K,
        ask: impl FnOnce() -> Option<(At<'p>, usize)>,
    ) -> Option<(At<'p>, usize)> {
        if let Some(known) = self.kept_of(answers, &key) {
            return known;
        }
        let answer = ask();
        self.keep(answers, [key], answer.as_ref());
        answer
    }
    fn kept_of<K: Eq + std::hash::Hash>(
        &self,
        answers: &Answers<K>,
        key: &K,
    ) -> Option<Option<(At<'p>, usize)>> {
        let answers = answers.lock().unwrap_or_else(PoisonError::into_inner);
        let known = answers.get(key)?.as_ref();
        Some(known.map(|(place, number)| {
            let at = match place {
                Place::In(file) => At::In(&self.project.files[*file]),
                Place::Out(outside) => At::Out(Arc::clone(outside)),
            };
            (at, *number)
        }))
    }
    fn keep<K: Eq + std::hash::Hash>(
        &self,
        answers: &Answers<K>,
        keys: impl IntoIterator<Item = K>,
        answer: Option<&(At<'p>, usize)>,
    ) {
        let answer = answer.and_then(|(at, number)| {
            let place = match at {
                At::In(file) => Place::In(*self.index.get(file.path.as_str())?),
                At::Out(outside) => Place::Out(Arc::clone(outside)),
            };
            Some((place, *number))
        });
        let mut answers = answers.lock().unwrap_or_else(PoisonError::into_inner);
        answers.extend(keys.into_iter().map(|key| (key, answer.clone())));
    }
    /// What a heritage clause of `at` names.
    pub fn follow(&self, at: &At<'p>, heritage: &Heritage, meaning: Meaning) -> Option<Found<'p>> {
        self.follow_within(at, heritage, meaning, MOST)
    }
    fn follow_within(
        &self,
        at: &At<'p>,
        heritage: &Heritage,
        meaning: Meaning,
        most: usize,
    ) -> Option<Found<'p>> {
        if heritage.root.is_none() {
            self.lose("a base that is an expression, not a name");
            return None;
        }
        // The rule is refused: what else it asks is not told.
        if self.ran_out().is_some() {
            return None;
        }
        let lead = Lead {
            start: heritage.start.clone()?,
            path: heritage.path.clone(),
        };
        let mut question = Question::new(self, meaning, most);
        question.led(at, &lead, &None, None);
        question.answer().unwrap_or_else(|| {
            let _ = self.ran_out.set(question.spent(at, heritage));
            None
        })
    }
    /// Why the rule cannot be judged, where a name was not followed to its end (ADR-016).
    pub fn ran_out(&self) -> Option<&str> {
        self.ran_out.get().map(String::as_str)
    }
    /// `answer`, but where a name asked for it was not followed to its end: then why.
    pub fn followed_all<T>(&self, answer: Result<T, String>) -> Result<T, String> {
        match self.ran_out() {
            Some(why) => Err(why.to_string()),
            None => answer,
        }
    }
    /// The same where a type is meant, through each alias of a type to the type it is:
    /// `type FC<P> = FunctionComponent<P>`. Where one names what is not found, that name as written.
    pub fn unaliased(&self, at: &At<'p>, heritage: &Heritage) -> Result<Found<'p>, String> {
        let mut at = at.clone();
        let mut heritage = heritage.clone();
        let mut seen = HashSet::new();
        while let Some(found) = self.follow(&at, &heritage, Meaning::Type) {
            let named = {
                let mut declared = found.at.facts().rest.declared(found.symbol);
                declared.find_map(|t| t.named.clone())
            };
            let Some(named) = named else {
                return Ok(found);
            };
            // An alias of itself.
            if !seen.insert((found.at.address(), found.symbol)) {
                break;
            }
            at = found.at;
            heritage = named;
        }
        Err(heritage.text)
    }
}

/// The names of a path, one after the other.
fn parts(path: &Path) -> impl Iterator<Item = &Rc<Part>> {
    std::iter::successors(path.as_ref(), |part| part.rest.as_ref())
}

/// What stands for a path among the parts of a question: its first one, 0 for none.
fn id(path: &Path) -> u32 {
    path.as_ref().map_or(0, |part| part.id)
}

impl<'w, 'p> Question<'w, 'p> {
    fn new(world: &'w World<'p>, meaning: Meaning, most: usize) -> Question<'w, 'p> {
        Question {
            world,
            meaning,
            waiting: Vec::new(),
            object: None,
            asked: HashSet::new(),
            parts: 0,
            words: HashMap::new(),
            count: HashMap::new(),
            left: most,
        }
    }
    /// What the goals lead to; `None` where too many were asked.
    fn answer(&mut self) -> Option<Option<Found<'p>>> {
        // The modules whose answer is the whole question's: nothing else waited when they were asked.
        let modules = &self.world.followed.modules;
        let mut same: Vec<(usize, Vec<String>, Meaning)> = Vec::new();
        let mut answer = None;
        while let Some(mut goal) = self.waiting.pop() {
            if !matches!(goal.of, Of::Stars(_)) {
                if !self.first(&goal) {
                    continue;
                }
                *self.count.entry(goal.at.address()).or_default() += 1;
                self.left = self.left.checked_sub(1)?;
            }
            if goal.path.is_some() {
                goal.floor.get_or_insert(self.waiting.len());
            }
            self.object = goal.object.map(|object| object.min(self.waiting.len()));
            if matches!(goal.of, Of::Module) && self.waiting.is_empty() {
                let names = parts(&goal.path).map(|p| p.name.to_string()).collect();
                let key = (goal.at.address(), names, self.meaning);
                if let Some(known) = self.world.kept_of(modules, &key) {
                    answer = known;
                    break;
                }
                same.push(key);
            }
            match goal.of {
                Of::Name(symbol) => {
                    if self.name(&goal, symbol) {
                        answer = Some((goal.at, symbol as usize));
                        break;
                    }
                }
                Of::Module => self.module(&goal),
                Of::Stars(from) => self.stars(&goal, from),
            }
        }
        self.world.keep(modules, same, answer.as_ref());
        Some(answer.and_then(|(at, symbol)| {
            let symbol = u32::try_from(symbol).ok()?;
            Some(Found { at, symbol })
        }))
    }
    /// Whether this was not asked before, and is not a part of what is being asked: a member of `a`, where `a` is
    /// `{ ...b.x }` and `b` is `{ ...a.y }`.
    fn first(&mut self, goal: &Goal<'p>) -> bool {
        let (word, rest) = match (goal.of, &goal.path) {
            (Of::Module, Some(part)) => (part.word, &part.rest),
            (_, path) => (0, path),
        };
        let asked = |part| (goal.at.address(), goal.of, word, part);
        let mut after = parts(rest).map(|part| part.id).chain([0]);
        let anew = !after.any(|part| self.asked.contains(&asked(part)));
        anew && self.asked.insert(asked(id(rest)))
    }
    /// A place has the first name of the path: the others are not asked for it.
    fn has(&mut self, goal: &Goal<'p>) {
        self.waiting.truncate(goal.floor.unwrap_or(usize::MAX));
    }
    /// What is asked now is not known. An object that spreads it may have the name by it, so what stands before
    /// that in the object is not asked: a base that is not known is none, and never another.
    fn unknown(&mut self) {
        self.waiting.truncate(self.object.unwrap_or(usize::MAX));
    }
    /// `path` with one more name to read before it.
    fn before(&mut self, name: &str, path: &Path, floor: Option<usize>) -> Path {
        self.parts += 1;
        let (name, word) = match self.words.get_key_value(name) {
            Some((name, word)) => (Rc::clone(name), *word),
            None => {
                let name: Rc<str> = Rc::from(name);
                self.words.insert(Rc::clone(&name), self.parts);
                (name, self.parts)
            }
        };
        Some(Rc::new(Part {
            name,
            id: self.parts,
            word,
            rest: path.clone(),
            rest_floor: floor,
        }))
    }
    fn wait(&mut self, at: &At<'p>, of: Of, path: &Path, floor: Option<usize>) {
        self.waiting.push(Goal {
            at: at.clone(),
            of,
            path: path.clone(),
            floor,
            object: self.object,
        });
    }
    /// Asks for `path` of a name of the file; true where the name is what is looked for.
    fn name(&mut self, goal: &Goal<'p>, symbol: u32) -> bool {
        let Goal {
            at, path, floor, ..
        } = goal;
        let facts = at.facts();
        if let Some(import) = facts.import_bindings.iter().find(|b| b.symbol == symbol) {
            match self.world.target(at, &import.specifier) {
                None => {
                    let why = "the module a name is imported from was not found";
                    self.world.lose(why);
                    self.unknown();
                }
                Some(module) if import.namespace => self.wait(&module, Of::Module, path, *floor),
                Some(module) => {
                    let name = import.imported.as_deref().unwrap_or("default");
                    self.imported(&module, name, path, *floor);
                }
            }
            return false;
        }
        let another = match self.meaning {
            Meaning::Value => facts.leads.constants.get(&symbol),
            Meaning::Type => None,
        };
        if let Some(lead) = another.or_else(|| facts.leads.aliases.get(&symbol)) {
            self.led(at, lead, path, *floor);
            return false;
        }
        let Some(part) = path else {
            let types = self.meaning == Meaning::Type;
            let class = || facts.classes.iter().any(|c| c.extra.symbol == Some(symbol));
            return class() || types && facts.rest.declared(symbol).next().is_some();
        };
        let members = facts.leads.members.get(&symbol);
        let named = members.into_iter().flatten().rev();
        let named: Vec<_> = named.filter(|(name, _)| **name == *part.name).collect();
        if !named.is_empty() {
            self.has(goal);
        } else if facts.leads.unknown.contains(&symbol) {
            self.unknown();
        }
        for (_, lead) in named {
            self.led_to(at, lead.as_ref(), &part.rest, part.rest_floor);
        }
        false
    }
    /// Asks for `path` of what a name leads to, where that is known.
    fn led_to(&mut self, at: &At<'p>, lead: Option<&Lead>, path: &Path, floor: Option<usize>) {
        match lead {
            Some(lead) => self.led(at, lead, path, floor),
            None => self.unknown(),
        }
    }
    fn led(&mut self, at: &At<'p>, lead: &Lead, path: &Path, floor: Option<usize>) {
        let of = match &lead.start {
            Start::Symbol(symbol) => Some((at.clone(), Of::Name(*symbol))),
            Start::Module(specifier) => {
                let module = self.world.target(at, specifier);
                module.map(|module| (module, Of::Module))
            }
        };
        let Some((at, of)) = of else {
            return self.unknown();
        };
        let (mut path, mut floor) = (path.clone(), floor);
        for name in lead.path.iter().rev() {
            path = self.before(name, &path, floor.take());
        }
        self.wait(&at, of, &path, floor);
    }
    /// Asks for `path` of the name `name` that is imported from a module. A CommonJS module's default is the
    /// module, unless it says that it was an ES module.
    fn imported(&mut self, module: &At<'p>, name: &str, path: &Path, floor: Option<usize>) {
        let commonjs = &module.facts().commonjs;
        let whole = name == "default"
            && self.world.project.takes_js.synthetic_default
            && !commonjs.is_empty()
            && !commonjs.iter().any(|e| e.name == "__esModule");
        if whole {
            self.wait(module, Of::Module, path, floor);
        } else {
            let path = self.before(name, path, floor);
            self.wait(module, Of::Module, &path, None);
        }
    }
    /// Asks for `path` of a module; with none, of the value that the module is.
    fn module(&mut self, goal: &Goal<'p>) {
        let Goal {
            at, path, floor, ..
        } = goal;
        let facts = at.facts();
        let leads = &facts.leads;
        let Some(Part {
            name,
            rest,
            rest_floor,
            ..
        }) = path.as_deref()
        else {
            if let Some(lead) = &leads.whole {
                self.led(at, lead, path, *floor);
            }
            return;
        };
        if let Some(export) = facts.exports.iter().find(|e| *e.name == **name) {
            self.has(goal);
            if let Some(symbol) = export.local {
                self.wait(at, Of::Name(symbol), rest, *rest_floor);
                return;
            }
            let from = export.from.as_deref();
            let module = from.and_then(|from| self.world.target(at, from));
            match (module, export.imported.as_deref()) {
                (Some(module), Some("*")) => self.wait(&module, Of::Module, rest, *rest_floor),
                (Some(module), Some(name)) => self.imported(&module, name, rest, *rest_floor),
                _ => {}
            }
            return;
        }
        let handed = leads.handed.get(&**name);
        let named = || facts.commonjs.iter().any(|e| *e.name == **name);
        if handed.is_some() || leads.whole.is_none() && named() {
            self.has(goal);
            self.led_to(at, handed.and_then(Option::as_ref), rest, *rest_floor);
            return;
        }
        // What is asked first waits last. An `export *` hands on no `default`, and a module that hands out no
        // `default` is its own.
        if &**name != "default" {
            self.wait(at, Of::Stars(0), path, *floor);
        } else if leads.whole.is_some() || !leads.handed.is_empty() {
            self.wait(at, Of::Module, rest, *rest_floor);
        }
        if !leads.spread.is_empty() {
            self.object.get_or_insert(self.waiting.len());
        }
        for lead in &leads.spread {
            self.led_to(at, lead.as_ref(), path, *floor);
        }
        if let Some(lead) = &leads.whole {
            self.led(at, lead, path, *floor);
        }
    }
    /// Asks for `path` of the next module that an `export *` hands on, and of those after it.
    fn stars(&mut self, goal: &Goal<'p>, from: usize) {
        let exports = &goal.at.facts().exports;
        let mut left = exports.iter().enumerate().skip(from);
        let Some((at, star)) = left.find(|(_, e)| e.name == "*") else {
            return;
        };
        self.wait(&goal.at, Of::Stars(at + 1), &goal.path, goal.floor);
        let source = star.from.as_deref();
        if let Some(module) = source.and_then(|from| self.world.target(&goal.at, from)) {
            self.wait(&module, Of::Module, &goal.path, goal.floor);
        }
    }
    /// What a question that gave up says: the base it was about, and the files where it asked the most.
    fn spent(&self, at: &At<'p>, heritage: &Heritage) -> String {
        let outside = self.world.outside.lock();
        let outside = outside.unwrap_or_else(PoisonError::into_inner);
        let inside = self.world.project.files.iter().map(At::In);
        let outside = outside.values().flatten().cloned().map(At::Out);
        let mut most: Vec<(usize, String)> = inside
            .chain(outside)
            .filter_map(|at| Some((*self.count.get(&at.address())?, at.path().to_string())))
            .collect();
        most.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let most: Vec<String> = most
            .iter()
            .take(3)
            .map(|(count, path)| format!("{path} ({count})"))
            .collect();
        format!(
            "what `{}` in {} names was not found out: {} names were asked, and there were more. The most of them in {}\nFix: have these files import what they use from where it is declared, in place of handing on each other's members, or leave {} out of what the rule selects",
            heritage.text,
            at.path(),
            self.count.values().sum::<usize>() - 1,
            most.join(", "),
            at.path(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Files = Vec<(String, String)>;

    /// What `ask` answers of `a.ts`, in a project of `files`.
    fn over<T>(name: &str, files: &Files, ask: impl Fn(&World, &At) -> T) -> T {
        let dir = std::env::temp_dir().join(format!("eess-ts-1191-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let config = r#"{ "compilerOptions": { "module": "esnext", "moduleResolution": "node10", "esModuleInterop": true, "allowJs": true }, "include": ["*"] }"#;
        std::fs::write(dir.join("tsconfig.json"), config).unwrap();
        for (file, text) in files {
            std::fs::write(dir.join(file), text).unwrap();
        }
        let dir = std::fs::canonicalize(&dir).unwrap();
        let config = dir.join("tsconfig.json").to_string_lossy().into_owned();
        let plan = serde_json::json!({ "chain": [{ "name": "project", "args": [config] }] });
        let project = crate::loading::shared(&plan, &dir.to_string_lossy()).unwrap();
        let world = World::new(&project);
        let at = world.at(&dir.join("a.ts").to_string_lossy()).unwrap();
        let answer = ask(&world, &at);
        std::fs::remove_dir_all(&dir).unwrap();
        answer
    }
    /// What the first class of `a.ts` extends, and how many names each file was asked for it, in their order.
    fn asked(
        world: &World,
        at: &At,
        most: usize,
    ) -> (Option<Option<String>>, Vec<(String, usize)>) {
        let clause = at.facts().classes[0].extra.extends.clone().unwrap();
        let lead = Lead {
            start: clause.start.unwrap(),
            path: clause.path,
        };
        let mut question = Question::new(world, Meaning::Value, most);
        question.led(at, &lead, &None, None);
        let answer = question.answer().map(|found| {
            found.map(|found| {
                let class = &found.at.facts().classes[found.class().unwrap()];
                class.name.clone().unwrap()
            })
        });
        let files = world.project.files.iter();
        let mut count: Vec<(String, usize)> = files
            .filter_map(|file| {
                let name = file.path.rsplit('/').next()?.to_string();
                Some((name, *question.count.get(&At::In(file).address())?))
            })
            .collect();
        count.sort();
        (answer, count)
    }
    /// The base of [`asked`], and the counts alone.
    fn steps(name: &str, files: &Files) -> (Option<String>, Vec<usize>) {
        let (answer, count) = over(name, files, |world, at| asked(world, at, MOST));
        (answer.unwrap(), count.into_iter().map(|(_, n)| n).collect())
    }
    /// `count` files, each with what `text` writes of the others.
    fn ring(count: usize, extension: &str, text: impl Fn(&[String]) -> String) -> Files {
        let all = (0..count).map(|i| format!("s{i}")).collect::<Vec<_>>();
        let files = all.iter().map(|own| {
            let others: Vec<String> = all.iter().filter(|o| *o != own).cloned().collect();
            (format!("{own}.{extension}"), text(&others))
        });
        let uses = "import { Base } from './s0'\nclass A extends Base {}\n";
        files
            .chain([("a.ts".to_string(), uses.to_string())])
            .collect()
    }

    /// Barrels that hand on each other are asked once each, whether the base is behind them or not.
    #[test]
    fn barrels_that_hand_on_each_other_are_asked_once() {
        let each = |o: &String| format!("export * from './{o}'\n");
        let of = |others: &[String]| others.iter().map(each).collect::<String>();
        let once = vec![1; 41];
        assert_eq!(steps("stars", &ring(40, "ts", of)), (None, once.clone()));

        // The last of them alone hands on the file of the class.
        let mut barrels = ring(40, "ts", of);
        barrels[39].1.push_str("export * from './v'\n");
        barrels.push(("v.ts".to_string(), "export class Base {}\n".to_string()));
        let (found, count) = steps("stars-found", &barrels);
        assert_eq!(found.as_deref(), Some("Base"));
        // `v` is asked for the name, and then the name is asked what it is.
        assert_eq!(count, [once, vec![2]].concat());

        let each = |o: &String| format!("...require('./{o}'), ");
        let of = |others: &[String]| others.iter().map(each).collect::<String>();
        let spread = ring(8, "js", |others| {
            format!("module.exports = {{ {} }}\n", of(others))
        });
        assert_eq!(steps("spread", &spread), (None, vec![1; 9]));
    }
    /// A module that is a member of what is being asked for has no answer: it would be asked for ever longer names.
    #[test]
    fn a_name_that_grows_on_its_way_ends() {
        let default = ring(2, "js", |others| {
            format!("module.exports = require('./{}').default\n", others[0])
        });
        assert_eq!(steps("default", &default), (None, vec![1, 3, 2]));
        let grown = ring(2, "js", |others| {
            let other = &others[0];
            format!("module.exports = {{ ...require('./{other}').x, ...require('./{other}').y }}\n")
        });
        assert_eq!(steps("grown", &grown), (None, vec![1, 6, 4]));
    }
    /// The answer of a module is kept for the next that asks it the same.
    #[test]
    fn a_module_is_asked_the_same_once_in_a_world() {
        let files = vec![
            ("s0.ts".to_string(), "export * from './s1'\n".to_string()),
            ("s1.ts".to_string(), "export * from './v'\n".to_string()),
            ("v.ts".to_string(), "export class Base {}\n".to_string()),
            (
                "a.ts".to_string(),
                "import { Base } from './s0'\nclass A extends Base {}\n".to_string(),
            ),
        ];
        let base = Some(Some("Base".to_string()));
        let named = |of: &[(&str, usize)]| -> Vec<(String, usize)> {
            of.iter()
                .map(|(file, n)| ((*file).to_string(), *n))
                .collect()
        };
        over("kept", &files, |world, at| {
            let all = named(&[("a.ts", 1), ("s0.ts", 1), ("s1.ts", 1), ("v.ts", 2)]);
            assert_eq!(asked(world, at, MOST), (base.clone(), all));
            let again = named(&[("a.ts", 1), ("s0.ts", 1)]);
            assert_eq!(asked(world, at, MOST), (base.clone(), again));
        });
    }
    /// Where a question gives up, the rule is told so, and nothing that was asked is kept as an answer.
    #[test]
    fn a_question_that_gives_up_says_so() {
        let mut files: Files = (0..9)
            .map(|i| {
                (
                    format!("s{i}.ts"),
                    format!("export * from './s{}'\n", i + 1),
                )
            })
            .collect();
        files.push(("s9.ts".to_string(), "export class Base {}\n".to_string()));
        files.push((
            "a.ts".to_string(),
            "import { Base } from './s0'\nclass A extends Base {}\n".to_string(),
        ));
        over("spent", &files, |world, at| {
            let clause = at.facts().classes[0].extra.extends.clone().unwrap();
            assert_eq!(world.followed_all(Ok(1)), Ok(1));
            assert!(
                world
                    .follow_within(at, &clause, Meaning::Value, 5)
                    .is_none()
            );
            let why = world.followed_all(Ok(1)).unwrap_err();
            let dir = at.path().strip_suffix("/a.ts").unwrap();
            assert_eq!(
                why.replace(dir, ""),
                "what `Base` in /a.ts names was not found out: 5 names were asked, and there were more. The most of them in /a.ts (1), /s0.ts (1), /s1.ts (1)\nFix: have these files import what they use from where it is declared, in place of handing on each other's members, or leave /a.ts out of what the rule selects"
            );
            assert!(world.follow(at, &clause, Meaning::Value).is_none());
            let next = World::keeping(world.project, None);
            assert!(next.follow(at, &clause, Meaning::Value).is_some());
        });
    }

    /// Each form of a base, by the files beside `a.ts`, what `a.ts` writes, and which of `Root`, `Top` and
    /// `Other` the class `A` extends or implements. `a-base-behind-export-equals-is-followed.test.ts` asks the
    /// same and more through the public door, beside ts-morph.
    #[test]
    fn each_form_of_a_base_is_followed() {
        const CLASSES: &str = "class Root {}\nclass Base extends Root {}\n";
        const SPACE: &str = "declare namespace N {\n  export class Root {}\n  export class Base extends Root {}\n  export interface Top {}\n  export interface Props<T = 1> extends Top {}\n  export type Alias<T> = Props<T>\n  export namespace M { class Base extends Root {} }\n  export import Z = N.Base\n  export { Base as Y }\n}\nexport = N\n";
        const TWO: &str = "class Other {}\ninterface Top {}\ninterface X extends Top {}\nconst X = Other\ntype P = X\nconst P = Other\n";
        let with = |file: &str, text: &str| vec![(file.to_string(), format!("{CLASSES}{text}"))];
        let space = || vec![("n.d.ts".to_string(), SPACE.to_string())];
        let object = || with("n.js", "module.exports = { Base }\n");
        let module = || with("n.ts", "export { Base }\nexport default Base\n");
        let also = |mut files: Files, file: &str, text: &str| {
            files.push((file.to_string(), text.to_string()));
            files
        };
        let import = "import { X } from './m'\nclass A extends X {}";
        let forms: [(Files, &str, &str); 37] = [
            (
                object(),
                "import { Base as X } from './n'\nclass A extends X {}",
                "Root",
            ),
            (
                object(),
                "import n from './n'\nclass A extends n.Base {}",
                "Root",
            ),
            (
                object(),
                "import n = require('./n')\nclass A extends n['Base'] {}",
                "",
            ),
            (
                also(
                    object(),
                    "m.js",
                    "module.exports = { ...require('./n'), X: 1 }\n",
                ),
                "import { Base } from './m'\nclass A extends Base {}",
                "Root",
            ),
            (
                also(object(), "m.js", "exports.X = require('./n').Base\n"),
                import,
                "Root",
            ),
            (
                also(object(), "m.js", "exports.X = require('./n')['Base']\n"),
                import,
                "Root",
            ),
            (
                also(
                    object(),
                    "m.js",
                    "const { Base: X } = require('./n')\nmodule.exports = { X }\n",
                ),
                import,
                "Root",
            ),
            (
                also(
                    object(),
                    "m.js",
                    "const [X] = require('./n')\nmodule.exports = { X }\n",
                ),
                import,
                "",
            ),
            (
                with("n.js", "exports.default = Base\n"),
                "import n from './n'\nclass A extends n.default {}",
                "Root",
            ),
            (
                with("n.js", "module.exports = Base\nBase.X = Base\n"),
                "import X from './n'\nclass A extends X.X {}",
                "Root",
            ),
            (
                with("n.js", "module.exports = Base\n"),
                "import * as X from './n'\nclass A extends X {}",
                "Root",
            ),
            (
                with("n.ts", "export = Base\n"),
                "import X = require('./n')\nclass A extends X {}",
                "Root",
            ),
            (
                space(),
                "import { Base } from './n'\nclass A extends Base {}",
                "Root",
            ),
            (
                space(),
                "import n from './n'\nclass A extends n.M.Base {}",
                "Root",
            ),
            (
                space(),
                "import * as n from './n'\nclass A extends n.Y {}",
                "Root",
            ),
            (
                space(),
                "import * as n from './n'\nclass A extends n.Z {}",
                "Root",
            ),
            (
                space(),
                "import * as n from './n'\nclass A extends n.None {}",
                "",
            ),
            (
                space(),
                "import * as n from './n'\nclass A implements n.Alias<1> {}",
                "Top",
            ),
            (
                space(),
                "type P<T> = import('./n').Props<T>\nclass A implements P<1> {}\nexport {}",
                "Top",
            ),
            (
                space(),
                "import * as n from './n'\nimport X = n.M.Base\nclass A extends X {}",
                "Root",
            ),
            (
                module(),
                "import * as n from './n'\nconst X = n.Base\nclass A extends X {}",
                "Root",
            ),
            (
                module(),
                "import * as n from './n'\nconst o = { X: n.Base, y: 1 }\nclass A extends o.X {}",
                "Root",
            ),
            (
                module(),
                "const { Base: X } = await import('./n')\nclass A extends X {}\nexport {}",
                "Root",
            ),
            (
                also(
                    module(),
                    "m.ts",
                    "export * from './n'\nexport * as M from './n'\n",
                ),
                "import { Base, M } from './m'\nclass A extends Base {}\nclass B extends M.Base {}",
                "Root",
            ),
            (
                also(module(), "m.ts", "export * from './n'\n"),
                "import X from './m'\nclass A extends X {}",
                "",
            ),
            (
                also(module(), "m.ts", "export { default as X } from './n'\n"),
                import,
                "Root",
            ),
            (
                with(
                    "m.ts",
                    "interface Mixed {}\ndeclare const X: (new () => Mixed) & (typeof Base)\nexport { X }\n",
                ),
                import,
                "Root",
            ),
            (
                with(
                    "m.ts",
                    "declare const X: typeof Base & typeof Root\nexport { X }\n",
                ),
                import,
                "",
            ),
            (
                vec![],
                "namespace N { export class Root {}\n  export namespace M { export class Base extends Root {} } }\nnamespace N { export class A extends M.Base {} }",
                "Root",
            ),
            (
                vec![],
                "declare global { namespace N { class Root {}\n class Base extends Root {} } }\ndeclare module 'x' { namespace M { class Base {} } }\nclass A extends N.Base {}\nexport {}",
                "",
            ),
            (with("m.ts", TWO), "class A {}\nexport {}", ""),
            (
                vec![("m.ts".to_string(), format!("{TWO}export {{ X, P }}\n"))],
                "import { X, P } from './m'\nclass A extends X implements P {}",
                "Top Other",
            ),
            (
                vec![],
                "class Root {}\ninterface Top {}\nnamespace N { export interface Base extends Top {} }\nconst N = { Base: Root }\nclass A implements N.Base {}",
                "Top",
            ),
            (
                vec![],
                "class Root {}\nclass Base extends Root {}\ninterface A extends Base {}\nclass A {}",
                "Root",
            ),
            (
                module(),
                "import { Base } from './n'\ndeclare function mixed<T>(base: T, x: number): T\nclass A extends mixed(Base, 1) {}",
                "Root",
            ),
            (
                vec![],
                "function f() { interface Top {}\n type P = (Top)\n class A implements P {} }",
                "Top",
            ),
            (
                vec![],
                "type P = Q\ntype Q = P\nclass A implements P {}",
                "",
            ),
        ];
        for (i, (files, text, expected)) in forms.into_iter().enumerate() {
            let files = also(files, "a.ts", &format!("{text}\n"));
            let found = over(&format!("form-{i}"), &files, |world, at| {
                let named = |c: &crate::reader::ClassFact| c.name.as_deref() == Some("A");
                let class = at.facts().classes.iter().position(named).unwrap();
                let is = |name: &&str| {
                    world.extends(at, class, name) || world.implements(at, class, name)
                };
                let names = ["Root", "Top", "Other"].into_iter().filter(is);
                names.collect::<Vec<_>>().join(" ")
            });
            assert_eq!(found, expected, "{text}");
        }
    }

    /// Bug 1199: of an object, what stands before a spread or a value that is not followed is no base: the later
    /// one may have the name. What stands after it is.
    #[test]
    fn what_an_object_may_have_later_is_not_known() {
        const HEAD: &str = "class Root {}\nclass Other {}\nclass Base extends Root {}\nclass Second extends Other {}\nconst y = { Base }\nconst none = { q: 1 }\nconst called = f()\nconst gone = require('./gone')\nconst spread = { ...called }\nconst own = { Base: class {} }\n";
        let forms = [
            ("{ Base: Second, ...y }", ""),
            ("{ ...y, Base: Second, ...none }", ""),
            ("{ ...y, Base: Second }", "Other"),
            ("{ ...y, ...none }", "Root"),
            ("{ ...f(), ...y }", "Root"),
            ("{ ...y, ...f() }", ""),
            ("{ ...y, ...called }", ""),
            ("{ ...y, ...gone }", ""),
            ("{ ...y, ...spread }", ""),
            ("{ ...y, ...own }", ""),
            ("{ ...y, ...require('./gone') }", ""),
            ("{ ...y, ...require('./named') }", ""),
            ("{ ...y, ...require('./value') }", ""),
            ("{ ...y, ...require('./handed') }", ""),
            ("{ ...y, Base: class {} }", ""),
        ];
        for (i, (object, expected)) in forms.into_iter().enumerate() {
            let files = [
                ("named.js", "exports.Base = class {}\n".to_string()),
                ("value.js", "module.exports = f()\n".to_string()),
                (
                    "handed.ts",
                    "import { Base } from './gone'\nexport { Base }\n".to_string(),
                ),
                ("m.js", format!("{HEAD}module.exports = {object}\n")),
                (
                    "a.ts",
                    "import { Base } from './m'\nclass A extends Base {}\n".to_string(),
                ),
            ];
            let files = files.map(|(file, text)| (file.to_string(), text)).to_vec();
            let found = over(&format!("object-{i}"), &files, |world, at| {
                let is = |name: &&str| world.extends(at, 0, name);
                let names = ["Root", "Other"].into_iter().filter(is);
                names.collect::<Vec<_>>().join(" ")
            });
            assert_eq!(found, expected, "{object}");
        }
    }

    /// The names a module exports, each once: those of an `export`, and those that a CommonJS module assigns.
    #[test]
    fn the_names_of_a_module_are_told_once() {
        let names = |text: &str| {
            let files = vec![
                ("m.js".to_string(), text.to_string()),
                ("a.ts".to_string(), "export * from './m'\n".to_string()),
            ];
            let name = format!("names-{}", text.len());
            over(&name, &files, |world, at| {
                let told = |of: &At| {
                    let mut out = Vec::new();
                    world.export_names(of, &mut std::collections::HashSet::new(), &mut out);
                    out.join(" ")
                };
                let module = world.target(at, "./m").unwrap();
                (told(&module), told(at))
            })
        };
        let said = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(
            names("exports.b = 1\nexports.a = 1\nexports.b = 2\n"),
            said("b a", "b a")
        );
        // What the one value has that the module is, an `export *` does not hand on.
        assert_eq!(
            names("class K { static s = 1 }\nmodule.exports = K\nexports.a = 1\n"),
            said("s a", "a")
        );
    }
}

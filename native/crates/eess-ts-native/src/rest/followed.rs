//! A name followed to the class, the interface or the alias it is, across files (bug 1191): through the
//! file's own names and namespaces, its imports, and what another module hands out, by an `export`, by
//! `export =` or by `module.exports`.
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use super::{At, Found, Heritage, RestFacts, TypeFact, World};
use crate::reader::leads::{Lead, Start};

/// A name that leads through more names than this leads nowhere.
const DEEPEST: u32 = 32;
/// A name that takes more steps than this leads nowhere: one that grows on its way, as over two files that
/// each spread a member of the other.
const MOST: u32 = 100_000;
/// A question of so few steps remembers nothing: to remember costs more than most questions do.
const FEW: u32 = 1_000;

/// What a name is read as, for a type and a value may have one name: `interface X {}` beside `const X = Y`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Meaning {
    /// After the `extends` of a class.
    Value,
    /// After `implements`, after the `extends` of an interface, in the type of a property.
    Type,
}

/// One name asked for.
struct Question<'w, 'p> {
    world: &'w World<'p>,
    meaning: Meaning,
    /// After [`FEW`] steps, each module that hands on what others have, with what was asked of it. The question
    /// ends at the first answer, so one asked the same again had none. Barrels that hand each other on would
    /// else be asked by every way round: a power of [`DEEPEST`].
    asked: RefCell<HashSet<(String, Vec<String>)>>,
    /// How many names and modules were asked.
    steps: Cell<u32>,
}

impl RestFacts {
    /// The interfaces and the alias of one symbol, wherever they stand in the file.
    pub fn declared(&self, symbol: u32) -> impl Iterator<Item = &TypeFact> {
        let types = self.types.iter().chain(&self.inner_types);
        types.filter(move |t| t.symbol == symbol)
    }
}

impl<'p> World<'p> {
    /// What a heritage clause of `at` names.
    pub fn follow(&self, at: &At<'p>, heritage: &Heritage, meaning: Meaning) -> Option<Found<'p>> {
        if heritage.root.is_none() {
            self.lose("a base that is an expression, not a name");
            return None;
        }
        let lead = Lead {
            start: heritage.start.clone()?,
            path: heritage.path.clone(),
        };
        Question::new(self, meaning).led(at, &lead, &[], 0)
    }
    /// The same where a type is meant, through each alias of a type to the type it is:
    /// `type FC<P> = FunctionComponent<P>`. Where one names what is not found, that name as written.
    pub fn unaliased(&self, at: &At<'p>, heritage: &Heritage) -> Result<Found<'p>, String> {
        let mut at = at.clone();
        let mut heritage = heritage.clone();
        for _ in 0..DEEPEST {
            let Some(found) = self.follow(&at, &heritage, Meaning::Type) else {
                break;
            };
            let named = {
                let mut declared = found.at.facts().rest.declared(found.symbol);
                declared.find_map(|t| t.named.clone())
            };
            let Some(named) = named else {
                return Ok(found);
            };
            at = found.at;
            heritage = named;
        }
        Err(heritage.text)
    }
}

impl<'w, 'p> Question<'w, 'p> {
    fn new(world: &'w World<'p>, meaning: Meaning) -> Question<'w, 'p> {
        Question {
            world,
            meaning,
            asked: RefCell::default(),
            steps: Cell::new(0),
        }
    }
    /// What `path` is, read of the name `symbol` of a file.
    fn stands(&self, at: &At<'p>, symbol: u32, path: &[String], depth: u32) -> Option<Found<'p>> {
        self.step(depth)?;
        let facts = at.facts();
        if let Some(import) = facts.import_bindings.iter().find(|b| b.symbol == symbol) {
            let Some(module) = self.world.target(at, &import.specifier) else {
                self.world
                    .lose("the module a name is imported from was not found");
                return None;
            };
            if import.namespace {
                return self.handed(&module, path, depth + 1);
            }
            let name = import.imported.as_deref().unwrap_or("default");
            return self.imported(&module, name, path, depth + 1);
        }
        let another = match self.meaning {
            Meaning::Value => facts.leads.constants.get(&symbol),
            Meaning::Type => None,
        };
        if let Some(lead) = another.or_else(|| facts.leads.aliases.get(&symbol)) {
            return self.led(at, lead, path, depth);
        }
        let Some((name, rest)) = path.split_first() else {
            let found = Found {
                at: at.clone(),
                symbol,
            };
            let types = self.meaning == Meaning::Type;
            let is =
                found.class().is_some() || types && facts.rest.declared(symbol).next().is_some();
            return is.then_some(found);
        };
        let members = facts.leads.members.get(&symbol)?.iter();
        members
            .filter(|(member, _)| member == name)
            .find_map(|(_, lead)| self.led(at, lead, rest, depth))
    }
    /// What `path` is, read of what a name leads to.
    fn led(&self, at: &At<'p>, lead: &Lead, path: &[String], depth: u32) -> Option<Found<'p>> {
        let path = [&lead.path, path].concat();
        match &lead.start {
            Start::Symbol(symbol) => self.stands(at, *symbol, &path, depth + 1),
            Start::Module(specifier) => {
                self.handed(&self.world.target(at, specifier)?, &path, depth + 1)
            }
        }
    }
    /// What `path` is, read of the name `name` that is imported from a module. A CommonJS module's default is
    /// the module, unless it says that it was an ES module.
    fn imported(
        &self,
        module: &At<'p>,
        name: &str,
        path: &[String],
        depth: u32,
    ) -> Option<Found<'p>> {
        let commonjs = &module.facts().commonjs;
        let whole = name == "default"
            && self.world.project.takes_js.synthetic_default
            && !commonjs.is_empty()
            && !commonjs.iter().any(|e| e.name == "__esModule");
        if whole {
            return self.handed(module, path, depth);
        }
        let name = std::iter::once(name.to_string());
        let path: Vec<String> = name.chain(path.iter().cloned()).collect();
        self.handed(module, &path, depth)
    }
    /// What `path` is, read of a module; with none, the value that the module is.
    fn handed(&self, at: &At<'p>, path: &[String], depth: u32) -> Option<Found<'p>> {
        self.step(depth)?;
        let facts = at.facts();
        let leads = &facts.leads;
        let whole = |path| self.led(at, leads.whole.as_ref()?, path, depth);
        let Some((name, rest)) = path.split_first() else {
            return whole(path);
        };
        if let Some(export) = facts.exports.iter().find(|e| e.name == *name) {
            if let Some(symbol) = export.local {
                return self.stands(at, symbol, rest, depth + 1);
            }
            let module = self.world.target(at, export.from.as_deref()?)?;
            return match export.imported.as_deref()? {
                "*" => self.handed(&module, rest, depth + 1),
                imported => self.imported(&module, imported, rest, depth + 1),
            };
        }
        if let Some(lead) = leads.handed.get(name) {
            return self.led(at, lead, rest, depth);
        }
        let spread = || {
            let mut spread = leads.spread.iter().rev();
            spread.find_map(|lead| self.led(at, lead, path, depth))
        };
        let forwarded = || {
            // An `export *` hands on no `default`.
            let stars = facts
                .exports
                .iter()
                .filter(|e| e.name == "*" && name != "default");
            stars
                .filter_map(|star| self.world.target(at, star.from.as_deref()?))
                .find_map(|module| self.handed(&module, path, depth + 1))
        };
        // A module that hands out no `default` is its own.
        let itself = || {
            let is = name == "default" && (leads.whole.is_some() || !leads.handed.is_empty());
            is.then(|| self.handed(at, rest, depth + 1)).flatten()
        };
        let hands_on = || {
            let star = || facts.exports.iter().any(|e| e.name == "*");
            leads.whole.is_some() || !leads.spread.is_empty() || star()
        };
        if self.steps.get() > FEW && hands_on() && !self.first(at, path) {
            return None;
        }
        let read = whole(path).or_else(spread);
        read.or_else(itself).or_else(forwarded)
    }
    /// Whether a module is asked this for the first time, of what is remembered.
    fn first(&self, at: &At<'p>, path: &[String]) -> bool {
        let asked = (at.path().to_string(), path.to_vec());
        self.asked.borrow_mut().insert(asked)
    }
    /// One step more, where it is not one too many.
    fn step(&self, depth: u32) -> Option<()> {
        self.steps.set(self.steps.get() + 1);
        (depth <= DEEPEST && self.steps.get() <= MOST).then_some(())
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
    /// How many steps it took to find that the first class of `a.ts` extends no class.
    fn steps(name: &str, files: &Files) -> u32 {
        over(name, files, |world, at| {
            let clause = at.facts().classes[0].extra.extends.clone().unwrap();
            let lead = Lead {
                start: clause.start.unwrap(),
                path: clause.path,
            };
            let question = Question::new(world, Meaning::Value);
            assert!(question.led(at, &lead, &[], 0).is_none());
            question.steps.get()
        })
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

    /// Eight barrels that hand on each other: past the first steps each is asked once, and asks its seven, with
    /// what is left to ask of those on the way. By every way round it is seven to the power of the depth.
    #[test]
    fn barrels_that_hand_on_each_other_are_asked_once() {
        let each = |o: &String| format!("export * from './{o}'\n");
        let barrels = ring(8, "ts", |others| others.iter().map(each).collect());
        let took = steps("stars", &barrels);
        assert!((FEW..FEW + 400).contains(&took), "{took} steps");

        let each = |o: &String| format!("...require('./{o}'), ");
        let of = |others: &[String]| others.iter().map(each).collect::<String>();
        let spread = ring(8, "js", |others| {
            format!("module.exports = {{ {} }}\n", of(others))
        });
        let took = steps("spread", &spread);
        assert!((FEW..FEW + 400).contains(&took), "{took} steps");

        // The value that a module is hands on as well.
        let default = ring(2, "js", |others| {
            format!("module.exports = require('./{}').default\n", others[0])
        });
        let took = steps("default", &default);
        assert!((FEW..FEW + 400).contains(&took), "{took} steps");
    }
    /// A name that grows on its way is asked nothing twice, and ends all the same.
    #[test]
    fn a_name_that_grows_on_its_way_ends() {
        let grown = ring(2, "js", |others| {
            let other = &others[0];
            format!("module.exports = {{ ...require('./{other}').x, ...require('./{other}').y }}\n")
        });
        let took = steps("grown", &grown);
        assert!((MOST..2 * MOST).contains(&took), "{took} steps");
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

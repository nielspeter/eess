//! What meets each glob that a rule forbids an import by (ADR-018 rule 3, plan 1248), for `diagnose()` and `doctor`: a file that
//! the project reads, an import of it, an installed package, or a file on disk under the repository. One that nothing meets
//! forbids nothing, and is most often misspelt. `check` does not ask it: that is plan 1249.
//!
//! The disk answers last, and alone where nothing else does: a folder that a build left, or a second checkout, is on one machine
//! and not on another, so a reader is shown which target rests on it.
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashSet};

use eess_kernel::glob::negation;
use eess_kernel::glob_syntax::{dead_halves, globs_of_braces, halves_of_the_first_name};
use eess_kernel::missing::{folder_met, near};
use eess_kernel::words::TYPESCRIPT;
use serde_json::{Value, json};

use super::{Context, Rule, Target, bare_folder, missing};
use crate::vacuity::is_left_out;

/// A glob that a rule forbids an import by.
pub struct Forbidden {
    /// As the rule writes it.
    pub glob: String,
    /// The condition's own words, and the glob where they name several.
    pub origin: String,
    /// Whether the rule declares it missing (`.expectMissing()`).
    pub declared: bool,
    /// Whether its condition lets a type-only import through.
    pub passes_types: bool,
}

impl Forbidden {
    pub fn to_json(&self) -> Value {
        json!({ "glob": self.glob, "origin": self.origin, "declared": self.declared, "passesTypes": self.passes_types })
    }

    /// As [`Forbidden::to_json`] writes it, by the host that asked it of the rule; `None` for anything else.
    pub fn read(value: &Value) -> Option<Forbidden> {
        let text = |key: &str| value[key].as_str().map(str::to_string);
        Some(Forbidden {
            glob: text("glob")?,
            origin: text("origin")?,
            declared: value["declared"].as_bool()?,
            passes_types: value["passesTypes"].as_bool()?,
        })
    }
}

/// Each glob that a condition of `rule`, over modules, forbids an import by, in the order written.
pub fn forbidden(rule: &Rule) -> Vec<Forbidden> {
    let mut out = Vec::new();
    for (cond, words) in rule.conds.iter().zip(rule.words().1) {
        let Some((globs, passes_types)) = bare_folder::forbids(cond) else {
            continue;
        };
        for glob in globs.iter().filter(|glob| !negation(glob).1) {
            out.push(Forbidden {
                glob: glob.clone(),
                origin: if globs.len() > 1 {
                    format!("{words} (\"{glob}\")")
                } else {
                    words.clone()
                },
                declared: rule.says_missing(glob),
                passes_types,
            });
        }
    }
    out
}

/// What meets a target: the first of these that does, in this order, and what of it.
#[derive(Debug, PartialEq)]
pub enum Met {
    /// A file that the project reads.
    Project(String),
    /// An import of the project, by its path or its text.
    Import(String),
    /// An installed package, one that a `package.json` asks for, or one of Node's own modules.
    Package(String),
    /// A file on disk under the repository, that the project does not read.
    Disk(String),
    /// None of these, and it is no question: why.
    NotAsked(&'static str),
    /// It is by the folder of a package that is not installed: the same by the package's name.
    NotInstalled(String),
    /// It is not known, for the disk could not be read to the end: why.
    Unknown(String),
    /// None of these.
    Nothing,
}

impl Met {
    /// The ground's name for a program, and what stands on it.
    fn named(&self) -> (&'static str, Option<&str>) {
        match self {
            Met::Project(at) => ("project", Some(at)),
            Met::Import(at) => ("import", Some(at)),
            Met::Package(at) => ("package", Some(at)),
            Met::Disk(at) => ("disk", Some(at)),
            Met::NotAsked(why) => ("not-asked", Some(why)),
            Met::NotInstalled(_) => (
                "not-asked",
                Some(
                    "the folder of a package that is not installed: an import of it is found by its name alone",
                ),
            ),
            Met::Unknown(why) => ("not-determined", Some(why)),
            Met::Nothing => ("none", None),
        }
    }
}

/// A target with what is said of it.
pub struct Said {
    /// `{"glob", "ground", "at"}`: what a program reads of it; `"write"`: a glob that finds what this one does not.
    pub entry: Value,
    /// What is wrong with it.
    pub dead: Vec<Dead>,
}

/// A target that nothing meets, or of which that is not known.
pub struct Dead {
    /// The glob, or the one that a half of its braces makes.
    pub glob: String,
    pub known: bool,
    /// It names a folder that is there and nothing in it. The rule itself is red for that and examines nothing (bug 1207).
    pub folder: bool,
    /// What to do.
    pub advice: String,
}

/// The targets of a project's rules asked, with what they share: each is read at the first target that asks for it.
pub struct Targets<'c, 'p> {
    context: &'c Context<'p>,
    /// The packages that a file of the project may import, by name.
    packages: OnceCell<Vec<String>>,
    /// Those in a `node_modules`, and whether each is installed there ([`bare_folder::in_modules`]).
    in_modules: OnceCell<Vec<(String, bool)>>,
    /// Every name of what is there, in which a near one is looked for.
    names: OnceCell<BTreeSet<String>>,
}

impl<'c, 'p> Targets<'c, 'p> {
    pub(super) fn new(context: &'c Context<'p>) -> Self {
        Targets {
            context,
            packages: OnceCell::new(),
            in_modules: OnceCell::new(),
            names: OnceCell::new(),
        }
    }

    /// What is said of `of`, one of what its rule `forbids`.
    ///
    /// # Errors
    /// The glob is none, or its braces make more than are read of one.
    pub fn ask(&self, of: &Forbidden, forbids: &[Forbidden]) -> Result<Said, String> {
        let entry = |ground: &str, at: Option<&str>| match at {
            Some(at) => json!({ "glob": of.glob, "ground": ground, "at": at }),
            None => json!({ "glob": of.glob, "ground": ground }),
        };
        if of.declared {
            return Ok(Said {
                entry: entry("declared", None),
                dead: Vec::new(),
            });
        }
        // What the rule finds of all that this glob would.
        let as_strict = |one: &&Forbidden| of.passes_types || !one.passes_types;
        let beside = forbids.iter().filter(as_strict);
        let beside = beside.map(|one| globs_of_braces(&one.glob));
        let beside: Vec<String> = beside.collect::<Result<Vec<_>, _>>()?.concat();
        let met = match self.meets(&of.glob) {
            Met::Nothing if self.is_written_beside(&of.glob, &beside) => {
                Met::NotAsked("the rule forbids the same module in another ending, which is there")
            }
            met => met,
        };
        let dead = match &met {
            Met::Nothing => vec![self.dead(&of.glob, None, &beside)?],
            Met::Unknown(why) => vec![Dead {
                known: false,
                folder: false,
                advice: unknown(&of.glob, why),
                glob: of.glob.clone(),
            }],
            // What is alive by one half, or by one that is not asked, may have a dead one.
            _ => {
                let lives = |half: &str| {
                    let met = self.meets(half) != Met::Nothing;
                    Ok(met || self.is_written_beside(half, &beside))
                };
                let halves = dead_halves(&of.glob, &lives)?.into_iter();
                let told = halves.map(|half| self.dead(&half, Some(&of.glob), &beside));
                told.collect::<Result<_, String>>()?
            }
        };
        let (ground, at) = met.named();
        let mut entry = entry(ground, at);
        if let Met::NotInstalled(by_name) = &met
            && !beside.iter().any(|one| one == by_name)
        {
            entry["write"] = json!(by_name);
        }
        Ok(Said { entry, dead })
    }

    /// Whether something is there that `glob` finds.
    fn is_met(&self, glob: &str) -> bool {
        let met = self.meets(glob);
        !matches!(met, Met::Nothing | Met::NotAsked(_) | Met::NotInstalled(_))
    }

    /// Whether `beside`, what the rule forbids, has a module that `glob` names in another ending, and it is there: `src/db.ts` for
    /// `src/db.js` and for `src/db`. A module that is written in each of its endings is told no more than braces are that have them
    /// all ([`dead_halves`]). A folder of the name is another thing, which the module does not stand for.
    fn is_written_beside(&self, glob: &str, beside: &[String]) -> bool {
        let is_beside = |one: &String| {
            let mut beside = beside.iter();
            beside.any(|other| module_of(other) == module_of(one) && self.is_met(other))
                && !self.is_met(&format!("{one}/**"))
        };
        globs_of_braces(glob).is_ok_and(|globs| globs.iter().any(is_beside))
    }

    /// What meets `glob`.
    fn meets(&self, glob: &str) -> Met {
        if let Some(file) = missing::file_that_meets(self.context, glob) {
            return Met::Project(file.to_string());
        }
        if let Some(import) = missing::import_that_meets(self.context, glob) {
            return Met::Import(import);
        }
        if let Some(package) = self.package(glob) {
            return Met::Package(package.to_string());
        }
        // A first name with braces is another in each half, and what one of them may be, the glob may be.
        let halves = halves_of_the_first_name(glob);
        if !halves.is_empty() {
            let mut each: Vec<Met> = halves.iter().map(|half| self.meets(&half.glob)).collect();
            let unknown = each.iter().position(|met| matches!(met, Met::Unknown(_)));
            let met = unknown.or_else(|| each.iter().position(|met| *met != Met::Nothing));
            return met.map_or(Met::Nothing, |at| each.swap_remove(at));
        }
        if let Some((by_name, there)) = self.by_a_folder(glob) {
            return match there {
                None => Met::NotInstalled(by_name.to_string()),
                Some((_, false)) => Met::Nothing,
                Some((_, true)) => Met::NotAsked(NOT_LOOKED_INTO),
            };
        }
        if missing::is_a_package(glob) {
            return Met::NotAsked("a package's name");
        }
        let names: Vec<&str> = glob.split('/').collect();
        if names.len() == 1 && may_be_a_package(glob) {
            return Met::NotAsked("one name, which a package may have that is not installed");
        }
        if names.contains(&"..") {
            return Met::NotAsked("a path that goes up, which an import's text alone can meet");
        }
        let ground = self.context.world.ground();
        let left_out = names.iter().position(|name| is_left_out(name));
        let by_itself = |at| {
            names[..at]
                .iter()
                .all(|name| matches!(*name, "**" | "." | ""))
        };
        if left_out.is_some_and(by_itself) {
            return Met::NotAsked(NOT_LOOKED_INTO);
        }
        // A ban on a package is never dead: it finds the package on the day that it comes. `moment/locale/**` is a path in one,
        // installed or not, `@acme/*` is each of a scope, and so is `scr/infra/**` to a reader that knows no folder of the name. One
        // that is there is a folder.
        if let Some(package) = package_of(glob) {
            let folder = format!("**/{package}");
            let read = !ground.folders_named(&folder, &HashSet::new()).is_empty();
            match ground.folder_on_disk(&folder) {
                Err(why) if !read => return Met::Unknown(why),
                Ok(false) if !read => {
                    return Met::NotAsked(
                        "a package that is not installed, for no folder is of the name",
                    );
                }
                _ => {}
            }
        }
        if let Some(at) = left_out {
            let before = &names[..at];
            // The part before it is asked: that folder is there, or it is misspelt.
            return match ground.folder_on_disk(&before.join("/")) {
                Err(why) => Met::Unknown(why),
                Ok(true) => Met::NotAsked("in a folder that eess does not look into"),
                Ok(false) => Met::Nothing,
            };
        }
        match ground.file_on_disk(glob) {
            Err(why) => Met::Unknown(why),
            Ok(Some(file)) => Met::Disk(ground.named(file).to_string()),
            Ok(None) => Met::Nothing,
        }
    }

    /// Those in a `node_modules`.
    fn in_modules(&self) -> &[(String, bool)] {
        self.in_modules
            .get_or_init(|| bare_folder::in_modules(self.context).collect())
    }

    /// `glob`, one of a package's folder, by the package's name, and the package of that name that is in a `node_modules`: an
    /// installed one before a link to its source.
    fn by_a_folder<'g>(&self, glob: &'g str) -> Option<(&'g str, Option<&(String, bool)>)> {
        let by_name = crate::package_names::by_name(glob)?;
        let first = Target::import(package_of(by_name)?).ok()?;
        let named = self.in_modules().iter();
        let named = named.filter(|(package, _)| first.finds(package));
        Some((by_name, named.max_by_key(|(_, installed)| *installed)))
    }

    /// The package that `glob` meets: by its name, by a path in it where the glob begins with the package's name, in letters or in
    /// part, or by its folder where it is installed (bug 1281).
    fn package(&self, glob: &str) -> Option<&str> {
        let whole = Target::import(glob).ok()?;
        let first = package_of(glob).and_then(|name| Target::import(name).ok());
        let packages = self.packages.get_or_init(|| {
            let of_node = crate::node_names::names().map(str::to_string);
            of_node.chain(bare_folder::packages(self.context)).collect()
        });
        let mut packages = packages.iter().map(String::as_str);
        let by_name = packages.find(|package| {
            whole.finds(package) || first.as_ref().is_some_and(|first| first.finds(package))
        });
        by_name.or_else(|| {
            let mut installed = self.in_modules().iter().filter(|(_, installed)| *installed);
            let (package, _) = installed.find(|(package, _)| whole.finds_in_modules(package))?;
            Some(package)
        })
    }

    /// What to do about `glob`, which nothing meets; `whole`: the glob that it is a half of. A glob is offered where it has been
    /// tried, and something meets it. Where `beside`, what the rule forbids, has it already, `glob` can go (bug 1278).
    fn dead(&self, glob: &str, whole: Option<&str>, beside: &[String]) -> Result<Dead, String> {
        let dead = |folder: bool, advice: String| Dead {
            glob: glob.to_string(),
            known: true,
            folder,
            advice,
        };
        let ground = self.context.world.ground();
        let names = self.names.get_or_init(|| {
            let on_disk = ground.files_on_disk().iter();
            let on_disk = on_disk.flat_map(|file| ground.names_in_the_project(file));
            let mut names = missing::imports_and_files(self.context);
            names.extend(on_disk.map(str::to_string));
            names
        });
        let there = names.iter().map(String::as_str);
        let of_the_braces = whole.map_or(String::new(), |whole| {
            format!(", one of the globs that the braces of \"{whole}\" make")
        });
        let nothing = format!(
            "nothing meets \"{glob}\"{of_the_braces}, so the rule forbids nothing by it: no file that the project reads, no import of it, no installed package, and no file on disk{}.",
            ground
                .repository()
                .map_or(String::new(), |root| format!(" under {root}")),
        );
        let has = |glob: &str| beside.iter().any(|one| one == glob);
        let this = whole.map_or("this glob", |_| "this half");
        let written = glob.trim_end_matches('/');
        let in_it = format!("{written}/**");
        if let Some(folder) = folder_met(glob, there.clone())?.filter(|_| self.is_met(&in_it)) {
            let there = format!(
                "{nothing} The folder {folder} is there, and the glob matches it and nothing in it"
            );
            return Ok(if has(&in_it) {
                // The other glob finds what is in it, so the rule is not red for this one.
                let advice = format!("{there}. The rule forbids \"{in_it}\" too: {this} can go.");
                dead(false, advice)
            } else {
                dead(true, format!("{there}: write \"{in_it}\"."))
            });
        }
        let near = near(glob, &there)?;
        let hidden = missing::an_import_elsewhere(self.context, glob);
        // What the project does not read may be met from another folder too, on the disk or in a package.
        let anywhere = [format!("**/{glob}"), format!("**/{in_it}")];
        let mut anywhere = anywhere.iter().filter(|_| !glob.starts_with("**/"));
        // What the rule forbids already is not to be written.
        let or_go = |offered: &str| match has(offered) {
            true => (", which the rule forbids too,", format!("{this} can go")),
            false => ("", "write it".to_string()),
        };
        let linked = self.by_a_folder(glob);
        let linked = linked.and_then(|(by_name, there)| Some((by_name, &there?.0)));
        let linked = linked.filter(|(by_name, _)| self.is_met(by_name));
        let meant = if let Some((by_name, package)) = linked {
            let there = format!(
                " \"{package}\" is in a node_modules as a link to its source, and an import of it leads there"
            );
            if has(by_name) {
                format!("{there}. The rule forbids \"{by_name}\" too: {this} can go.")
            } else {
                format!("{there}: write \"{by_name}\".")
            }
        } else if let Some(there) = &hidden {
            let (too, then) = or_go(&there.written);
            format!(
                " A glob is read from the project's folder, and \"{}\"{too} reaches {}: if that is meant, {then}.",
                there.written, there.place
            )
        } else if let Some(anywhere) = anywhere.find(|glob| self.is_met(glob)) {
            let (too, then) = or_go(anywhere);
            format!(
                " A glob is read from the project's folder, and \"{anywhere}\"{too} from any: if that is meant, {then}."
            )
        } else if let Some(near) = near.iter().find(|near| self.is_met(&near.whole)) {
            let there = format!(" \"{}\" is there ({})", near.written, near.place);
            let whole = &near.whole;
            if has(whole) {
                format!(
                    "{there}, and the rule forbids \"{whole}\" too: if it is meant, {this} can go."
                )
            } else {
                format!("{there}: if it is meant, write \"{whole}\".")
            }
        } else {
            String::new()
        };
        // What a declaration hides, and a name one slip away, are to be answered, or the declaration is a finding for them.
        let slip = near.iter().find(|near| near.slip);
        let answers = hidden.iter().map(|there| there.answer.as_str());
        let answers: Vec<&str> = answers
            .chain(slip.map(|near| near.written.as_str()))
            .collect();
        let declared = if answers.is_empty() {
            TYPESCRIPT.called("expectMissing", &[glob])
        } else {
            TYPESCRIPT.called_with_option("expectMissing", glob, "not", &answers)
        };
        let apart = if whole.is_some() {
            "write the globs that the braces make as globs of their own, and declare that one"
        } else {
            "declare it"
        };
        let advice = format!(
            "{nothing}{meant} If it is right that nothing is there, not yet or no longer, {apart}: .{declared}."
        );
        Ok(dead(false, advice))
    }
}

/// Why a glob in a folder that the walk of the disk leaves out is not asked.
const NOT_LOOKED_INTO: &str = "a folder that eess does not look into";

/// What `glob` begins with that may be the name of a package, whole or in part, a scope with the name after it: `moment` of
/// `moment/locale/**`, `eslint-*` of `eslint-*/lib/**`, `@acme/*` of `@acme/*/internal/**`.
fn package_of(glob: &str) -> Option<&str> {
    let mut ends = glob.match_indices('/').map(|(at, _)| at);
    let end = if glob.starts_with('@') {
        ends.nth(1)
    } else {
        ends.next()
    };
    let name = &glob[..end.unwrap_or(glob.len())];
    may_be_a_package(name).then_some(name)
}

/// The endings that one module may be written in.
const ENDINGS: [&str; 11] = [
    ".d.ts", ".d.mts", ".d.cts", ".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs",
];

/// `glob` without the ending of a module, where it has one.
fn module_of(glob: &str) -> &str {
    let mut endings = ENDINGS.iter();
    endings
        .find_map(|ending| glob.strip_suffix(ending))
        .unwrap_or(glob)
}

/// Whether a package may be of a `name` that a glob begins with: it says something of the name. `**`, `*` and `.` say nothing, so a
/// glob that begins with one is a path.
fn may_be_a_package(name: &str) -> bool {
    name.contains(char::is_alphanumeric)
}

/// What is said of `glob` where what meets it is not known.
fn unknown(glob: &str, why: &str) -> String {
    format!(
        "whether anything meets \"{glob}\" is not known: no file that the project reads does, no import of it and no installed package, and {why}. If it is right that nothing is there, declare it: .{}.",
        TYPESCRIPT.called("expectMissing", &[glob])
    )
}

#[cfg(test)]
mod tests;

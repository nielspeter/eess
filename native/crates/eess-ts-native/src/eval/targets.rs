//! What meets each glob that a rule forbids an import by (ADR-018 rule 3, plan 1248), for `diagnose()` and `doctor`: a file that
//! the project reads, an import of it, an installed package, or a file on disk under the repository. One that nothing meets
//! forbids nothing, and is most often misspelt. `check` does not ask it: that is plan 1249.
//!
//! The disk answers last, and alone where nothing else does: a folder that a build left, or a second checkout, is on one machine
//! and not on another, so a reader is shown which target rests on it.
use std::cell::OnceCell;
use std::collections::{BTreeSet, HashSet};

use eess_kernel::glob::negation;
use eess_kernel::glob_syntax::{dead_halves, halves_of_the_first_name};
use eess_kernel::missing::{folder_met, near};
use eess_kernel::words::TYPESCRIPT;
use serde_json::{Value, json};

use super::{Cond, Context, Rule, Target, bare_folder, missing};
use crate::eval_rest::RestCond;
use crate::vacuity::{Kind, is_left_out};

/// A glob that a rule forbids an import by.
pub struct Forbidden {
    /// As the rule writes it.
    pub glob: String,
    /// The condition's own words, and the glob where they name several.
    pub origin: String,
    /// Whether the rule declares it missing (`.expectMissing()`).
    pub declared: bool,
}

impl Forbidden {
    pub fn to_json(&self) -> Value {
        json!({ "glob": self.glob, "origin": self.origin, "declared": self.declared })
    }

    /// As [`Forbidden::to_json`] writes it, by the host that asked it of the rule; `None` for anything else.
    pub fn read(value: &Value) -> Option<Forbidden> {
        let text = |key: &str| value[key].as_str().map(str::to_string);
        Some(Forbidden {
            glob: text("glob")?,
            origin: text("origin")?,
            declared: value["declared"].as_bool()?,
        })
    }
}

/// Each glob that a condition of `rule`, over modules, forbids an import by, in the order written.
pub fn forbidden(rule: &Rule) -> Vec<Forbidden> {
    let mut out = Vec::new();
    for (cond, words) in rule.conds.iter().zip(rule.words().1) {
        let (Cond::NotImportFrom { globs, .. }
        | Cond::Rest(RestCond::TypeImportsOnly { globs, .. })) = cond
        else {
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
            Met::Unknown(why) => ("not-determined", Some(why)),
            Met::Nothing => ("none", None),
        }
    }
}

/// A target with what is said of it.
pub struct Said {
    /// `{"glob", "ground", "at"}`: what a program reads of it.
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
    /// Every name of what is there, in which a near one is looked for.
    names: OnceCell<BTreeSet<String>>,
}

impl<'c, 'p> Targets<'c, 'p> {
    pub(super) fn new(context: &'c Context<'p>) -> Self {
        Targets {
            context,
            packages: OnceCell::new(),
            names: OnceCell::new(),
        }
    }

    /// What is said of `of`.
    ///
    /// # Errors
    /// The glob is none.
    pub fn ask(&self, of: &Forbidden) -> Result<Said, String> {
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
        let met = self.meets(&of.glob);
        let dead = match &met {
            Met::Nothing => vec![self.dead(&of.glob, None)?],
            Met::Unknown(why) => vec![Dead {
                known: false,
                folder: false,
                advice: unknown(&of.glob, why),
                glob: of.glob.clone(),
            }],
            // What is alive by one half, or by one that is not asked, may have a dead one.
            _ => {
                let lives = |half: &str| Ok(self.meets(half) != Met::Nothing);
                let halves = dead_halves(&of.glob, &lives)?.into_iter();
                let told = halves.map(|half| self.dead(&half, Some(&of.glob)));
                told.collect::<Result<_, String>>()?
            }
        };
        let (ground, at) = met.named();
        Ok(Said {
            entry: entry(ground, at),
            dead,
        })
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
            let mut each: Vec<Met> = halves.iter().map(|half| self.meets(half)).collect();
            let unknown = each.iter().position(|met| matches!(met, Met::Unknown(_)));
            let met = unknown.or_else(|| each.iter().position(|met| *met != Met::Nothing));
            return met.map_or(Met::Nothing, |at| each.swap_remove(at));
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
            return Met::NotAsked("a folder that eess does not look into");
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

    /// The package that `glob` meets: by its name or its folder in a `node_modules`, or by a path in it where the glob begins
    /// with the package's name, in letters or in part.
    fn package(&self, glob: &str) -> Option<&str> {
        let whole = Target::import(glob).ok()?;
        let first = package_of(glob).and_then(|name| Target::import(name).ok());
        let holds = |target: &Target, text: &str| target.target(None, Some(text)).is_some();
        let ground = self.context.world.ground();
        let in_modules = ground.matcher(glob, Kind::Other);
        let root = self.context.project.roots.first();
        let root = root.map_or("", String::as_str);
        let packages = self.packages.get_or_init(|| {
            let of_node = crate::node_names::names().map(str::to_string);
            of_node.chain(bare_folder::packages(self.context)).collect()
        });
        let packages = packages.iter().map(String::as_str);
        packages.into_iter().find(|package| {
            holds(&whole, package)
                || first.as_ref().is_some_and(|first| holds(first, package))
                || in_modules(&format!("{root}/node_modules/{package}/package.json"))
        })
    }

    /// What to do about `glob`, which nothing meets; `whole`: the glob that it is a half of. A glob is offered where it has been
    /// tried, and something meets it.
    fn dead(&self, glob: &str, whole: Option<&str>) -> Result<Dead, String> {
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
        let is_met = |glob: &str| !matches!(self.meets(glob), Met::Nothing | Met::NotAsked(_));
        let written = glob.trim_end_matches('/');
        let in_it = format!("{written}/**");
        if let Some(folder) = folder_met(glob, there.clone())?.filter(|_| is_met(&in_it)) {
            let advice = format!(
                "{nothing} The folder {folder} is there, and the glob matches it and nothing in it: write \"{in_it}\"."
            );
            return Ok(dead(true, advice));
        }
        let near = near(glob, &there)?;
        let hidden = missing::an_import_elsewhere(self.context, glob);
        // What the project does not read may be met from another folder too, on the disk or in a package.
        let anywhere = [format!("**/{glob}"), format!("**/{in_it}")];
        let mut anywhere = anywhere.iter().filter(|_| !glob.starts_with("**/"));
        let meant = if let Some(there) = &hidden {
            format!(
                " A glob is read from the project's folder, and \"{}\" reaches {}: if that is meant, write it.",
                there.written, there.place
            )
        } else if let Some(anywhere) = anywhere.find(|glob| is_met(glob)) {
            format!(
                " A glob is read from the project's folder, and \"{anywhere}\" from any: if that is meant, write it."
            )
        } else if let Some(near) = near.iter().find(|near| is_met(&near.whole)) {
            format!(
                " \"{}\" is there ({}): if it is meant, write \"{}\".",
                near.written, near.place, near.whole
            )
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

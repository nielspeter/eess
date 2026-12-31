//! An eess-py rule as the host's builder records it (`eess-plan/1`; spike 0695): the chain
//! `<subject>(project({ root, scriptDirs, ignore }))` and every step after it, read into the rule
//! this crate judges ([`crate::judge`]), and the seam's description of it. The steps every builder shares are the
//! kernel's to read (`eess_kernel::recorded_rule::read_rule_steps`); eess-py's own are in [`STEPS`],
//! the one table of which subject reads which step. A subject, step, option or value this crate
//! does not read, and a step or an option on a subject that does not read it are each refused
//! by name (ADR-025 clause 5), saying what to write.
use serde::Serialize;
use serde_json::Value;

use eess_kernel::glob::Glob;
use eess_kernel::jsre::JsRegex;
use eess_kernel::missing::Missing;
use eess_kernel::recorded_rule::{RuleStep, RuleSteps, described_answer, read_rule_steps};
use eess_kernel::terminal::TerminalRule;
use eess_kernel::words::Words;

use crate::author::{self, Written};
use crate::project::{self, ProjectCall};
use crate::resolve::is_dotted;
use crate::targets::{self, Target, factories, in_place_of};

/// The subjects, as a plan names them.
pub const SUBJECTS: &[&str] = &[
    "functions",
    "modules",
    "calls",
    "references",
    "exceptHandlers",
    "variables",
    "comments",
    "classes",
];

/// Whether a step selects (before `.should()`) or asserts (after it), or declares something of the
/// rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Filter,
    Condition,
    Declaration,
}

/// What a step takes, as the plan writes it: the step table's one statement of a step's
/// arguments, which the reader reads them by (the architecture review of tasks 30 to 32; ADR-027
/// clause 2's typed parameter list).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Args {
    /// Nothing.
    None,
    /// One glob, matched against a path from the project's root (`!` negates it).
    Glob,
    /// One pattern, ECMAScript's in every host (`pattern()` in Python).
    Pattern,
    /// One or more dotted names, as texts, of what the kind says.
    Names(NameKind),
    /// What a rule declares missing (ADR-018 rule 3): one or more texts, each a dotted name that a step of the rule asks for (a
    /// `modulesNamed()`'s module among them) and that no environment holds, or a glob of its `files()` that no file meets; or
    /// one of them and `not`, the near names that are something else.
    Missing,
    /// One or more made values, each one of these factories
    /// ([`crate::targets::VALUES`]).
    MadeValues(&'static [&'static str]),
    /// At most one options object, each key one of these and absent when not given.
    Options(&'static [OptionDef]),
    /// One predicate, where the step is a filter, or one condition, that the rule's author wrote ([`crate::author`]).
    Written,
}

/// What a step's dotted name names, and so what it must resolve to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum NameKind {
    /// What a module defines, or a builtin (`functools.cache`, `os.environ`, `property`), by any name its
    /// module has. One that names nothing is a finding ([`crate::defined`]).
    Definition,
    /// A class, or what may be one, whose heirs are asked for ([`crate::heritage`]).
    Class,
}

/// One option of a step, as the plan writes it: its key and what it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct OptionDef {
    pub name: &'static str,
    pub takes: OptionKind,
    /// The subjects it reads on, where the step reads on others too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subjects: Option<&'static [&'static str]>,
}

impl OptionDef {
    /// An option that reads on every subject its step does.
    const fn of(name: &'static str, takes: OptionKind) -> OptionDef {
        OptionDef {
            name,
            takes,
            subjects: None,
        }
    }
}

/// What an option takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OptionKind {
    /// `true` or `false`; `false` reads as not given.
    Flag,
    /// One of these texts.
    OneOf(&'static [&'static str]),
    /// A folder, as a text.
    Folder,
    /// A list of folders.
    Folders,
    /// A list of globs, each matched against a path from the project's root.
    Globs,
    /// A list of dotted names, each of what a step's names are.
    Names(NameKind),
}

/// `project()`'s options, the one made value a subject takes: read by [`project::project_call`].
pub const PROJECT_OPTIONS: &[OptionDef] = &[
    // The folder the rules read, from the working directory; the working directory itself when absent.
    OptionDef::of("root", OptionKind::Folder),
    // The folders scripts are run from, from the root, each a source root (ADR-026 clause 2).
    OptionDef::of("scriptDirs", OptionKind::Folders),
    // The files left out.
    OptionDef::of("ignore", OptionKind::Globs),
];

/// The condition that nothing is selected, as the family's is (plan 0686, task 94): each element the filters select is a
/// finding, and a rule of it alone asserts cardinality ([`PyRule::asserts_cardinality`]).
pub(crate) const NOT_EXIST: &str = "notExist";

/// The made values an import condition takes.
const IMPORTED: &[&str] = &["files", "modulesNamed", "stdlib", "thirdParty"];

/// `haveTypeHints()`'s options (plan 0686, task 34), each a way a project reads "hinted" otherwise
/// than the strict reading, which asks every parameter but the receiver, and the return, for an
/// annotation and takes any annotation for a hint.
const HINT_OPTIONS: &[OptionDef] = &[
    // `*args` and `**kwargs` are not asked for a hint.
    OptionDef {
        name: "ignoreStarArgs",
        takes: OptionKind::Flag,
        subjects: Some(&["functions"]),
    },
    // `__init__`'s return is not asked for one: it can only be `None`.
    OptionDef {
        name: "ignoreInitReturn",
        takes: OptionKind::Flag,
        subjects: Some(&["functions"]),
    },
    // An annotation that is exactly `Any` is no hint.
    OptionDef::of("refuseAny", OptionKind::Flag),
    // The classes whose heirs are enumerations beside those of `enum`, whose members a type checker refuses a hint (bug 1214).
    OptionDef {
        name: ENUMERATIONS,
        takes: OptionKind::Names(NameKind::Class),
        subjects: Some(&["variables"]),
    },
];

/// The option of `haveTypeHints()` that names classes.
pub(crate) const ENUMERATIONS: &str = "enumerations";

/// One of eess-py's own steps: its name as the plan writes it (TypeScript's spelling, ADR-027
/// clause 2), its kind, the subjects that read it and what it takes: eess-py's API, which task 81's
/// description must equal.
#[derive(Clone, Copy, Debug)]
pub struct StepDef {
    pub name: &'static str,
    pub kind: Kind,
    pub subjects: &'static [&'static str],
    pub args: Args,
}

/// Whether the plan of a rule asks what a class extends, for which its environment says what no source does
/// ([`crate::compiled`]).
pub(crate) fn asks_what_classes_extend(plan: &Value) -> bool {
    let asks = |step: &Value| {
        let name = step.get("name").and_then(Value::as_str);
        let mut of_a_class = STEPS
            .iter()
            .filter(|step| step.args == Args::Names(NameKind::Class));
        of_a_class.any(|step| name == Some(step.name))
    };
    let chain = plan.get("chain").and_then(Value::as_array);
    chain.is_some_and(|chain| chain.iter().skip(1).any(asks))
}

/// eess-py's steps (spike 0695, point 5): the one table of which subject reads which step. A test
/// writes it out as data (`steps.json`), which task 81's description must equal.
pub const STEPS: &[StepDef] = &[
    StepDef {
        name: "resideIn",
        kind: Kind::Filter,
        subjects: SUBJECTS,
        args: Args::Glob,
    },
    StepDef {
        name: "doNotResideIn",
        kind: Kind::Filter,
        subjects: SUBJECTS,
        args: Args::Glob,
    },
    StepDef {
        name: "arePublic",
        kind: Kind::Filter,
        subjects: &["functions", "variables"],
        args: Args::None,
    },
    StepDef {
        name: "areMethods",
        kind: Kind::Filter,
        subjects: &["functions"],
        args: Args::None,
    },
    StepDef {
        name: "areAsync",
        kind: Kind::Filter,
        subjects: &["functions"],
        args: Args::None,
    },
    StepDef {
        name: "haveDecorator",
        kind: Kind::Filter,
        subjects: &["functions"],
        args: Args::Names(NameKind::Definition),
    },
    StepDef {
        name: "call",
        kind: Kind::Filter,
        subjects: &["calls"],
        args: Args::Names(NameKind::Definition),
    },
    StepDef {
        name: "areClassFields",
        kind: Kind::Filter,
        subjects: &["variables"],
        args: Args::None,
    },
    StepDef {
        name: "catchBroadly",
        kind: Kind::Filter,
        subjects: &["exceptHandlers"],
        args: Args::None,
    },
    StepDef {
        name: "areTypeIgnores",
        kind: Kind::Filter,
        subjects: &["comments"],
        args: Args::None,
    },
    StepDef {
        name: "extend",
        kind: Kind::Filter,
        subjects: &["classes"],
        args: Args::Names(NameKind::Class),
    },
    StepDef {
        name: "haveNameMatching",
        kind: Kind::Filter,
        subjects: &["classes"],
        args: Args::Pattern,
    },
    // The same two words after `.should()`: a word's kind is its phase's ([`of_its_phase`]).
    StepDef {
        name: "extend",
        kind: Kind::Condition,
        subjects: &["classes"],
        args: Args::Names(NameKind::Class),
    },
    StepDef {
        name: "haveNameMatching",
        kind: Kind::Condition,
        subjects: &["classes"],
        args: Args::Pattern,
    },
    StepDef {
        name: author::SATISFY,
        kind: Kind::Filter,
        subjects: &["functions", "calls"],
        args: Args::Written,
    },
    StepDef {
        name: author::SATISFY,
        kind: Kind::Condition,
        subjects: &["functions", "calls"],
        args: Args::Written,
    },
    StepDef {
        name: "haveTypeHints",
        kind: Kind::Condition,
        subjects: &["functions", "variables"],
        args: Args::Options(HINT_OPTIONS),
    },
    StepDef {
        name: "notHaveTypeHints",
        kind: Kind::Condition,
        subjects: &["functions", "variables"],
        args: Args::None,
    },
    StepDef {
        name: "notImport",
        kind: Kind::Condition,
        subjects: &["modules"],
        args: Args::MadeValues(IMPORTED),
    },
    StepDef {
        name: "onlyImport",
        kind: Kind::Condition,
        subjects: &["modules"],
        args: Args::MadeValues(IMPORTED),
    },
    StepDef {
        name: "beFreeOfCycles",
        kind: Kind::Condition,
        subjects: &["modules"],
        args: Args::Options(&[OptionDef::of(
            "ignoring",
            OptionKind::OneOf(&["deferred-imports"]),
        )]),
    },
    StepDef {
        name: "notCall",
        kind: Kind::Condition,
        subjects: &["calls"],
        args: Args::Names(NameKind::Definition),
    },
    StepDef {
        name: "notRead",
        kind: Kind::Condition,
        subjects: &["references"],
        args: Args::Names(NameKind::Definition),
    },
    StepDef {
        name: "notBeSilent",
        kind: Kind::Condition,
        subjects: &["exceptHandlers"],
        args: Args::None,
    },
    StepDef {
        name: "haveAReason",
        kind: Kind::Condition,
        subjects: &["comments"],
        args: Args::None,
    },
    StepDef {
        name: NOT_EXIST,
        kind: Kind::Condition,
        subjects: SUBJECTS,
        args: Args::None,
    },
    StepDef {
        name: "expectMissing",
        kind: Kind::Declaration,
        subjects: &["functions", "modules", "calls", "references", "classes"],
        args: Args::Missing,
    },
];

/// A step's arguments, read by its [`Args`].
#[derive(Clone, Debug, PartialEq)]
pub enum PyArgs {
    None,
    Glob(String),
    /// A pattern's text and its flags.
    Pattern {
        source: String,
        flags: String,
    },
    Names(Vec<String>),
    Missing(Vec<Missing>),
    Targets(Vec<Target>),
    /// The options given, in the table's order, each with its value; a flag that is `false` is not
    /// given.
    Options(Vec<(&'static str, Value)>),
    /// A predicate or a condition that the rule's author wrote.
    Written(Written),
}

/// A step of eess-py's own, as read: its definition and its arguments.
#[derive(Clone, Debug, PartialEq)]
pub struct PyStep {
    pub name: &'static str,
    pub kind: Kind,
    pub args: PyArgs,
}

/// A rule read off its plan: the subject, the project it reads, and its steps.
#[derive(Clone, Debug)]
pub struct PyRule {
    pub subject: &'static str,
    pub project: ProjectCall,
    pub steps: RuleSteps<PyStep>,
    /// The words its findings are said in: its host's spelling, and Python's `#` (plan 0686, task 43).
    pub words: Words,
}

/// What a project of eess-py's is read from, as the kernel's message of one that loaded no file names
/// it (plan 0686, task 43).
pub const CONFIGURED_BY: &str = "a project() whose folder holds no Python file";

/// The words of a rule eess-py judges, in its host's spelling (`host`, a request's): Python's files open a
/// comment with `#`.
pub fn words_of(host: Option<&Value>) -> Result<Words, String> {
    Ok(Words::of_host(host)?
        .commenting("#")
        .configured_by(CONFIGURED_BY))
}

/// `camelCase` as the words a rule's sentence reads: `doNotResideIn` is `do not reside in`.
pub(crate) fn words(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            out.push(' ');
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

impl PyStep {
    fn describe(&self) -> String {
        match &self.args {
            PyArgs::Glob(glob) => format!("{} '{glob}'", words(self.name)),
            PyArgs::Pattern { source, flags } => {
                format!("{} {}", words(self.name), JsRegex::display(source, flags))
            }
            PyArgs::Names(names) => format!(
                "{} {}",
                words(self.name),
                names
                    .iter()
                    .map(|n| format!("'{n}'"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            PyArgs::Options(given) if !given.is_empty() => {
                let given: Vec<String> = given
                    .iter()
                    .map(|(name, value)| match value {
                        Value::String(text) => format!("{} '{text}'", words(name)),
                        Value::Array(names) => {
                            let names = names.iter().filter_map(Value::as_str);
                            let names: Vec<String> = names.map(|n| format!("'{n}'")).collect();
                            format!("{} {}", words(name), names.join(", "))
                        }
                        _ => words(name),
                    })
                    .collect();
                format!("{} ({})", words(self.name), given.join(", "))
            }
            PyArgs::Targets(targets) => {
                format!("{} {}", words(self.name), targets::described(targets))
            }
            PyArgs::Written(written) => written.description.clone(),
            // A declaration is no part of a rule's sentence.
            PyArgs::None | PyArgs::Options(_) | PyArgs::Missing(_) => words(self.name),
        }
    }

    /// The text the step's option `name` was given.
    pub(crate) fn option(&self, name: &str) -> Option<&str> {
        match &self.args {
            PyArgs::Options(given) => {
                let of = given.iter().find(|(given, _)| *given == name);
                of.and_then(|(_, value)| value.as_str())
            }
            _ => None,
        }
    }

    /// The names that the step's option `name` was given.
    pub(crate) fn names(&self, name: &str) -> Vec<String> {
        let PyArgs::Options(given) = &self.args else {
            return Vec::new();
        };
        let of = given.iter().filter(|(given, _)| *given == name);
        let names = of.filter_map(|(_, value)| value.as_array()).flatten();
        let names = names.filter_map(Value::as_str);
        names.map(str::to_owned).collect()
    }

    /// Whether the step was given the flag `name`.
    pub(crate) fn flag(&self, name: &str) -> bool {
        matches!(&self.args, PyArgs::Options(given) if given.iter().any(|(given, _)| *given == name))
    }
}

/// A step's arguments read by what the table says it takes, or refused by name.
fn read_args(name: &str, takes: Args, args: &[Value], words: &Words) -> Result<PyArgs, String> {
    let given = || Value::from(args.to_vec());
    let name = words.step(name);
    match (takes, args) {
        (Args::Written, args) => Written::read(args, words).map(PyArgs::Written),
        (Args::None, []) => Ok(PyArgs::None),
        (Args::None, _) => Err(format!("{name}() takes nothing; it was given {}", given())),
        (Args::Glob, [Value::String(glob)]) => {
            Glob::negatable(glob, false).map_err(|e| format!("{name}({glob:?}): {e}"))?;
            Ok(PyArgs::Glob(glob.clone()))
        }
        (Args::Glob, _) => Err(format!(
            "{name}() takes one glob, a text; it was given {}",
            given()
        )),
        (Args::Pattern, [pattern])
            if let (Some(source), Some(flags)) =
                (pattern["regex"].as_str(), pattern["flags"].as_str()) =>
        {
            let (source, flags) = (source.to_owned(), flags.to_owned());
            JsRegex::new(&source, &flags).map_err(|e| format!("{name}(): {e}"))?;
            Ok(PyArgs::Pattern { source, flags })
        }
        (Args::Pattern, _) => Err(format!(
            "{name}() takes one pattern; it was given {}",
            given()
        )),
        (Args::Names(_), [_, ..]) => args
            .iter()
            .map(|a| {
                a.as_str()
                    .filter(|text| is_dotted(text))
                    .map(str::to_owned)
                    .ok_or(a)
            })
            .collect::<Result<Vec<_>, _>>()
            .map(PyArgs::Names)
            .map_err(|not| not_a_name(&format!("{name}()"), not, words)),
        (Args::Names(_) | Args::Missing, []) => Err(format!("{name}() takes at least one name")),
        (Args::Missing, args) => {
            let is_none = |a: &&Value| {
                let text = a.as_str();
                text.is_some_and(|text| !is_dotted(text) && !may_be_a_glob(text))
            };
            match args.iter().find(is_none) {
                Some(not) => Err(not_a_name(&format!("{name}()"), not, words)),
                None => Missing::read(args, words).map(PyArgs::Missing),
            }
        }
        (Args::MadeValues(admitted), args) => {
            let takes = || {
                format!(
                    "{name}() takes one or more of {}",
                    factories(admitted, words)
                )
            };
            if args.is_empty() {
                return Err(takes());
            }
            args.iter()
                .map(|arg| Target::read(arg, admitted, words))
                .collect::<Result<Vec<_>, _>>()
                .map(PyArgs::Targets)
                .map_err(|why| match args.iter().find_map(Value::as_str) {
                    // The first mistake an author makes: a text where the target it is meant as goes.
                    Some(text) => format!("{name}() takes {}", in_place_of(text, words)),
                    None => format!("{}: {why}", takes()),
                })
        }
        (Args::Options(_), []) => Ok(PyArgs::Options(Vec::new())),
        (Args::Options(defs), [Value::Object(given)]) => {
            read_options(name, defs, given, words).map(PyArgs::Options)
        }
        (Args::Options(_), _) => Err(format!(
            "{name}() takes at most one options object; it was given {}",
            given()
        )),
    }
}

/// That `not`, which `taker`, a step or an option of one, was given, is no dotted name.
fn not_a_name(taker: &str, not: &Value, words: &Words) -> String {
    let called = not.as_str().and_then(|text| text.strip_suffix("()"));
    match called.filter(|name| is_dotted(name)) {
        Some(text) => format!(
            "{taker} takes dotted names (`os.environ`), as texts; {not} is a call: write {}, without the `()`",
            words.text(text)
        ),
        None => format!("{taker} takes dotted names (`os.environ`), as texts; {not} is none"),
    }
}

/// Whether a text that is declared missing may be a glob of the rule's `files()`: a path, a pattern or a Python file's name.
fn may_be_a_glob(text: &str) -> bool {
    text.contains(['/', '*', '?', '[', '{']) || text.ends_with(".py")
}

/// A step's options read by the table: each key one of `defs`, its value what that option takes; any
/// other is refused by name, with the options the step reads (ADR-025 clause 5).
fn read_options(
    step: &str,
    defs: &[OptionDef],
    given: &serde_json::Map<String, Value>,
    words: &Words,
) -> Result<Vec<(&'static str, Value)>, String> {
    if let Some(unknown) = given
        .keys()
        .find(|key| !defs.iter().any(|d| d.name == *key))
    {
        let unknown = words.step(unknown);
        let reads: Vec<&str> = defs.iter().map(|d| words.step(d.name)).collect();
        return Err(format!(
            "{step}() has no option `{unknown}`: it reads {}",
            reads.join(", ")
        ));
    }
    let mut read = Vec::new();
    for def in defs {
        match (def.takes, given.get(def.name)) {
            (_, None) | (OptionKind::Flag, Some(Value::Bool(false))) => {}
            (OptionKind::Flag, Some(value @ Value::Bool(true))) => {
                read.push((def.name, value.clone()));
            }
            (OptionKind::OneOf(texts), Some(value @ Value::String(text)))
                if texts.contains(&text.as_str()) =>
            {
                read.push((def.name, value.clone()));
            }
            (OptionKind::Flag, Some(other)) => {
                return Err(format!(
                    "{step}()'s option `{}` is {other}, not true or false",
                    words.step(def.name)
                ));
            }
            (OptionKind::Folder | OptionKind::Folders | OptionKind::Globs, Some(_)) => {
                return Err(format!(
                    "{step}()'s option `{}` is project()'s to take",
                    words.step(def.name)
                ));
            }
            (OptionKind::Names(_), Some(Value::Array(names))) if !names.is_empty() => {
                let is_none = |name: &&Value| !name.as_str().is_some_and(is_dotted);
                if let Some(not) = names.iter().find(is_none) {
                    let option = format!("{step}()'s option `{}`", words.step(def.name));
                    return Err(not_a_name(&option, not, words));
                }
                read.push((def.name, Value::from(names.clone())));
            }
            (OptionKind::Names(_), Some(other)) => {
                return Err(format!(
                    "{step}()'s option `{}` is {other}, not a list of dotted names",
                    words.step(def.name)
                ));
            }
            (OptionKind::OneOf(texts), Some(other)) => {
                return Err(format!(
                    "{step}()'s option `{}` is {other}, not one of '{}'",
                    words.step(def.name),
                    texts.join("', '")
                ));
            }
        }
    }
    Ok(read)
}

/// An option that says nothing of `subject` is refused by name: a rule given one would read as if it asked for less.
fn options_read_on(
    subject: &str,
    def: &StepDef,
    args: &PyArgs,
    words: &Words,
) -> Result<(), String> {
    let (Args::Options(defs), PyArgs::Options(given)) = (def.args, args) else {
        return Ok(());
    };
    let is_given = |option: &&OptionDef| given.iter().any(|(name, _)| *name == option.name);
    for option in defs.iter().filter(is_given) {
        if let Some(subjects) = option
            .subjects
            .filter(|subjects| !subjects.contains(&subject))
        {
            let readers: Vec<String> = subjects
                .iter()
                .map(|s| format!("{}()", words.step(s)))
                .collect();
            return Err(format!(
                "{}()'s option `{}` reads on {}, not on {}()",
                words.step(def.name),
                words.step(option.name),
                readers.join(", "),
                words.step(subject)
            ));
        }
    }
    Ok(())
}

/// One of eess-py's steps on `subject`, read or refused by name.
fn read_step(
    subject: &'static str,
    name: &str,
    args: &[Value],
    words: &Words,
) -> Result<PyStep, String> {
    let Some(def) = STEPS.iter().find(|d| d.name == name) else {
        return Err(format!(
            "the builder step `{}()` is not eess-py's",
            words.step(name)
        ));
    };
    if !def.subjects.contains(&subject) {
        let readers = def
            .subjects
            .iter()
            .map(|s| format!("{}()", words.step(s)))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "{}() reads on {readers}, not on {}()",
            words.step(name),
            words.step(subject)
        ));
    }
    let args = read_args(name, def.args, args, words)?;
    options_read_on(subject, def, &args, words)?;
    // `satisfy()` is a filter and a condition of one name: what it was given says which.
    let kind = match &args {
        PyArgs::Written(written) => written.kind(),
        _ => def.kind,
    };
    Ok(PyStep {
        name: def.name,
        kind,
        args,
    })
}

/// Which comments a rule means is said by a filter: eess-py reads one kind today, and a rule that named none would mean others
/// with each kind that it learns to read.
fn which_comments(subject: &str, steps: &RuleSteps<PyStep>, words: &Words) -> Result<(), String> {
    let says = |step: &RuleStep<PyStep>| matches!(step, RuleStep::Dialect(step) if step.name == "areTypeIgnores");
    if subject != "comments" || steps.steps.iter().any(says) {
        return Ok(());
    }
    Err(format!(
        "comments() does not say which comments: write .{}(), the one kind that eess-py reads",
        words.step("areTypeIgnores")
    ))
}

/// Gives each word that is a filter and a condition the kind of the phase it stands in: `.that().extend(…)` selects the classes that
/// `.should().extend(…)` asks (plan 1235, decision 9). A function of the author's says itself which it is, and stays so.
fn of_its_phase(steps: &mut RuleSteps<PyStep>) {
    let mut kind = Kind::Filter;
    for step in &mut steps.steps {
        match step {
            RuleStep::Should => kind = Kind::Condition,
            RuleStep::That => kind = Kind::Filter,
            RuleStep::Dialect(step) => {
                let is_both = |step: &PyStep| {
                    let defs = STEPS.iter().filter(|def| def.name == step.name);
                    defs.count() > 1 && !matches!(step.args, PyArgs::Written(_))
                };
                if is_both(step) {
                    step.kind = kind;
                }
            }
        }
    }
}

/// A condition is written after `.should()`, which is what makes it assert: one written before it, or
/// after a second `.that()`, is refused by name rather than counted as asserting (the re-checks of
/// tasks 30 to 32).
fn conditions_assert(steps: &RuleSteps<PyStep>, words: &Words) -> Result<(), String> {
    let mut asserting = false;
    for step in &steps.steps {
        match step {
            RuleStep::Should => asserting = true,
            RuleStep::That => asserting = false,
            RuleStep::Dialect(step) if step.kind == Kind::Condition && !asserting => {
                return Err(format!(
                    "`{}()` is a condition, written before .should(): a condition asserts, so write .should() before it",
                    words.step(step.name)
                ));
            }
            RuleStep::Dialect(_) => {}
        }
    }
    Ok(())
}

/// A call is of one function, so two `.call()` filters keep none, and a rule of them would pass over the calls of both: a call is kept
/// where every filter holds of it, and one filter holds where any of its names does.
fn one_call_filter(steps: &RuleSteps<PyStep>, words: &Words) -> Result<(), String> {
    let calls = steps.steps.iter().filter_map(|step| match step {
        RuleStep::Dialect(step) if step.name == "call" => Some(&step.args),
        _ => None,
    });
    let calls: Vec<&PyArgs> = calls.collect();
    if calls.len() < 2 {
        return Ok(());
    }
    let names = calls.iter().filter_map(|args| match args {
        PyArgs::Names(names) => Some(names),
        _ => None,
    });
    let names: Vec<&str> = names.flatten().map(String::as_str).collect();
    Err(format!(
        "{}() is written {} times, and no call is of two functions, so the rule would keep none: name them all in one, `{}`",
        words.step("call"),
        calls.len(),
        words.called("call", &names)
    ))
}

/// The rule a chain writes: its subject, the `project()` it reads, and every step after it.
pub fn read(chain: &[Value], words: &Words) -> Result<PyRule, String> {
    let (head, steps) = chain.split_first().ok_or("an empty chain")?;
    let name = head["name"].as_str().unwrap_or_default();
    let Some(&subject) = SUBJECTS.iter().find(|subject| **subject == name) else {
        let subjects = SUBJECTS
            .iter()
            .map(|subject| format!("{}()", words.step(subject)))
            .collect::<Vec<_>>()
            .join(", ");
        return Err(format!(
            "a rule that starts with `{}()`, which is no subject of eess-py's: {subjects}",
            words.step(name)
        ));
    };
    let project = match head["args"].as_array().map(Vec::as_slice) {
        Some([value]) => project::project_call(value, words)?,
        _ => {
            let spelt = words.step(subject);
            return Err(format!(
                "{spelt}() takes one project(), as `{spelt}(project(…))`"
            ));
        }
    };
    let mut steps = read_rule_steps(steps, &mut |name, args| {
        read_step(subject, name, args, words)
    })?;
    of_its_phase(&mut steps);
    which_comments(subject, &steps, words)?;
    conditions_assert(&steps, words)?;
    one_call_filter(&steps, words)?;
    let rule = PyRule {
        subject,
        project,
        steps,
        words: words.clone(),
    };
    Ok(rule)
}

impl PyRule {
    /// The targets of the rule's import conditions, in order.
    pub(crate) fn targets(&self) -> impl Iterator<Item = &Target> {
        self.targets_judged().map(|(target, _)| target)
    }

    /// The targets of the rule's import conditions, in order, each with whether its condition forbids it, as `notImport` does, or
    /// allows it.
    pub(crate) fn targets_judged(&self) -> impl Iterator<Item = (&Target, bool)> {
        self.of_kind(Kind::Condition)
            .filter_map(|step| match &step.args {
                PyArgs::Targets(targets) => Some((step.name == "notImport", targets)),
                _ => None,
            })
            .flat_map(|(forbids, targets)| targets.iter().map(move |target| (target, forbids)))
    }

    /// The names the rule's steps ask for of what a module defines, each with its step.
    pub(crate) fn definitions(&self) -> impl Iterator<Item = (&PyStep, &Vec<String>)> {
        self.steps.steps.iter().filter_map(|step| match step {
            RuleStep::Dialect(step) if step.kind != Kind::Declaration => match &step.args {
                PyArgs::Names(names) => Some((step, names)),
                _ => None,
            },
            _ => None,
        })
    }

    /// What the rule declares missing, in the order written.
    pub(crate) fn declared(&self) -> impl Iterator<Item = &Missing> {
        self.of_kind(Kind::Declaration)
            .filter_map(|step| match &step.args {
                PyArgs::Missing(declared) => Some(declared),
                _ => None,
            })
            .flatten()
    }

    /// The globs of the rule's `files()`, as written.
    pub(crate) fn globs(&self) -> impl Iterator<Item = &String> {
        self.targets()
            .filter_map(|target| match target {
                Target::Files(globs) => Some(globs),
                _ => None,
            })
            .flatten()
    }

    /// The globs of `files()` that `.expectMissing(…)` declares that no file meets (plan 1248): each text that the rule has in one,
    /// or that is no name.
    pub(crate) fn missing_globs(&self) -> impl Iterator<Item = &Missing> {
        self.declared().filter(|missing| {
            !is_dotted(&missing.text) || self.globs().any(|glob| *glob == missing.text)
        })
    }

    /// The names `.expectMissing(…)` declares that nothing in the environment has: each text that is one, but for one that the rule
    /// has as a glob of `files()` alone (`legacy.py`).
    pub(crate) fn missing(&self) -> impl Iterator<Item = &String> {
        let names = self.declared().map(|missing| &missing.text);
        names.filter(|text| {
            is_dotted(text) && (self.asks_for(text) || !self.globs().any(|glob| glob == *text))
        })
    }

    /// Whether a condition of the rule has `name` in `modulesNamed()`, or a step of it asks for it.
    fn asks_for(&self, name: &String) -> bool {
        self.targets()
            .any(|target| matches!(target, Target::ModulesNamed(names) if names.contains(name)))
            || self.definitions().any(|(_, names)| names.contains(name))
    }

    /// The names `.expectMissing()` declares that declare nothing, in the order written: one that no condition of the rule has
    /// in `modulesNamed()` and no step of it asks for (spike 0695, point 7). Each is a finding of the rule itself where it is
    /// judged ([`PyRule::stale_said`]), which nothing lowers, as the refusal it was failed every door: what makes a name stale
    /// will be asked of the project's imports too (plan 0686, task 92; spike 1048), and that needs the facts.
    pub(crate) fn stale(&self) -> impl Iterator<Item = &String> {
        self.missing().filter(|name| !self.asks_for(name))
    }

    /// What is said of a stale declaration of `name`, after "this rule's": of a rule whose conditions judge imports, that
    /// no import of what it selects is of the name either.
    pub(crate) fn stale_said(&self, name: &str) -> String {
        let imports = match self.targets().next() {
            Some(_) => format!(
                ", no step of it asks for it, and no import of the modules it selects is of a module `{name}` that nothing holds"
            ),
            None => ", and no step of it asks for it".to_owned(),
        };
        format!(
            ".{} is stale: no condition of the rule has `{name}` in {}(){imports}",
            self.words.called("expectMissing", &[name]),
            self.words.step("modulesNamed")
        )
    }

    /// `describeRule().rule`: the subject, its filters after "that", its conditions after
    /// "should".
    pub fn description(&self) -> String {
        let (filters, conditions) = self.phases();
        // In words, as each step's name is: a sentence, not the plan's own name of it (`exceptHandlers`).
        let mut parts = vec![words(self.subject)];
        if !filters.is_empty() {
            parts.push(format!("that {}", filters.join(" and ")));
        }
        if !conditions.is_empty() {
            parts.push(format!("should {}", conditions.join(" and ")));
        }
        parts.join(" ")
    }

    /// The steps' words, in the phase each was written in.
    fn phases(&self) -> (Vec<String>, Vec<String>) {
        let (mut filters, mut conditions, mut asserting) = (Vec::new(), Vec::new(), false);
        for step in &self.steps.steps {
            match step {
                RuleStep::Should => asserting = true,
                RuleStep::That => asserting = false,
                // A declaration says something of the rule, and is no part of its sentence.
                RuleStep::Dialect(s) if s.kind == Kind::Declaration => {}
                RuleStep::Dialect(s) if asserting => conditions.push(s.describe()),
                RuleStep::Dialect(s) => filters.push(s.describe()),
            }
        }
        (filters, conditions)
    }

    /// The filters written after a `.should()` (`_misplaced`): they narrow the selection the
    /// conditions run over, so the rule asserts nothing (the kernel's advice says so).
    pub(crate) fn misplaced(&self) -> Vec<String> {
        let mut asserting = false;
        let mut misplaced = Vec::new();
        for step in &self.steps.steps {
            match step {
                RuleStep::Should => asserting = true,
                RuleStep::That => asserting = false,
                RuleStep::Dialect(s) if asserting && s.kind == Kind::Filter => {
                    misplaced.push(s.describe())
                }
                RuleStep::Dialect(_) => {}
            }
        }
        misplaced
    }

    /// `assertsCardinality()`: whether an empty selection is what the rule asserts, as it is where each of its conditions is
    /// `notExist` (the kernel's `marksAssertsCardinality`; ADR-010). One that asks something else of its elements as well
    /// has none to ask it of, and is the kernel's finding of a rule that examined nothing.
    pub(crate) fn asserts_cardinality(&self) -> bool {
        let mut conditions = self.of_kind(Kind::Condition).peekable();
        conditions.peek().is_some() && conditions.all(|condition| condition.name == NOT_EXIST)
    }

    /// The rule's steps of `kind`, in order, whichever phase each was written in.
    pub(crate) fn of_kind(&self, kind: Kind) -> impl Iterator<Item = &PyStep> {
        self.steps.steps.iter().filter_map(move |step| match step {
            RuleStep::Dialect(step) if step.kind == kind => Some(step),
            _ => None,
        })
    }

    /// The functions of its author's among the rule's steps of `kind`, in order.
    pub(crate) fn by_hand(&self, kind: Kind) -> impl Iterator<Item = &Written> {
        self.of_kind(kind).filter_map(|step| match &step.args {
            PyArgs::Written(written) => Some(written),
            _ => None,
        })
    }

    /// `describeRule()`: the sentence, and each of the rule's metadata and reason that is given.
    pub fn describe(&self) -> Value {
        let mut out = serde_json::Map::new();
        out.insert("rule".into(), self.description().into());
        for (key, value) in [
            ("id", &self.steps.id),
            ("because", &self.steps.because),
            ("suggestion", &self.steps.suggestion),
            ("docs", &self.steps.docs),
            ("imperative", &self.steps.imperative),
        ] {
            if let Some(value) = value {
                out.insert(key.into(), value.clone().into());
            }
        }
        Value::Object(out)
    }

    /// What the kernel's terminal reads of the rule.
    pub fn terminal(&self) -> TerminalRule {
        TerminalRule {
            words: self.words.clone(),
            description: self.description(),
            id: self.steps.id.clone(),
            reason: self.steps.because.clone(),
            suggestion: self.steps.suggestion.clone(),
            docs: self.steps.docs.clone(),
            expect_empty: self.steps.expect_empty,
            asserts_cardinality: self.asserts_cardinality(),
            expect_all_excluded: self.steps.expect_all_excluded,
        }
    }
}

/// The seam's answer to `{"op": "rule", "plan": {"chain"}, "describe": true}`: `describeRule()`
/// read off the plan, loading nothing.
pub fn describe_answer(plan: &Value) -> Value {
    described_answer(plan, |chain| {
        read(chain, &eess_kernel::words::TYPESCRIPT).map(|rule| rule.describe())
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::targets::VALUES;
    use eess_kernel::words::TYPESCRIPT;

    /// The plan read in TypeScript's words, as a rule with no host is.
    fn read(chain: &[Value]) -> Result<PyRule, String> {
        super::read(chain, &TYPESCRIPT)
    }

    fn read_args(name: &str, takes: Args, args: &[Value]) -> Result<PyArgs, String> {
        super::read_args(name, takes, args, &TYPESCRIPT)
    }
    use serde_json::json;

    pub(crate) fn chain(subject: &str, steps: Value) -> Vec<Value> {
        let mut chain = vec![json!({ "name": subject, "args": [
            { "chain": [{ "name": "project", "args": [{}] }] }
        ] })];
        chain.extend(steps.as_array().cloned().unwrap_or_default());
        chain
    }

    pub(crate) fn step(name: &str, args: Value) -> Value {
        json!({ "name": name, "args": args })
    }

    /// Every refusal of ADR-025 clause 5 that reading a plan can give, each by name.
    #[test]
    fn what_eess_py_does_not_read_is_refused_by_name() {
        let refused = |c: Vec<Value>| read(&c).unwrap_err();
        assert!(refused(chain("packages", json!([]))).contains("no subject of eess-py's"));
        assert!(
            refused(chain(
                "functions",
                json!([step("haveTypeHints", json!([]))])
            ))
            .contains("`haveTypeHints()` is a condition, written before .should()")
        );
        assert!(
            refused(chain(
                "functions",
                json!([
                    step("should", json!([])),
                    step("that", json!([])),
                    step("notHaveTypeHints", json!([]))
                ])
            ))
            .contains("`notHaveTypeHints()` is a condition, written before .should()")
        );
        assert!(
            refused(chain(
                "modules",
                json!([step("haveDecorator", json!(["x"]))])
            ))
            .contains("reads on functions(), not on modules()")
        );
        assert!(
            refused(chain(
                "variables",
                json!([
                    step("should", json!([])),
                    step("haveTypeHints", json!([{ "ignoreStarArgs": true }]))
                ])
            ))
            .contains("option `ignoreStarArgs` reads on functions(), not on variables()")
        );
        // A name declared missing is one a condition names.
        let expecting = |name: &str| {
            read(&chain(
                "modules",
                json!([
                    step("should", json!([])),
                    step(
                        "notImport",
                        json!([{ "chain": [step("modulesNamed", json!(["app.db"]))] }])
                    ),
                    step("expectMissing", json!([name]))
                ]),
            ))
        };
        let stale = |name: &str| -> Vec<String> {
            let rule = expecting(name).unwrap();
            rule.stale().map(|name| rule.stale_said(name)).collect()
        };
        assert!(stale("app.db").is_empty());
        assert_eq!(
            stale("app"),
            [
                ".expectMissing('app') is stale: no condition of the rule has `app` in modulesNamed(), no step of it asks for it, and no import of the modules it selects is of a module `app` that nothing holds"
            ]
        );
        assert!(
            refused(chain("modules", json!([step("frobnicate", json!([]))])))
                .contains("`frobnicate()` is not eess-py's")
        );
        assert!(
            refused(chain(
                "modules",
                json!([step("satisfy", json!([{ "host": 0 }]))])
            ))
            .contains("satisfy() reads on functions(), calls(), not on modules()")
        );
        assert!(
            refused(chain("modules", json!([step("resideIn", json!([1]))]))).contains("one glob")
        );
        // A step is refused for what it was given, by the table's shape.
        assert!(
            refused(chain(
                "modules",
                json!([step("should", json!([])), step("notImport", json!(["os"]))])
            ))
            .contains("notImport() takes modulesNamed('os'), not 'os'")
        );
        assert!(
            refused(chain("modules", json!([step("expectMissing", json!([]))])))
                .contains("at least one name")
        );
        assert!(
            refused(chain("modules", json!([step("because", json!([null]))]))).contains("null")
        );
        assert!(refused(vec![json!({ "name": "modules", "args": [] })]).contains("one project()"));
        assert!(
            refused(chain("modules", json!([step("excluding", json!([null]))])))
                .contains("by leaving it out")
        );
    }

    /// `haveNameMatching` takes one pattern, its text and its flags, and is refused by name for anything else, for a pattern
    /// that is none, and on a subject with no class in it (plan 1235, decision 11).
    #[test]
    fn a_pattern_is_read_by_its_text_and_its_flags() {
        let matching = |subject: &str, args: Value| {
            let steps = json!([
                step("haveNameMatching", args),
                step("should", json!([])),
                step(NOT_EXIST, json!([]))
            ]);
            read(&chain(subject, steps))
        };
        let pattern = |source: &str, flags: &str| json!([{ "regex": source, "flags": flags }]);
        for (flags, said) in [("", "/Repository$/"), ("i", "/Repository$/i")] {
            let rule = matching("classes", pattern("Repository$", flags)).unwrap();
            let sentence = format!("classes that have name matching {said} should not exist");
            assert_eq!(rule.description(), sentence);
        }
        let refused = |subject: &str, args: Value| matching(subject, args).unwrap_err();
        for given in [
            json!([]),
            json!(["Repository$"]),
            json!([{ "regex": 1, "flags": "" }]),
            json!([{ "regex": "a", "flags": null }]),
            json!([{ "regex": "a", "flags": "" }, { "regex": "b", "flags": "" }]),
        ] {
            assert_eq!(
                refused("classes", given.clone()),
                format!("haveNameMatching() takes one pattern; it was given {given}")
            );
        }
        let no_pattern = refused("classes", pattern("(", ""));
        assert!(
            no_pattern.starts_with("haveNameMatching(): pattern /(/ is not read"),
            "{no_pattern}"
        );
        assert!(
            refused("functions", pattern("a", ""))
                .contains("haveNameMatching() reads on classes(), not on functions()")
        );
    }

    /// A word that is a filter and a condition is the one or the other by where it stands, also after a second `.that()`, and one
    /// that only filters is a filter wherever it stands (plan 1235, decision 9).
    #[test]
    fn a_word_of_both_kinds_has_the_kind_of_its_phase() {
        let name = || step("haveNameMatching", json!([{ "regex": "^A", "flags": "" }]));
        let steps = json!([
            name(),
            step("should", json!([])),
            name(),
            step("andShould", json!([])),
            step("extend", json!(["app.B"])),
            step("resideIn", json!(["app/**"])),
            step("that", json!([])),
            step("extend", json!(["app.C"])),
        ]);
        let rule = read(&chain("classes", steps)).unwrap();
        let kinds =
            |kind: Kind| -> Vec<&str> { rule.of_kind(kind).map(|step| step.name).collect() };
        assert_eq!(kinds(Kind::Condition), ["haveNameMatching", "extend"]);
        assert_eq!(
            kinds(Kind::Filter),
            ["haveNameMatching", "resideIn", "extend"]
        );
        assert_eq!(rule.misplaced(), ["reside in 'app/**'"]);
        assert_eq!(
            rule.description(),
            "classes that have name matching /^A/ and extend 'app.C' should have name matching /^A/ and extend 'app.B' and reside in 'app/**'"
        );
    }

    /// A function of the author's is what it was written as, wherever it stands: a predicate after `should` asserts nothing, and a
    /// condition before it is refused.
    #[test]
    fn a_function_of_the_authors_is_what_it_was_written_as() {
        let short = json!([{ "host": 0, "as": "predicate", "description": "are short" }]);
        let new =
            json!([{ "host": 0, "as": "condition", "description": "be new", "each": "is old" }]);
        let after = json!([step("should", json!([])), step("satisfy", short)]);
        let rule = read(&chain("functions", after)).unwrap();
        assert_eq!(rule.of_kind(Kind::Condition).count(), 0);
        assert_eq!(rule.misplaced(), ["are short"]);
        let before = json!([step("satisfy", new), step("should", json!([]))]);
        let refused = read(&chain("functions", before)).unwrap_err();
        assert!(
            refused.contains("`satisfy()` is a condition, written before .should()"),
            "{refused}"
        );
    }

    /// `notExist` reads on every subject, takes nothing, and is a condition; a rule of it alone asserts cardinality, as the
    /// family's rules of absence do, and one that asks something else of its elements as well does not (plan 0686, task 94).
    #[test]
    fn a_rule_whose_every_condition_is_not_exist_asserts_cardinality() {
        let of = |subject: &str, after: Value| {
            let filter = match subject {
                "comments" => json!([step("areTypeIgnores", json!([]))]),
                _ => json!([]),
            };
            let mut steps = filter.as_array().cloned().unwrap_or_default();
            steps.push(step("should", json!([])));
            steps.extend(after.as_array().cloned().unwrap_or_default());
            read(&chain(subject, Value::from(steps)))
        };
        let absent = json!([step(NOT_EXIST, json!([]))]);
        for subject in SUBJECTS {
            let rule = of(subject, absent.clone()).unwrap();
            assert!(rule.asserts_cardinality(), "{subject}");
            assert!(rule.terminal().asserts_cardinality, "{subject}");
            assert!(
                rule.description().ends_with(" should not exist"),
                "{subject}"
            );
        }
        let twice = json!([
            step(NOT_EXIST, json!([])),
            step("andShould", json!([])),
            step(NOT_EXIST, json!([]))
        ]);
        assert!(of("modules", twice).unwrap().asserts_cardinality());
        let beside = json!([
            step(NOT_EXIST, json!([])),
            step("andShould", json!([])),
            step("notBeSilent", json!([]))
        ]);
        assert!(!of("exceptHandlers", beside).unwrap().asserts_cardinality());
        let other = json!([step("notBeSilent", json!([]))]);
        assert!(!of("exceptHandlers", other).unwrap().asserts_cardinality());
        // No condition is none that an empty selection meets: a declaration is the terminal's to read.
        assert!(!of("modules", json!([])).unwrap().asserts_cardinality());
        let declared = json!([step("expectEmpty", json!([]))]);
        assert!(!of("modules", declared).unwrap().asserts_cardinality());
        let given = of("modules", json!([step(NOT_EXIST, json!(["app"]))])).unwrap_err();
        assert!(given.contains("notExist() takes nothing"), "{given}");
        let before = read(&chain("modules", json!([step(NOT_EXIST, json!([]))]))).unwrap_err();
        assert!(
            before.contains("`notExist()` is a condition, written before .should()"),
            "{before}"
        );
    }

    /// The table of which subject reads which step, and what each takes, is written out as data
    /// (spike 0695, point 5): eess-py's API, which task 81's description must equal. A change to the table is a change to
    /// this file.
    #[test]
    fn the_step_table_is_the_committed_one() {
        let table = json!({
            "subjects": SUBJECTS,
            "steps": STEPS.iter().map(|d| json!({
                "name": d.name, "kind": d.kind, "subjects": d.subjects, "args": d.args,
            })).collect::<Vec<_>>(),
            // The one a subject takes, then those a condition does.
            "project": { "name": "project", "args": Args::Options(PROJECT_OPTIONS) },
            "values": VALUES,
            "elements": crate::elements::ELEMENTS,
        });
        let written = format!("{}\n", serde_json::to_string_pretty(&table).unwrap());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("steps.json");
        // `EESS_PY_WRITE_STEPS=1` writes it, on purpose, after a change to the table.
        if std::env::var_os("EESS_PY_WRITE_STEPS").is_some() {
            std::fs::write(&path, &written).unwrap();
        }
        let committed = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            committed, written,
            "steps.json is not the table: run with EESS_PY_WRITE_STEPS=1 after changing it on purpose"
        );
        // An author's function is asked about the elements that have a record, and no others.
        let written: Vec<_> = STEPS
            .iter()
            .filter(|d| matches!(d.args, Args::Written))
            .collect();
        let kinds: Vec<_> = written.iter().map(|d| (d.name, d.kind)).collect();
        assert_eq!(
            kinds,
            [
                (author::SATISFY, Kind::Filter),
                (author::SATISFY, Kind::Condition)
            ]
        );
        let recorded: Vec<_> = crate::elements::ELEMENTS
            .iter()
            .filter_map(|def| def.subject)
            .collect();
        assert!(written.iter().all(|d| d.subjects == recorded));
        // A step admits only made values there are, and each is admitted by some step.
        let admitted: std::collections::BTreeSet<&str> = STEPS
            .iter()
            .filter_map(|def| match def.args {
                Args::MadeValues(admitted) => Some(admitted),
                _ => None,
            })
            .flatten()
            .copied()
            .collect();
        assert_eq!(admitted, VALUES.iter().map(|def| def.name).collect());
    }

    /// A name written with `()`, and a second `call()`, are refused with what to write instead.
    #[test]
    fn a_name_written_as_a_call_and_a_second_filter_by_call_are_refused_with_what_to_write() {
        let refused = |steps: Value| {
            let project = json!({ "chain": [step("project", json!([{}]))] });
            let mut chain = vec![step("calls", json!([project]))];
            chain.extend(steps.as_array().unwrap().iter().cloned());
            read(&chain).unwrap_err()
        };
        let should = step("should", json!([]));
        assert_eq!(
            refused(json!([should, step("notCall", json!(["os.getenv()"]))])),
            "notCall() takes dotted names (`os.environ`), as texts; \"os.getenv()\" is a call: write 'os.getenv', without the `()`"
        );
        // What is declared missing may be a path too, and a call is none.
        assert_eq!(
            refused(json!([step(
                "expectMissing",
                json!(["app/old/**", "os.getenv()"])
            )])),
            "expectMissing() takes dotted names (`os.environ`), as texts; \"os.getenv()\" is a call: write 'os.getenv', without the `()`"
        );
        let twice = "call() is written 2 times, and no call is of two functions, so the rule would keep none: name them all in one, `call('os.getenv', 'os.putenv')`";
        let (one, other) = (
            step("call", json!(["os.getenv"])),
            step("call", json!(["os.putenv"])),
        );
        let none = step("expectEmpty", json!([]));
        assert_eq!(refused(json!([one, other, should, none])), twice);
        assert_eq!(refused(json!([one, should, other, none])), twice);
    }

    /// A step's arguments are read by what the table says it takes, and refused by name otherwise.
    #[test]
    fn a_steps_arguments_are_read_by_the_table() {
        assert_eq!(
            read_args("resideIn", Args::Glob, &[json!("app/**")]),
            Ok(PyArgs::Glob("app/**".to_owned()))
        );
        assert!(
            read_args("areAsync", Args::None, &[json!(1)])
                .unwrap_err()
                .contains("takes nothing")
        );
        assert!(
            read_args("notCall", Args::Names(NameKind::Definition), &[])
                .unwrap_err()
                .contains("at least one name")
        );
        assert!(
            read_args("notCall", Args::Names(NameKind::Definition), &[json!(1)])
                .unwrap_err()
                .contains("1 is none")
        );
        for not_a_name in ["", "@cache", "os.", "a b", "os.*"] {
            assert!(
                read_args(
                    "notCall",
                    Args::Names(NameKind::Definition),
                    &[json!("os.getenv"), json!(not_a_name)]
                )
                .unwrap_err()
                .contains("takes dotted names"),
                "{not_a_name}"
            );
        }
        let made = |name: &str, args: Value| json!({ "chain": [step(name, args)] });
        assert_eq!(
            read_args(
                "notImport",
                Args::MadeValues(IMPORTED),
                &[made("stdlib", json!([])), made("files", json!(["a.py"]))]
            ),
            Ok(PyArgs::Targets(vec![
                Target::Stdlib,
                Target::Files(vec!["a.py".to_owned()])
            ]))
        );
        let refused = |not_made: &[Value]| {
            read_args("notImport", Args::MadeValues(IMPORTED), not_made).unwrap_err()
        };
        for not_made in [vec![], vec![made("stdlib", json!([])), json!({})]] {
            assert!(
                refused(&not_made)
                    .contains("notImport() takes one or more of files(), modulesNamed()")
            );
        }
        // A text is told the target it is meant as, alone and beside others.
        for texts in [
            vec![json!("os")],
            vec![made("stdlib", json!([])), json!("os")],
        ] {
            assert!(refused(&texts).ends_with("notImport() takes modulesNamed('os'), not 'os'"));
        }
        let options = Args::Options(HINT_OPTIONS);
        assert_eq!(
            read_args("haveTypeHints", options, &[]),
            Ok(PyArgs::Options(Vec::new()))
        );
        // Read in the table's order, a `false` flag as one not given.
        assert_eq!(
            read_args(
                "haveTypeHints",
                options,
                &[json!({ "ignoreInitReturn": true, "refuseAny": false, "ignoreStarArgs": true })]
            ),
            Ok(PyArgs::Options(vec![
                ("ignoreStarArgs", json!(true)),
                ("ignoreInitReturn", json!(true))
            ]))
        );
        let refused = |takes, given: Value| read_args("step", takes, &[given]).unwrap_err();
        assert!(
            read_args("haveTypeHints", options, &[json!({}), json!({})])
                .unwrap_err()
                .contains("at most one")
        );
        assert_eq!(
            refused(options, json!({ "public": true })),
            "step() has no option `public`: it reads ignoreStarArgs, ignoreInitReturn, refuseAny, enumerations"
        );
        for not_a_flag in [json!(null), json!("yes"), json!(1)] {
            assert!(
                refused(options, json!({ "refuseAny": not_a_flag })).contains("not true or false")
            );
        }
        let names = json!(["app.Kind", "gone.Choices"]);
        let named = read_args("step", options, &[json!({ "enumerations": names })]).unwrap();
        assert_eq!(named, PyArgs::Options(vec![(ENUMERATIONS, names)]));
        for not_names in [json!("app.Kind"), json!([]), json!(true), json!(null)] {
            assert!(
                refused(options, json!({ "enumerations": not_names }))
                    .ends_with("not a list of dotted names")
            );
        }
        let not_a_name = refused(options, json!({ "enumerations": ["app.Kind", "app/kind"] }));
        assert_eq!(
            not_a_name,
            "step()'s option `enumerations` takes dotted names (`os.environ`), as texts; \"app/kind\" is none"
        );
        const ONE_OF: &[OptionDef] = &[OptionDef::of("ignoring", OptionKind::OneOf(&["a", "b"]))];
        let one_of = Args::Options(ONE_OF);
        assert_eq!(
            read_args("step", one_of, &[json!({ "ignoring": "b" })]),
            Ok(PyArgs::Options(vec![("ignoring", json!("b"))]))
        );
        // An option reads on every subject its step does, unless the table says on which.
        assert_eq!(OptionDef::of("ignoring", OptionKind::Flag).subjects, None);
        for not_one in [json!("c"), json!(true)] {
            assert!(
                refused(one_of, json!({ "ignoring": not_one })).contains("not one of 'a', 'b'")
            );
        }
    }

    #[test]
    fn a_rule_reads_as_a_sentence_of_its_steps() {
        let rule = read(&chain(
            "modules",
            json!([
                step("resideIn", json!(["app/**"])),
                step("and", json!([])),
                step("doNotResideIn", json!(["app/db.py"])),
                step("rule", json!([{ "id": "r1" }]))
            ]),
        ))
        .unwrap();
        assert_eq!(
            rule.description(),
            "modules that reside in 'app/**' and do not reside in 'app/db.py'"
        );
        assert_eq!(rule.describe()["id"], "r1");
        let rule = read(&chain(
            "functions",
            json!([
                step("should", json!([])),
                step(
                    "haveTypeHints",
                    json!([{ "refuseAny": true, "ignoreStarArgs": true }])
                )
            ]),
        ))
        .unwrap();
        assert_eq!(
            rule.description(),
            "functions should have type hints (ignore star args, refuse any)"
        );
        // A condition's targets are in its sentence, and a declaration is not.
        let rule = read(&chain(
            "modules",
            json!([
                step("should", json!([])),
                step(
                    "onlyImport",
                    json!([
                        { "chain": [step("files", json!(["app/**", "lib/*.py"]))] },
                        { "chain": [step("modulesNamed", json!(["yaml"]))] },
                        { "chain": [step("stdlib", json!([]))] },
                        { "chain": [step("thirdParty", json!([]))] }
                    ])
                ),
                step("expectMissing", json!(["yaml"]))
            ]),
        ))
        .unwrap();
        assert_eq!(
            rule.description(),
            "modules should only import files 'app/**', 'lib/*.py' or modules named 'yaml' or the standard library or third-party modules"
        );
    }
}

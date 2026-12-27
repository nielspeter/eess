//! What an import condition forbids or allows (plan 0686, task 36; spike 0695 points 7 and 11): the
//! made values `files(…)`, `modulesNamed(…)`, `stdlib()` and `thirdParty()`, read off the plan.
use eess_kernel::glob::Glob;
use eess_kernel::words::Words;
use serde::Serialize;
use serde_json::Value;

use crate::resolve::is_dotted;

/// One made value a condition was given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The project's files some glob matches.
    Files(Vec<String>),
    /// The modules of these names, and every module under one.
    ModulesNamed(Vec<String>),
    Stdlib,
    ThirdParty,
}

/// What a made value takes, as the plan writes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ValueArgs {
    /// Nothing.
    None,
    /// One or more globs of files, each matched against a path from the project's root; none negated.
    Globs,
    /// One or more modules' dotted names, each with every module under it.
    ModuleNames,
}

/// One of eess-py's made values: its name as the plan writes it and what it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct ValueDef {
    pub name: &'static str,
    pub args: ValueArgs,
}

/// The made values an import condition takes: the one statement of them, which the reader reads them by
/// and `steps.json` writes out for the generated builders (ADR-027 clause 2).
pub const VALUES: &[ValueDef] = &[
    ValueDef {
        name: "files",
        args: ValueArgs::Globs,
    },
    ValueDef {
        name: "modulesNamed",
        args: ValueArgs::ModuleNames,
    },
    ValueDef {
        name: "stdlib",
        args: ValueArgs::None,
    },
    ValueDef {
        name: "thirdParty",
        args: ValueArgs::None,
    },
];

/// The factories `admitted` names, as a refusal lists them.
pub(crate) fn factories(admitted: &[&str], words: &Words) -> String {
    let calls: Vec<String> = admitted
        .iter()
        .map(|name| format!("{}()", words.step(name)))
        .collect();
    match calls.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => "no made value".to_owned(),
    }
}

/// The target that `text`, given alone, is meant as, and that it is none itself: a module's name, or else the files of a glob.
pub(crate) fn in_place_of(text: &str, words: &Words) -> String {
    // `db.py` is a file, though it reads as a module `py` of `db`.
    let is_file = std::path::Path::new(text).extension() == Some(std::ffi::OsStr::new("py"));
    let made = if is_dotted(text) && !is_file {
        "modulesNamed"
    } else {
        "files"
    };
    format!("{}, not {}", words.called(made, &[text]), words.text(text))
}

impl Target {
    /// The target one made value writes, where it is one of `admitted`, or why it is refused.
    pub fn read(value: &Value, admitted: &[&str], words: &Words) -> Result<Target, String> {
        let none_of = |what: String| format!("{what} is none of {}", factories(admitted, words));
        let step = match value["chain"].as_array().map(Vec::as_slice) {
            Some([step]) => step,
            _ => return Err(none_of(value.to_string())),
        };
        let name = step["name"].as_str().unwrap_or_default();
        let spelt = words.step(name);
        let def = VALUES
            .iter()
            .find(|def| def.name == name && admitted.contains(&name))
            .ok_or_else(|| none_of(format!("`{spelt}()`")))?;
        let args = step["args"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let texts = read_texts(def, args).ok_or_else(|| {
            let takes = match def.args {
                ValueArgs::None => "nothing",
                ValueArgs::Globs | ValueArgs::ModuleNames => "one or more texts",
            };
            format!("{spelt}() takes {takes}; it was given {}", step["args"])
        })?;
        match def.args {
            ValueArgs::None => {}
            ValueArgs::Globs => {
                for glob in &texts {
                    if glob.is_empty() || glob.starts_with('!') {
                        return Err(format!(
                            "{spelt}() names the files its globs match, and '{glob}' names none: write the globs of the files themselves"
                        ));
                    }
                    Glob::new(glob, false).map_err(|e| format!("{spelt}({glob:?}): {e}"))?;
                }
            }
            ValueArgs::ModuleNames => {
                if let Some(not) = texts.iter().find(|name| !is_dotted(name)) {
                    return Err(format!(
                        "{spelt}() takes module names (`app.db`), each with every module under it; '{not}' is none"
                    ));
                }
            }
        }
        match name {
            "files" => Ok(Target::Files(texts)),
            "modulesNamed" => Ok(Target::ModulesNamed(texts)),
            "stdlib" => Ok(Target::Stdlib),
            "thirdParty" => Ok(Target::ThirdParty),
            _ => Err(none_of(format!("`{spelt}()`"))),
        }
    }

    /// The target of each of its names or globs alone; none for one that takes none.
    pub(crate) fn each(&self) -> Vec<Target> {
        let of = |texts: &[String], one: fn(Vec<String>) -> Target| {
            let each = texts.iter().map(|text| one(vec![text.clone()]));
            each.collect()
        };
        match self {
            Target::Files(globs) => of(globs, Target::Files),
            Target::ModulesNamed(names) => of(names, Target::ModulesNamed),
            Target::Stdlib | Target::ThirdParty => Vec::new(),
        }
    }

    /// The target as a rule's sentence and a finding name it.
    pub fn describe(&self) -> String {
        let quoted = |texts: &[String]| {
            let texts: Vec<String> = texts.iter().map(|text| format!("'{text}'")).collect();
            texts.join(", ")
        };
        match self {
            Target::Files(globs) => format!("files {}", quoted(globs)),
            Target::ModulesNamed(names) => format!("modules named {}", quoted(names)),
            Target::Stdlib => "the standard library".to_owned(),
            Target::ThirdParty => "third-party modules".to_owned(),
        }
    }
}

/// The texts a made value was given, one or more where it takes any and none where it takes nothing; `None`
/// where it was given otherwise.
fn read_texts(def: &ValueDef, args: &[Value]) -> Option<Vec<String>> {
    let texts = args.iter().map(|arg| arg.as_str().map(str::to_owned));
    let texts: Vec<String> = texts.collect::<Option<_>>()?;
    (texts.is_empty() == (def.args == ValueArgs::None)).then_some(texts)
}

/// The targets of one condition, as a sentence lists them.
pub fn described(targets: &[Target]) -> String {
    let targets: Vec<String> = targets.iter().map(Target::describe).collect();
    targets.join(" or ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use eess_kernel::words::TYPESCRIPT;
    use serde_json::json;

    const EACH: &[&str] = &["files", "modulesNamed", "stdlib", "thirdParty"];

    fn read(name: &str, args: Value) -> Result<Target, String> {
        Target::read(
            &json!({ "chain": [{ "name": name, "args": args }] }),
            EACH,
            &TYPESCRIPT,
        )
    }

    /// A step takes the factories its table says, and the table's are all read.
    #[test]
    fn a_step_admits_the_factories_it_names() {
        assert_eq!(EACH, VALUES.iter().map(|def| def.name).collect::<Vec<_>>());
        let files = json!({ "chain": [{ "name": "files", "args": ["a.py"] }] });
        let refused = |admitted| Target::read(&files, admitted, &TYPESCRIPT).unwrap_err();
        assert_eq!(refused(&["stdlib"]), "`files()` is none of stdlib()");
        assert_eq!(
            refused(&["stdlib", "thirdParty"]),
            "`files()` is none of stdlib() or thirdParty()"
        );
        assert_eq!(refused(&[]), "`files()` is none of no made value");
    }

    /// A text where a target goes is told the target it is meant as, and that is one.
    #[test]
    fn a_text_is_told_the_target_it_is_meant_as() {
        for (text, meant) in [
            ("sqlite3", "modulesNamed('sqlite3'), not 'sqlite3'"),
            ("app.db", "modulesNamed('app.db'), not 'app.db'"),
            ("app/db.py", "files('app/db.py'), not 'app/db.py'"),
            ("db.py", "files('db.py'), not 'db.py'"),
            ("app/**", "files('app/**'), not 'app/**'"),
        ] {
            assert_eq!(in_place_of(text, &TYPESCRIPT), meant);
        }
    }

    /// Each factory is read, and anything else refused by name.
    #[test]
    fn a_target_is_one_of_the_four_factories() {
        assert_eq!(
            read("files", json!(["app/**", "x.py"])),
            Ok(Target::Files(vec!["app/**".to_owned(), "x.py".to_owned()]))
        );
        assert_eq!(
            read("modulesNamed", json!(["app.db"])),
            Ok(Target::ModulesNamed(vec!["app.db".to_owned()]))
        );
        assert_eq!(read("stdlib", json!([])), Ok(Target::Stdlib));
        assert_eq!(read("thirdParty", json!([])), Ok(Target::ThirdParty));
        for (name, args, why) in [
            ("files", json!([]), "takes one or more texts"),
            ("files", json!([1]), "takes one or more texts"),
            ("files", json!(["!app/**"]), "'!app/**' names none"),
            ("files", json!([""]), "names none"),
            ("modulesNamed", json!([]), "takes one or more texts"),
            ("modulesNamed", json!(["app/**"]), "'app/**' is none"),
            ("modulesNamed", json!(["app."]), "'app.' is none"),
            ("stdlib", json!(["os"]), "takes nothing"),
            ("thirdParty", json!([1]), "takes nothing"),
            ("folders", json!(["x"]), "`folders()` is none of files()"),
        ] {
            let refused = read(name, args).unwrap_err();
            assert!(refused.contains(why), "{refused}");
        }
        for not_one in [json!({}), json!({ "chain": [] }), json!("os")] {
            assert!(
                Target::read(&not_one, EACH, &TYPESCRIPT)
                    .unwrap_err()
                    .contains("is none of files()")
            );
        }
    }
}

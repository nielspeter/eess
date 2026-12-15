//! What an import condition forbids or allows (plan 0686, task 36; spike 0695 points 7 and 11): the
//! made values `files(…)`, `modulesNamed(…)`, `stdlib()` and `thirdParty()`, read off the plan.
use eess_kernel::glob::Glob;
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

/// The four factories, as a refusal names them.
pub const FACTORIES: &str = "files(), modulesNamed(), stdlib() or thirdParty()";

impl Target {
    /// The target one made value writes, or why it is refused.
    pub fn read(value: &Value) -> Result<Target, String> {
        let step = match value["chain"].as_array().map(Vec::as_slice) {
            Some([step]) => step,
            _ => return Err(format!("{value} is none of {FACTORIES}")),
        };
        let name = step["name"].as_str().unwrap_or_default();
        let args = step["args"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default();
        let texts = || {
            args.iter()
                .map(|arg| arg.as_str().map(str::to_owned))
                .collect::<Option<Vec<_>>>()
                .filter(|texts| !texts.is_empty())
                .ok_or_else(|| {
                    format!(
                        "{name}() takes one or more texts; it was given {}",
                        step["args"]
                    )
                })
        };
        match name {
            "files" => {
                let globs = texts()?;
                for glob in &globs {
                    if glob.is_empty() || glob.starts_with('!') {
                        return Err(format!(
                            "files() names the files its globs match, and '{glob}' names none: write the globs of the files themselves"
                        ));
                    }
                    Glob::new(glob, false).map_err(|e| format!("files({glob:?}): {e}"))?;
                }
                Ok(Target::Files(globs))
            }
            "modulesNamed" => {
                let names = texts()?;
                if let Some(not) = names.iter().find(|name| !is_dotted(name)) {
                    return Err(format!(
                        "modulesNamed() takes module names (`app.db`), each with every module under it; '{not}' is none"
                    ));
                }
                Ok(Target::ModulesNamed(names))
            }
            "stdlib" | "thirdParty" if !args.is_empty() => Err(format!(
                "{name}() takes nothing; it was given {}",
                step["args"]
            )),
            "stdlib" => Ok(Target::Stdlib),
            "thirdParty" => Ok(Target::ThirdParty),
            _ => Err(format!("`{name}()` is none of {FACTORIES}")),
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

/// The targets of one condition, as a sentence lists them.
pub fn described(targets: &[Target]) -> String {
    let targets: Vec<String> = targets.iter().map(Target::describe).collect();
    targets.join(" or ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(name: &str, args: Value) -> Result<Target, String> {
        Target::read(&json!({ "chain": [{ "name": name, "args": args }] }))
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
                Target::read(&not_one)
                    .unwrap_err()
                    .contains("is none of files()")
            );
        }
    }
}

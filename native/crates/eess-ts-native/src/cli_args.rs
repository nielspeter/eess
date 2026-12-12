//! eess-ts's command-line functions that are pure over data (`packages/ts/src/cli/index.ts`'s
//! `parseCliArgs`, `cli/config.ts`'s `defineConfig`): the binary's command line reads its arguments
//! with `Args`, and the function cases replay eess-ts's own calls of both.
use serde_json::{Map, Value, json};

/// `parseArgs(…, { strict: true })` over eess-ts's options, and this program's `--matchers`.
#[derive(Default)]
pub struct Args {
    pub strings: std::collections::HashMap<&'static str, String>,
    pub flags: std::collections::HashSet<&'static str>,
    pub positionals: Vec<String>,
}

const STRINGS: [&str; 8] = [
    "baseline", "output", "base", "format", "config", "preset", "tsconfig", "matchers",
];
const BOOLEANS: [&str; 10] = [
    "changed",
    "markdown",
    "help",
    "version",
    "watch",
    "force",
    "dry-run",
    "no-baseline",
    "fix",
    "apply",
];

impl Args {
    /// The arguments (the command among the positionals, or after it). `Err`: what eess-ts's
    /// parser would refuse (it throws, and the CLI dies with Node's stack trace).
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let mut parsed = Args::default();
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            if arg == "--" {
                parsed.positionals.extend(rest.by_ref().cloned());
                break;
            }
            let short = match arg.as_str() {
                "-w" => Some("watch"),
                "-h" => Some("help"),
                "-v" => Some("version"),
                _ => None,
            };
            if let Some(name) = short {
                parsed.flags.insert(name);
                continue;
            }
            let Some(long) = arg.strip_prefix("--") else {
                if arg.starts_with('-') && arg != "-" {
                    return Err(format!(
                        "the option {arg} is not one this program reads as eess-ts does"
                    ));
                }
                parsed.positionals.push(arg.clone());
                continue;
            };
            let (name, inline) = match long.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (long, None),
            };
            if let Some(key) = STRINGS.iter().find(|k| **k == name) {
                let value = match inline {
                    Some(v) => v,
                    None => match rest.next() {
                        None => {
                            return Err(format!(
                                "--{name} with no value (eess-ts's parser throws)"
                            ));
                        }
                        Some(v) if v.starts_with('-') => {
                            return Err(format!(
                                "--{name} {v}: an ambiguous value (eess-ts's parser throws)"
                            ));
                        }
                        Some(v) => v.clone(),
                    },
                };
                parsed.strings.insert(key, value);
            } else if let Some(key) = BOOLEANS.iter().find(|k| **k == name) {
                if inline.is_some() {
                    return Err(format!(
                        "{arg}: a value given to a flag (eess-ts's parser throws)"
                    ));
                }
                parsed.flags.insert(key);
            } else {
                return Err(format!(
                    "the option {arg} is unknown to eess-ts (its parser throws)"
                ));
            }
        }
        Ok(parsed)
    }

    pub fn flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }
    pub fn string(&self, name: &str) -> Option<&str> {
        self.strings.get(name).map(String::as_str)
    }
}

/// This program's own option, which eess-ts's parser does not know.
const OWN: [&str; 1] = ["matchers"];

/// `parseCliArgs(args)`: what eess-ts's `parseArgs` answers, `{ values, positionals }`, every
/// boolean option with its default and `base` defaulting to `main`. `Err`: an argument eess-ts's
/// parser throws on, or one this parser does not read as it does.
pub fn parse_cli_args(args: &[String]) -> Result<Value, String> {
    let parsed = Args::parse(args)?;
    let mut values = Map::new();
    for key in STRINGS {
        if let Some(value) = parsed.string(key) {
            if OWN.contains(&key) {
                return Err(format!(
                    "--{key} is this program's option, unknown to eess-ts"
                ));
            }
            values.insert(key.to_string(), Value::String(value.to_string()));
        }
    }
    values
        .entry("base")
        .or_insert_with(|| Value::String("main".to_string()));
    for key in BOOLEANS {
        values.insert(key.to_string(), Value::Bool(parsed.flag(key)));
    }
    Ok(json!({ "values": values, "positionals": parsed.positionals }))
}

/// `defineConfig(config)`: the configuration as given (it exists for its type).
pub fn define_config(config: Value) -> Value {
    config
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parse_cli_args_gives_every_default() {
        let parsed = parse_cli_args(&args(&["check", "--changed", "--base", "develop"])).unwrap();
        assert_eq!(parsed["values"]["changed"], true);
        assert_eq!(parsed["values"]["base"], "develop");
        assert_eq!(parsed["values"]["watch"], false);
        assert_eq!(parsed["positionals"], json!(["check"]));
        assert_eq!(
            parse_cli_args(&args(&["-v"])).unwrap()["values"]["base"],
            "main"
        );
    }

    #[test]
    fn parse_cli_args_refuses_this_programs_own_option() {
        assert!(parse_cli_args(&args(&["check", "--matchers", "m.json"])).is_err());
    }
}

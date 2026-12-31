//! The words a rule's findings are said in (plan 0686, task 43): how the language that wrote the rule
//! (its host) spells the steps a message names, and how the files the rule judges open a comment. A
//! message that names a step, a waiver or what does not suppress a finding asks a rule's [`Words`],
//! where it is built, and never rewrites a text after it was said: the caller's own text (a reason, a
//! glob, the code a message quotes) is left as it was written.
//!
//! The host's spelling is its builder's: the table its emitter generated from the dialect's description
//! (`native/api/*.json`, [ADR-027] clause 2), which the host passes in a request as `host`
//! (`{"language": "python", "spelling": {<the plan's name>: <the host's>…}}`). A step the table does
//! not hold is one the host's builder does not have (`asSeverity` in Python), so no remedy offers it. A
//! request without `host` is TypeScript's, whose builder writes the plan's own names: what eess-ts's
//! users read is what the kernel said before a second host wrote rules.
//!
//! [ADR-027]: ../../../../adr/027-every-host-language-writes-every-dialect.md
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::exclusion_comments::SLASHES;
use crate::jsre::JsRegex;

/// The languages a rule is written in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    TypeScript,
    Python,
}

/// How a rule's findings name what its author writes: its host's spelling of each step, and what opens
/// a comment in the files it judges.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    language: Language,
    /// Each step's name in the plan, and the host's for it; `None`: the plan's own (TypeScript's).
    spelling: Option<Arc<BTreeMap<String, String>>>,
    /// What opens a comment in the files the rule judges: what a waiver is written after.
    comment: &'static str,
    /// What a project of the rule's dialect is read from, as the message of a source that loaded
    /// nothing names it.
    configured_by: &'static str,
    /// The preset whose own rule is spoken of, by its name in the plan: no author gives that rule an id.
    preset: Option<&'static str>,
}

/// TypeScript's words: the plan's own names, and `//`.
pub const TYPESCRIPT: Words = Words {
    language: Language::TypeScript,
    spelling: None,
    comment: SLASHES,
    configured_by: "an unreadable tsconfig",
    preset: None,
};

impl Default for Words {
    fn default() -> Self {
        TYPESCRIPT
    }
}

/// What opens a comment in Markdown: HTML's. Written `<!-- eess-exclude <id>: <why> -->`.
pub const MARKUP: &str = "<!--";

/// The comments a waiver is written in, by what opens them: a host hands a recorded suppression's
/// back as text (`"#"`), and the kernel keeps it as one of these.
pub fn comment_of(text: &str) -> Option<&'static str> {
    [SLASHES, "#", MARKUP]
        .into_iter()
        .find(|known| *known == text)
}

impl Words {
    /// The words of a request's `host`: absent, TypeScript's. `Err`: a `host` that is none, named.
    pub fn of_host(host: Option<&serde_json::Value>) -> Result<Words, String> {
        let Some(host) = host else {
            return Ok(TYPESCRIPT);
        };
        let language = match host.get("language").and_then(serde_json::Value::as_str) {
            Some("typescript") => Language::TypeScript,
            Some("python") => Language::Python,
            _ => {
                return Err(format!(
                    "a `host` whose `language` is not \"typescript\" or \"python\": {host}"
                ));
            }
        };
        let spelling = match host.get("spelling") {
            None if language == Language::TypeScript => None,
            Some(serde_json::Value::Object(table)) => {
                let mut spelling = BTreeMap::new();
                for (name, spelt) in table {
                    let Some(spelt) = spelt.as_str() else {
                        return Err(format!(
                            "a `host` whose spelling of `{name}` is not a text: {spelt}"
                        ));
                    };
                    spelling.insert(name.clone(), spelt.to_owned());
                }
                Some(Arc::new(spelling))
            }
            _ => {
                return Err(format!(
                    "a `host` with no `spelling` of its steps (an object of texts): {host}"
                ));
            }
        };
        let comment = match host.get("comment") {
            // The host's own files', until a dialect says what the files it judges open one with.
            None => match language {
                Language::TypeScript => SLASHES,
                Language::Python => "#",
            },
            Some(said) => said.as_str().and_then(comment_of).ok_or_else(|| {
                format!("a `host` whose `comment` opens no comment a waiver is read in: {said}")
            })?,
        };
        Ok(Words {
            language,
            spelling,
            comment,
            configured_by: match language {
                Language::TypeScript => TYPESCRIPT.configured_by,
                // Until a dialect says what its own is read from: no source of Python's is a tsconfig's.
                Language::Python => "roots that hold no file",
            },
            preset: None,
        })
    }

    /// These words, of files whose comments open with `introducer` (Python's `#`).
    #[must_use]
    pub fn commenting(self, introducer: &'static str) -> Words {
        Words {
            comment: introducer,
            ..self
        }
    }

    /// These words, of a dialect whose project is read from what `configured_by` names, as the message
    /// of a source that loaded nothing says it.
    #[must_use]
    pub fn configured_by(self, configured_by: &'static str) -> Words {
        Words {
            configured_by,
            ..self
        }
    }

    /// These words, of a rule with no id that is the preset `name`'s own.
    #[must_use]
    pub fn of_preset(self, name: &'static str) -> Words {
        Words {
            preset: Some(name),
            ..self
        }
    }

    /// What to do about an exclusion comment meant for a rule with no id: to give it one, or, for a
    /// preset's rule, which its author can give none, to clear what it finds.
    pub fn without_id(&self) -> String {
        match self.preset {
            Some(preset) => format!(
                "clear what it finds: it is a rule of {}(), which no comment excludes",
                self.step(preset)
            ),
            None => format!(
                "give the rule an id with .{}",
                self.with_option("rule", "id", "<your-id>")
            ),
        }
    }

    pub fn language(&self) -> Language {
        self.language
    }

    /// What opens a comment in the files the rule judges.
    pub fn comment(&self) -> &'static str {
        self.comment
    }

    /// What the dialect's project is read from, as a source that loaded nothing names it.
    pub fn configuration(&self) -> &'static str {
        self.configured_by
    }

    /// The step `name` (as the plan writes it) as the host writes it.
    pub fn step<'n>(&'n self, name: &'n str) -> &'n str {
        self.spelling
            .as_ref()
            .and_then(|table| table.get(name))
            .map_or(name, String::as_str)
    }

    /// Whether the host's builder has the step `name`.
    pub fn has(&self, name: &str) -> bool {
        self.spelling
            .as_ref()
            .is_none_or(|table| table.contains_key(name))
    }

    /// `text` as the host writes a string: `'text'` in TypeScript, `"text"` in Python.
    pub fn text(&self, text: &str) -> String {
        match self.language {
            Language::TypeScript => format!("'{text}'"),
            Language::Python => {
                serde_json::to_string(text).unwrap_or_else(|_| format!("\"{text}\""))
            }
        }
    }

    /// A pattern of a rule as the host writes one: `/\d$/i`, `pattern(r"\d$", "i")`, raw where it holds a `\` and can be.
    pub fn pattern(&self, source: &str, flags: &str) -> String {
        if self.language == Language::TypeScript {
            return JsRegex::display(source, flags);
        }
        // A raw text holds a backslash as it is, and neither the quote that would end it nor a backslash before that one.
        let raw =
            source.contains('\\') && !source.ends_with('\\') && !source.contains(['"', '\n', '\r']);
        let source = if raw {
            format!("r\"{source}\"")
        } else {
            self.text(source)
        };
        if flags.is_empty() {
            format!("pattern({source})")
        } else {
            format!("pattern({source}, {})", self.text(flags))
        }
    }

    /// The step `name` called with the texts `args`: `expectMissing('openai')`, `expect_missing("openai")`.
    pub fn called(&self, name: &str, args: &[&str]) -> String {
        let args: Vec<String> = args.iter().map(|arg| self.text(arg)).collect();
        format!("{}({})", self.step(name), args.join(", "))
    }

    /// The step `name` called with the text `arg` and the option `key`, one text or a list of them:
    /// `expectMissing('a', { not: 'b' })`, `expect_missing("a", not_=["b", "c"])`.
    pub fn called_with_option(&self, name: &str, arg: &str, key: &str, values: &[&str]) -> String {
        let texts: Vec<String> = values.iter().map(|value| self.text(value)).collect();
        let value = match texts.as_slice() {
            [one] => one.clone(),
            texts => format!("[{}]", texts.join(", ")),
        };
        let option = self.option(key, &value);
        let option = match self.language {
            Language::TypeScript => format!("{{ {option} }}"),
            Language::Python => option,
        };
        format!("{}({}, {option})", self.step(name), self.text(arg))
    }

    /// The step `name` given the option `key` the text `value`: `rule({ id: '<your-id>' })`,
    /// `rule(id="<your-id>")`.
    pub fn with_option(&self, name: &str, key: &str, value: &str) -> String {
        let value = self.text(value);
        match self.language {
            Language::TypeScript => format!("{}({{ {key}: {value} }})", self.step(name)),
            Language::Python => format!("{}({}={value})", self.step(name), self.step(key)),
        }
    }

    /// The step `name` given the option `key` the list of the texts `values`:
    /// `project({ ignore: ['a.py'] })`, `project(ignore=["a.py"])`.
    pub fn with_list(&self, name: &str, key: &str, values: &[&str]) -> String {
        let values: Vec<String> = values.iter().map(|value| self.text(value)).collect();
        let values = values.join(", ");
        match self.language {
            Language::TypeScript => format!("{}({{ {key}: [{values}] }})", self.step(name)),
            Language::Python => format!("{}({}=[{values}])", self.step(name), self.step(key)),
        }
    }

    /// The option `key` of the step `name`, its value left out: `project({ ignore })`,
    /// `project(ignore=…)`.
    pub fn option_of(&self, name: &str, key: &str) -> String {
        match self.language {
            Language::TypeScript => format!("{}({{ {key} }})", self.step(name)),
            Language::Python => format!("{}({}=…)", self.step(name), self.step(key)),
        }
    }

    /// The option `key` as it is written with the value `value`, itself as the host writes it:
    /// `label: 'Status'`, `label="Status"`.
    pub fn option(&self, key: &str, value: &str) -> String {
        match self.language {
            Language::TypeScript => format!("{key}: {value}"),
            Language::Python => format!("{}={value}", self.step(key)),
        }
    }

    /// What says yes: `true`, `True`.
    pub fn yes(&self) -> &'static str {
        match self.language {
            Language::TypeScript => "true",
            Language::Python => "True",
        }
    }

    /// An object of the fields `fields`, each with its text, or `None` where the value is the
    /// author's: `{ outcome: 'invalid', message }`, `{"outcome": "invalid", "message": …}`.
    pub fn record(&self, fields: &[(&str, Option<&str>)]) -> String {
        let fields: Vec<String> = fields
            .iter()
            .map(|(key, value)| match (self.language, value) {
                (Language::TypeScript, None) => (*key).to_owned(),
                (Language::TypeScript, Some(value)) => format!("{key}: {}", self.text(value)),
                (Language::Python, value) => format!(
                    "{}: {}",
                    self.text(self.step(key)),
                    value.map_or("…".to_owned(), |value| self.text(value))
                ),
            })
            .collect();
        match self.language {
            Language::TypeScript => format!("{{ {} }}", fields.join(", ")),
            Language::Python => format!("{{{}}}", fields.join(", ")),
        }
    }

    /// A table of one entry, whose key is no name: `{ '-': 'open' }`, `{"-": "open"}`.
    pub fn entry(&self, key: &str, value: &str) -> String {
        let entry = format!("{}: {}", self.text(key), self.text(value));
        match self.language {
            Language::TypeScript => format!("{{ {entry} }}"),
            Language::Python => format!("{{{entry}}}"),
        }
    }

    /// What opens a waiver in a file of the rule: `# eess-exclude`.
    pub fn waiver(&self) -> String {
        format!("{} eess-exclude", self.comment)
    }

    /// The doors that judge several rules as one run, where a waiver that one rule of an id spends is in use for
    /// every rule of that id (ADR-028): what a rule checked alone is told to use where its id is shared.
    pub fn together(&self) -> &'static str {
        match self.language {
            Language::Python => "one rule file under `eess check`",
            Language::TypeScript => "`checkAll()`, one rule file under a command, a preset",
        }
    }

    /// What every finding nothing suppresses says of that: TypeScript's [`crate::violation::UNSUPPRESSABLE`], each way that
    /// does not, and how the rule is removed there. A Python author is told that none does, and no more (the adopter's review of
    /// plan 0686's task 43): the ways are as many letters as the advice before them, on every cause, and the last tells an agent
    /// that deleting the rule works.
    pub fn unsuppressable(&self) -> String {
        if self.language == Language::Python {
            return "No waiver applies to this.".to_owned();
        }
        let mut ways = vec![".warn()".to_owned()];
        if self.has("asSeverity") {
            ways.push(format!(".{}", self.called("asSeverity", &["warn"])));
        }
        if self.has("excluding") {
            ways.push(format!(".{}()", self.step("excluding")));
        }
        ways.push(format!("a `{}` comment", self.waiver()));
        ways.push("a baseline".to_owned());
        format!(
            "This finding cannot be suppressed: not by {}, or diff-aware mode. A preset's overrides: {{ id: {} }} does remove it, by deleting the rule entirely — that is not a suppression, it is a permanent decision that never expires.",
            ways.join(", "),
            self.text("off")
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::violation::UNSUPPRESSABLE;
    use serde_json::json;

    /// A pattern as each host writes one, which an author finds in the rule file by it.
    #[test]
    fn a_pattern_is_written_as_the_host_writes_one() {
        let host = json!({ "language": "python", "spelling": {} });
        let python = Words::of_host(Some(&host)).unwrap();
        for (source, flags, written) in [
            (r"_pb2\.py$", "i", r#"pattern(r"_pb2\.py$", "i")"#),
            ("^app", "", r#"pattern("^app")"#),
            (r#"\.call\(""#, "", r#"pattern("\\.call\\(\"")"#),
            ("a\\", "", r#"pattern("a\\")"#),
        ] {
            assert_eq!(python.pattern(source, flags), written);
        }
        assert_eq!(TYPESCRIPT.pattern("a", "i"), "/a/i");
    }

    fn python() -> Words {
        Words::of_host(Some(&json!({
            "language": "python",
            "spelling": {
                "expectMissing": "expect_missing",
                "excluding": "excluding",
                "rule": "rule",
                "id": "id",
                "doNotResideIn": "do_not_reside_in",
            }
        })))
        .unwrap()
        .commenting("#")
    }

    /// TypeScript's words are what the kernel said before a second host wrote rules, the sentence on
    /// what does not suppress a finding among them, composed as every host's is.
    #[test]
    fn typescripts_words_are_the_plans_own() {
        let typescript = Words::of_host(None).unwrap();
        assert_eq!(typescript, TYPESCRIPT);
        assert_eq!(typescript.step("expectMissing"), "expectMissing");
        assert!(typescript.has("asSeverity"));
        assert_eq!(
            typescript.called("expectMissing", &["openai"]),
            "expectMissing('openai')"
        );
        assert_eq!(
            typescript.with_option("rule", "id", "<your-id>"),
            "rule({ id: '<your-id>' })"
        );
        assert_eq!(
            typescript.option_of("project", "ignore"),
            "project({ ignore })"
        );
        assert_eq!(
            typescript.with_list("project", "ignore", &["a", "b"]),
            "project({ ignore: ['a', 'b'] })"
        );
        assert_eq!(typescript.pattern("Repo$", "i"), "/Repo$/i");
        assert_eq!(typescript.option("label", "'Status'"), "label: 'Status'");
        assert_eq!(typescript.yes(), "true");
        assert_eq!(
            typescript.record(&[("outcome", Some("invalid")), ("perBlockMs", None)]),
            "{ outcome: 'invalid', perBlockMs }"
        );
        assert_eq!(typescript.entry("b", "open"), "{ 'b': 'open' }");
        assert_eq!(typescript.unsuppressable(), UNSUPPRESSABLE);
        // A TypeScript host whose table lacks a step offers no remedy by it.
        let named =
            Words::of_host(Some(&json!({ "language": "typescript", "spelling": {} }))).unwrap();
        assert!(!named.has("asSeverity"));
        assert!(!named.unsuppressable().contains("asSeverity"));
    }

    /// A Python rule's words are its builder's: its spelling, its strings, its keyword options, its
    /// comments.
    #[test]
    fn pythons_words_are_its_builders() {
        let python = python();
        assert_eq!(python.language(), Language::Python);
        assert_eq!(python.step("doNotResideIn"), "do_not_reside_in");
        assert_eq!(python.step("notInTheTable"), "notInTheTable");
        assert!(!python.has("asSeverity"));
        assert_eq!(
            python.called("expectMissing", &["openai", "a\"b"]),
            "expect_missing(\"openai\", \"a\\\"b\")"
        );
        assert_eq!(
            python.with_option("rule", "id", "<your-id>"),
            "rule(id=\"<your-id>\")"
        );
        assert_eq!(python.waiver(), "# eess-exclude");
        assert_eq!(python.option_of("rule", "id"), "rule(id=…)");
        assert_eq!(python.with_list("rule", "id", &["a"]), "rule(id=[\"a\"])");
        assert_eq!(python.pattern("Repo$", "i"), r#"pattern("Repo$", "i")"#);
        assert_eq!(python.pattern(r"\d$", ""), r#"pattern(r"\d$")"#);
        // Where a raw text cannot hold it.
        assert_eq!(python.pattern(r#"\d""#, ""), r#"pattern("\\d\"")"#);
        assert_eq!(python.pattern(r"\\", ""), r#"pattern("\\\\")"#);
        assert_eq!(python.pattern("\\d\n", ""), r#"pattern("\\d\n")"#);
        assert_eq!(python.unsuppressable(), "No waiver applies to this.");
        assert_eq!(
            python.option("doNotResideIn", "\"a\""),
            "do_not_reside_in=\"a\""
        );
        assert_eq!(python.yes(), "True");
        assert_eq!(
            python.record(&[("outcome", Some("invalid")), ("doNotResideIn", None)]),
            "{\"outcome\": \"invalid\", \"do_not_reside_in\": …}"
        );
        assert_eq!(python.entry("-", "open"), "{\"-\": \"open\"}");
        assert_eq!(
            python.without_id(),
            "give the rule an id with .rule(id=\"<your-id>\")"
        );
        assert_eq!(
            python.clone().of_preset("doNotResideIn").without_id(),
            "clear what it finds: it is a rule of do_not_reside_in(), which no comment excludes"
        );
        assert_eq!(python.configured_by("x").configuration(), "x");
    }

    /// A `host` that is none is refused by name.
    #[test]
    fn a_host_that_is_none_is_refused_by_name() {
        let refused = |host: serde_json::Value| Words::of_host(Some(&host)).unwrap_err();
        assert!(refused(json!({ "language": "go" })).contains("`language`"));
        assert!(refused(json!({ "language": "python" })).contains("no `spelling`"));
        assert!(
            refused(json!({ "language": "python", "spelling": { "a": 1 } }))
                .contains("spelling of `a`")
        );
        for comment in [json!("%"), json!(1)] {
            let host = json!({ "language": "python", "spelling": {}, "comment": comment });
            assert!(refused(host).contains("whose `comment` opens no comment"));
        }
    }

    /// A dialect whose files are not its host's says what opens a comment in them: Markdown's is HTML's.
    #[test]
    fn a_host_says_what_opens_a_comment_in_the_files_it_judges() {
        let host = json!({ "language": "python", "spelling": {}, "comment": "<!--" });
        let markdown = Words::of_host(Some(&host)).unwrap();
        assert_eq!(markdown.waiver(), "<!-- eess-exclude");
        assert_eq!(comment_of(markdown.comment()), Some(MARKUP));
    }
}

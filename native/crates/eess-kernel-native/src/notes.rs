//! What a run's verdict rests on (plan 0686, task 42): said beside the verdict, and never a finding, for
//! nothing it says is wrong with the code (a folder the walk left out, the environment the rules were
//! judged in), or nothing a rule could be failed for (a declaration the project's configuration
//! contradicts). A dialect says them of a rule, its host hands them on with the run request (`notes`), and
//! the kernel says each once, in each format a run writes: on the terminal a line after the summary; in
//! JSON the document's `notes`; on GitHub a line of the log, and an annotation where the note warns, for a
//! step shows no more than ten. What the rules of a run say of one kind it says in one line ([`Told`]).
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

use crate::missing::Declares;
use crate::report::OutputFormat;
use crate::session::Session;

/// How many of what it lists a note names, the rest counted: a note is read beside every run.
const NAMED: usize = 8;

/// What the line of the texts that rules declare missing begins with.
const DECLARE_MISSING: &str = "the rules declare missing: ";

/// One of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    /// Whether what it says may be wrong, and is somebody's to look at.
    pub warns: bool,
    /// The project it is about, where its text does not name it: said where a run's notes are of more than one.
    pub project: Option<String>,
    pub told: Told,
}

/// How what several rules of a run say is told.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum Told {
    /// Each text once.
    #[default]
    Once,
    /// In one line: the text, and after it what each rule lists.
    Together(Vec<String>),
    /// Of the rule that looked at least alone, the text what it looked at; a report for a program holds each ([`rules`]).
    Least(Looked),
    /// In one line: the text, and after it what each rule declares missing; a report for a program holds each ([`rules`]).
    Declares(Vec<Declares>),
}

/// How much of what it could have looked at a rule did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Looked {
    /// The rule in words, and its id.
    pub rule: String,
    pub id: Option<String>,
    pub examined: u64,
    /// How many there are of what it is about.
    pub of: u64,
    /// What the rule declares missing, and how often a condition of it let something by on each: a pass that rests on a
    /// declaration is told from a plain pass by this (ADR-014). Empty for a rule that declares nothing, and then left out.
    pub declared_missing: BTreeMap<String, u64>,
}

impl Looked {
    /// Whether it looked at a smaller part than `other`.
    fn is_less(&self, other: &Looked) -> bool {
        u128::from(self.examined) * u128::from(other.of)
            < u128::from(other.examined) * u128::from(self.of)
    }

    fn named(&self) -> &str {
        self.id.as_deref().unwrap_or(&self.rule)
    }
}

impl Declares {
    /// The rule and what it declares, as a line of several rules' has them.
    fn listed(&self) -> String {
        let each = self.missing.iter().map(|text| format!("`{text}`"));
        let texts: Vec<String> = each.collect();
        let rule = self.rule_id.as_deref().unwrap_or(&self.rule);
        format!("{} (`{rule}`)", listed(&texts, ", "))
    }

    /// The rule's entry of a run, as [`looked_entry`] has one: nothing was let by on a target that nothing meets.
    fn entry(&self) -> Value {
        let missing = self.missing.iter().map(|text| (text.clone(), json!(0)));
        json!({
            "rule": self.rule,
            "ruleId": self.rule_id,
            "examined": self.examined,
            "declaredMissing": missing.collect::<Map<String, Value>>(),
        })
    }
}

/// `items` as a note lists them, the first of them and then how many more.
pub fn listed(items: &[String], between: &str) -> String {
    let first = items.iter().take(NAMED).map(String::as_str);
    let more = items.len().saturating_sub(NAMED);
    let more = (more > 0).then(|| format!("and {more} more"));
    first
        .chain(more.as_deref())
        .collect::<Vec<_>>()
        .join(between)
}

impl Note {
    /// A note that warns of nothing.
    pub fn says(text: String) -> Note {
        Note {
            text,
            warns: false,
            project: None,
            told: Told::Once,
        }
    }

    /// What a rule declares missing (`.expectMissing()`, plan 1248), as a receipt carries it.
    pub fn declares(declares: Declares) -> Note {
        Note {
            told: Told::Declares(vec![declares]),
            ..Note::says(DECLARE_MISSING.into())
        }
    }

    /// The same line, of a dialect that says beside it how much the rule looked at ([`Told::Least`]): that has the rule's entry.
    pub fn together(declares: &Declares) -> Note {
        Note {
            told: Told::Together(vec![declares.listed()]),
            ..Note::says(DECLARE_MISSING.into())
        }
    }

    /// A note as a host hands it on, as [`Note::for_host`] gave it. `Err`: one that is none, named.
    pub fn of_host(value: &Value) -> Result<Note, String> {
        let read = || -> Option<Note> {
            let text = |value: &Value| value.as_str().map(str::to_owned);
            let said = text(value.get("text")?)?;
            let warns = value.get("warns")?.as_bool()?;
            let project = value.get("project").map(text);
            let (said, told) = match (value.get("listed"), value.get("looked")) {
                (Some(listed), None) => {
                    let items = listed.get("items")?.as_array()?.iter().map(text);
                    (
                        text(listed.get("begins")?)?,
                        Told::Together(items.collect::<Option<_>>()?),
                    )
                }
                (None, Some(looked)) => {
                    let id = looked.get("ruleId").map(text);
                    let looked_at = Looked {
                        rule: text(looked.get("rule")?)?,
                        id: id.map_or(Some(None), |id| id.map(Some))?,
                        examined: looked.get("examined")?.as_u64()?,
                        of: looked.get("of")?.as_u64()?,
                        declared_missing: match looked.get("declaredMissing") {
                            None => BTreeMap::new(),
                            Some(counts) => {
                                let counts = counts.as_object()?.iter();
                                let counts = counts
                                    .map(|(name, count)| Some((name.clone(), count.as_u64()?)));
                                counts.collect::<Option<_>>()?
                            }
                        },
                    };
                    (text(looked.get("at")?)?, Told::Least(looked_at))
                }
                (None, None) => (said, Told::Once),
                (Some(_), Some(_)) => return None,
            };
            Some(Note {
                text: said,
                warns,
                project: project.map_or(Some(None), |project| project.map(Some))?,
                told,
            })
        };
        read().ok_or_else(|| format!("a note that is not {{\"text\", \"warns\"}}: {value}"))
    }

    /// A note as a dialect's answer gives it to its host: what it says of this rule, and what a run makes one line of several of.
    pub fn for_host(&self) -> Value {
        let mut note = json!({ "text": self.alone(), "warns": self.warns });
        if let Some(project) = &self.project {
            note["project"] = json!(project);
        }
        match &self.told {
            Told::Once | Told::Declares(_) => {}
            Told::Together(items) => {
                note["listed"] = json!({ "begins": self.text, "items": items });
            }
            Told::Least(looked) => {
                let mut entry = looked_entry(looked);
                entry.insert("at".into(), json!(self.text));
                if looked.id.is_none() {
                    entry.remove("ruleId");
                }
                note["looked"] = Value::Object(entry);
            }
        }
        note
    }

    /// What it says where it is the only one of its kind.
    fn alone(&self) -> String {
        match &self.told {
            Told::Once => self.text.clone(),
            Told::Together(items) => format!("{}{}", self.text, listed(items, "; ")),
            Told::Declares(rules) => {
                let rules: Vec<String> = rules.iter().map(Declares::listed).collect();
                format!("{}{}", self.text, listed(&rules, "; "))
            }
            Told::Least(looked) => format!("`{}` looked at {}", looked.named(), self.text),
        }
    }

    /// Takes in what `other` lists, where the two are one line; whether they are.
    fn takes_in(&mut self, other: &Note) -> bool {
        let alike =
            self.text == other.text && self.warns == other.warns && self.project == other.project;
        match (&mut self.told, &other.told) {
            (Told::Together(items), Told::Together(more)) if alike => {
                for item in more {
                    if !items.contains(item) {
                        items.push(item.clone());
                    }
                }
                true
            }
            (Told::Declares(rules), Told::Declares(more)) if alike => {
                rules.extend(more.iter().cloned());
                true
            }
            // Each rule's is its own, though two are alike.
            (Told::Once, Told::Once) => alike,
            _ => false,
        }
    }
}

fn looked_entry(looked: &Looked) -> Map<String, Value> {
    let mut entry = Map::new();
    entry.insert("rule".into(), json!(looked.rule));
    entry.insert("ruleId".into(), json!(looked.id));
    entry.insert("examined".into(), json!(looked.examined));
    entry.insert("of".into(), json!(looked.of));
    if !looked.declared_missing.is_empty() {
        entry.insert("declaredMissing".into(), json!(looked.declared_missing));
    }
    entry
}

/// How much each rule of `notes` looked at, for a program to read: `{"rule", "ruleId", "examined", "of"}`, and `declaredMissing`
/// where a condition of it let something by on a declaration of the rule's.
pub(crate) fn rules(notes: &[Note]) -> Vec<Value> {
    notes
        .iter()
        .flat_map(|note| match &note.told {
            Told::Least(looked) => vec![Value::Object(looked_entry(looked))],
            Told::Declares(rules) => rules.iter().map(Declares::entry).collect(),
            Told::Once | Told::Together(_) => Vec::new(),
        })
        .collect()
}

/// What `notes` say at a run's end, each with whether it warns: of the rules that looked at anything the one that looked at
/// least, for one that looked at nothing is a finding, or is declared to; and of several projects' each with the project's.
pub(crate) fn said(notes: &[Note]) -> Vec<(String, bool)> {
    let looked = notes.iter().filter_map(|note| match &note.told {
        Told::Least(looked) if looked.examined > 0 => Some((note, looked)),
        _ => None,
    });
    let looked: Vec<(&Note, &Looked)> = looked.collect();
    let least = (looked.iter().copied())
        .reduce(|least, one| if one.1.is_less(least.1) { one } else { least });
    let mut least = least.map(|(note, at)| {
        if looked.len() == 1 {
            note.alone()
        } else {
            format!(
                "the rule that looked at least: `{}`, {}",
                at.named(),
                note.text
            )
        }
    });
    let mut projects = notes.iter().filter_map(|note| note.project.as_ref());
    let one = projects.next();
    let several = projects.any(|project| Some(project) != one);
    let mut out = Vec::new();
    for note in notes {
        let text = match &note.told {
            // Where the first of them stands, so the lines of a run have one order whichever it is.
            Told::Least(_) => match least.take() {
                Some(text) => text,
                None => continue,
            },
            Told::Once | Told::Together(_) | Told::Declares(_) => note.alone(),
        };
        let of = note.project.as_ref().filter(|_| several);
        let text = of.map_or(text.clone(), |project| format!("`{project}`: {text}"));
        out.push((text, note.warns));
    }
    out
}

/// What GitHub shows of a note: the annotation of one that warns, and of any other a line of the log. Neither begins a line
/// of its own, which a path of the project's could make a command of.
fn for_github((text, warns): &(String, bool)) -> String {
    if *warns {
        let text = text
            .replace('%', "%25")
            .replace('\r', "%0D")
            .replace('\n', "%0A");
        format!("::warning title=eess::{text}\n")
    } else {
        format!("  {}\n", text.replace(['\r', '\n'], " "))
    }
}

impl Session {
    /// Keeps `note` to be said at the run's end, once however many rules rest on it.
    pub fn note(&mut self, note: Note) {
        let kept = self.notes_mut();
        if !kept.iter_mut().any(|one| one.takes_in(&note)) {
            kept.push(note);
        }
    }

    /// Says what the verdict rests on, in a format whose report did not hold it: JSON's did.
    pub fn say_notes(&mut self, format: OutputFormat) {
        let said = said(self.notes());
        match format {
            OutputFormat::Json => {}
            OutputFormat::Terminal => said
                .iter()
                .for_each(|(text, _)| self.write_stderr(&format!("  {text}\n"))),
            OutputFormat::Github => said
                .iter()
                .for_each(|note| self.write_stdout(&for_github(note))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noted(notes: Vec<Note>) -> Session {
        let mut session = Session::new("/p");
        notes.into_iter().for_each(|note| session.note(note));
        session
    }

    fn warning(text: &str) -> Note {
        Note {
            warns: true,
            ..Note::says(text.to_owned())
        }
    }

    fn three() -> Session {
        noted(vec![
            Note::says("read 3 files under `a\n::error::b`".to_owned()),
            warning("100% a,\nb"),
            Note::says("read 3 files under `a\n::error::b`".to_owned()),
        ])
    }

    /// The rule `id` that looked at `examined` of `of`.
    fn looked(id: &str, examined: u64, of: u64) -> Note {
        Note {
            told: Told::Least(Looked {
                rule: format!("the rule {id}"),
                id: Some(id.to_owned()),
                examined,
                of,
                declared_missing: BTreeMap::new(),
            }),
            ..Note::says(format!("{examined} of the {of} files"))
        }
    }

    fn texts(notes: Vec<Note>) -> Vec<String> {
        let session = noted(notes);
        said(session.notes()).into_iter().map(|(t, _)| t).collect()
    }

    #[test]
    fn a_note_is_said_once_in_each_format() {
        let mut session = three();
        session.say_notes(OutputFormat::Terminal);
        assert_eq!(
            session.stderr,
            "  read 3 files under `a\n::error::b`\n  100% a,\nb\n"
        );
        assert_eq!(session.stdout, "");
        // An annotation where it warns, and no line that GitHub would take for a command of its own.
        let mut session = three();
        session.say_notes(OutputFormat::Github);
        assert_eq!(
            session.stdout,
            "  read 3 files under `a ::error::b`\n::warning title=eess::100%25 a,%0Ab\n"
        );
        // A JSON document holds them itself.
        let mut session = three();
        session.say_notes(OutputFormat::Json);
        assert_eq!((session.stdout, session.stderr), Default::default());
    }

    #[test]
    fn what_rules_declare_missing_is_one_line_and_an_entry_for_each_rule() {
        let declares = |id: Option<&str>, missing: &[&str]| {
            Note::declares(Declares {
                rule: "modules should not import".into(),
                rule_id: id.map(str::to_owned),
                examined: 3,
                missing: missing.iter().map(|&text| text.to_owned()).collect(),
            })
        };
        let notes = vec![
            declares(Some("no/v1"), &["src/v1/**", "src/v0/**"]),
            Note::says("read 3 files".into()),
            declares(None, &["src/old/**"]),
        ];
        let session = noted(notes);
        assert_eq!(
            said(session.notes()),
            [
                (
                    "the rules declare missing: `src/v1/**`, `src/v0/**` (`no/v1`); `src/old/**` (`modules should not import`)"
                        .to_owned(),
                    false
                ),
                ("read 3 files".to_owned(), false)
            ]
        );
        assert_eq!(
            json!(rules(session.notes())),
            json!([
                { "rule": "modules should not import", "ruleId": "no/v1", "examined": 3, "declaredMissing": { "src/v1/**": 0, "src/v0/**": 0 } },
                { "rule": "modules should not import", "ruleId": null, "examined": 3, "declaredMissing": { "src/old/**": 0 } }
            ])
        );
    }

    #[test]
    fn what_several_rules_list_is_one_line_and_bounded() {
        let lists = |items: &[&str]| Note {
            told: Told::Together(items.iter().map(|&item| item.to_owned()).collect()),
            ..Note::says("not checked: ".to_owned())
        };
        assert_eq!(
            texts(vec![
                looked("all", 2, 2),
                lists(&["a", "b"]),
                looked("one", 1, 2),
                lists(&["b", "c"])
            ]),
            [
                "the rule that looked at least: `one`, 1 of the 2 files",
                "not checked: a; b; c"
            ]
        );
        assert_eq!(
            texts(vec![
                lists(&["1", "2", "3", "4", "5"]),
                lists(&["6", "7", "8", "9"])
            ]),
            ["not checked: 1; 2; 3; 4; 5; 6; 7; 8; and 1 more"]
        );
    }

    /// The least of them by its part, whatever each is about; one that looked at nothing is a finding, or declares it.
    #[test]
    fn the_rule_that_looked_at_least_is_named() {
        assert_eq!(
            texts(vec![
                looked("empty", 0, 9),
                looked("all", 4, 4),
                looked("few", 10, 489),
                looked("as few", 20, 978),
            ]),
            ["the rule that looked at least: `few`, 10 of the 489 files"]
        );
        assert_eq!(
            texts(vec![looked("empty", 0, 9), looked("all", 4, 4)]),
            ["`all` looked at 4 of the 4 files"]
        );
        assert!(texts(vec![looked("empty", 0, 9)]).is_empty());
        // A program reads each, two alike as well.
        let session = noted(vec![
            looked("empty", 0, 9),
            looked("a", 1, 2),
            looked("a", 1, 2),
        ]);
        assert_eq!(
            rules(session.notes())[..2],
            [
                json!({ "rule": "the rule empty", "ruleId": "empty", "examined": 0, "of": 9 }),
                json!({ "rule": "the rule a", "ruleId": "a", "examined": 1, "of": 2 }),
            ]
        );
        assert_eq!(rules(session.notes()).len(), 3);
    }

    #[test]
    fn a_note_names_its_project_where_a_run_is_of_two() {
        let of = |project: &str, text: &str| Note {
            project: Some(project.to_owned()),
            ..Note::says(text.to_owned())
        };
        let read = Note::says("read 2 files under `/b`".to_owned());
        assert_eq!(texts(vec![of("/a", "3 found"), read.clone()])[0], "3 found");
        assert_eq!(
            texts(vec![of("/a", "3 found"), read, of("/b", "3 found")]),
            ["`/a`: 3 found", "read 2 files under `/b`", "`/b`: 3 found"]
        );
    }

    #[test]
    fn a_note_is_handed_on_whole() {
        let list = Note {
            told: Told::Together(vec!["a".to_owned(), "b".to_owned()]),
            project: Some("/a".to_owned()),
            ..warning("not checked: ")
        };
        assert_eq!(list.for_host()["text"], "not checked: a; b");
        let of_no_id = Note {
            told: Told::Least(Looked {
                rule: "calls".to_owned(),
                id: None,
                examined: 1,
                of: 2,
                declared_missing: BTreeMap::new(),
            }),
            ..Note::says("1 of the 2 calls".to_owned())
        };
        assert_eq!(
            of_no_id.for_host()["text"],
            "`calls` looked at 1 of the 2 calls"
        );
        for note in [warning("a"), list, looked("one", 1, 2), of_no_id] {
            assert_eq!(Note::of_host(&note.for_host()), Ok(note));
        }
    }

    #[test]
    fn a_note_that_is_none_is_named() {
        let looked = json!({ "rule": "a", "examined": 1, "of": 2, "at": "b" });
        let without = |key: &str| {
            let mut looked = looked.clone();
            looked.as_object_mut().unwrap().remove(key);
            json!({ "text": "a", "warns": false, "looked": looked })
        };
        for none in [
            json!("a"),
            json!({ "text": "a" }),
            json!({ "warns": false }),
            json!({ "text": "a", "warns": false, "project": 1 }),
            json!({ "text": "a", "warns": false, "listed": { "begins": "a", "items": [1] } }),
            json!({ "text": "a", "warns": false, "listed": { "begins": "a", "items": [] }, "looked": looked }),
            without("rule"),
            without("examined"),
            without("of"),
            without("at"),
        ] {
            assert!(
                Note::of_host(&none).is_err_and(|said| said.contains(&none.to_string())),
                "{none}"
            );
        }
    }
}

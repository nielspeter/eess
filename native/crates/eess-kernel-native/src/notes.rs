//! What a run's verdict rests on (plan 0686, task 42): said beside the verdict, and never a finding, for
//! nothing it says is wrong with the code (a folder the walk left out, the environment the rules were
//! judged in), or nothing a rule could be failed for (a declaration the project's configuration
//! contradicts). A dialect says them of a rule, its host hands them on with the run request (`notes`), and
//! the kernel says each once, in each format a run writes: on the terminal a line after the summary; in
//! JSON the document's `notes`; on GitHub an annotation, a warning where the note warns.
use serde_json::{Value, json};

use crate::report::OutputFormat;
use crate::session::Session;

/// One of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    /// Whether what it says may be wrong, and is somebody's to look at.
    pub warns: bool,
}

impl Note {
    /// A note as a host hands it on, `{"text", "warns"}`. `Err`: one that is none, named.
    pub fn of_host(value: &Value) -> Result<Note, String> {
        let text = value.get("text").and_then(Value::as_str);
        let warns = value.get("warns").and_then(Value::as_bool);
        text.zip(warns)
            .map(|(text, warns)| Note {
                text: text.to_owned(),
                warns,
            })
            .ok_or_else(|| format!("a note that is not {{\"text\", \"warns\"}}: {value}"))
    }

    /// A note as a dialect's answer gives it to its host.
    pub fn for_host(&self) -> Value {
        json!({ "text": self.text, "warns": self.warns })
    }

    /// The annotation GitHub shows in the workflow's log and summary.
    fn annotation(&self) -> String {
        let level = if self.warns { "warning" } else { "notice" };
        let text = self
            .text
            .replace('%', "%25")
            .replace('\r', "%0D")
            .replace('\n', "%0A");
        format!("::{level} title=eess::{text}\n")
    }
}

impl Session {
    /// Keeps `note` to be said at the run's end, once however many rules rest on it.
    pub fn note(&mut self, note: Note) {
        if !self.notes().contains(&note) {
            self.keep_note(note);
        }
    }

    /// Says what the verdict rests on, in a format whose report did not hold it: JSON's did.
    pub fn say_notes(&mut self, format: OutputFormat) {
        let said: Vec<String> = match format {
            OutputFormat::Json => return,
            OutputFormat::Terminal => {
                let line = |note: &Note| format!("  {}\n", note.text);
                self.notes().iter().map(line).collect()
            }
            OutputFormat::Github => self.notes().iter().map(Note::annotation).collect(),
        };
        for text in said {
            match format {
                OutputFormat::Github => self.write_stdout(&text),
                OutputFormat::Terminal | OutputFormat::Json => self.write_stderr(&text),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noted() -> Session {
        let mut session = Session::new("/p");
        for (text, warns) in [
            ("read 3 files", false),
            ("100% a,\nb", true),
            ("read 3 files", false),
        ] {
            session.note(Note {
                text: text.to_owned(),
                warns,
            });
        }
        session
    }

    #[test]
    fn a_note_is_said_once_in_each_format() {
        let mut session = noted();
        session.say_notes(OutputFormat::Terminal);
        assert_eq!(session.stderr, "  read 3 files\n  100% a,\nb\n");
        assert_eq!(session.stdout, "");
        let mut session = noted();
        session.say_notes(OutputFormat::Github);
        assert_eq!(
            session.stdout,
            "::notice title=eess::read 3 files\n::warning title=eess::100%25 a,%0Ab\n"
        );
        // A JSON document holds them itself.
        let mut session = noted();
        session.say_notes(OutputFormat::Json);
        assert_eq!((session.stdout, session.stderr), Default::default());
    }

    #[test]
    fn a_note_that_is_none_is_named() {
        let note = json!({ "text": "a", "warns": true });
        assert_eq!(Note::of_host(&note).map(|n| n.for_host()), Ok(note));
        for none in [
            json!("a"),
            json!({ "text": "a" }),
            json!({ "warns": false }),
        ] {
            assert!(
                Note::of_host(&none).is_err_and(|said| said.contains(&none.to_string())),
                "{none}"
            );
        }
    }
}

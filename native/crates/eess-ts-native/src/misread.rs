//! A glob written with a path's real name, where the glob language reads part of that name as
//! syntax (eess bug 1118): `src/app/(staff)/**` asks for `src/app/staff/…`, and the folder
//! `src/app/(staff)` is the one that is there.
//!
//! It is told by a property and by no list of characters: the glob, with a level of it read as
//! the text it is, names a path that exists, and the glob as written does not match that path. A
//! glob whose literal reading names nothing that exists is left alone, so a rule of absence over a
//! folder that is gone still passes (ADR-018 clause 3).
use std::collections::HashSet;

use eess_kernel::glob::{Glob, negation};

/// One level of a glob, between two `/`.
enum Level {
    /// `**`: any number of levels.
    Globstar,
    Part {
        text: String,
        /// The level as a glob of one name; `None` where it compiles to none.
        glob: Option<Glob>,
        /// Whether a path's level may be this text itself where the glob does not match it: a
        /// level that a name can be (it holds no `\`) and that does not match its own text.
        literal: bool,
    },
}

/// Whether the level `glob` (compiled from `<level>/**`) matches the name `name`. The level is
/// asked with a name below it: a text equal to the glob as written always matches, which is
/// picomatch's `test` and not the pattern's answer.
fn level_matches(glob: Option<&Glob>, name: &str) -> bool {
    glob.is_some_and(|glob| glob.is_match(&format!("{name}/-")))
}

/// A glob as its levels, or `None` where no level of it can be misread: every level matches its
/// own text, or the glob is negated (a `!` says what is left out, and names no path).
pub struct Reading {
    levels: Vec<Level>,
    written: Vec<String>,
}

/// Where a path was matched by reading a level as its text: the level of the glob, and of the path.
type Read = Vec<(usize, usize)>;

impl Reading {
    pub fn of(glob: &str) -> Option<Reading> {
        let (positive, negated) = negation(glob);
        if negated || positive.is_empty() {
            return None;
        }
        let written: Vec<String> = positive.split('/').map(str::to_string).collect();
        let levels: Vec<Level> = written
            .iter()
            .map(|text| {
                if text == "**" {
                    return Level::Globstar;
                }
                let glob = Glob::new(&format!("{text}/**"), true).ok();
                let literal =
                    !text.is_empty() && !text.contains('\\') && !level_matches(glob.as_ref(), text);
                Level::Part {
                    text: text.clone(),
                    glob,
                    literal,
                }
            })
            .collect();
        levels
            .iter()
            .any(|level| matches!(level, Level::Part { literal: true, .. }))
            .then_some(Reading { levels, written })
    }

    /// Whether `path` could be one this reading names: it holds a level that is the text of a
    /// level the glob may be misread at. A cheap answer before [`Reading::read`].
    pub fn may_name(&self, path: &str) -> bool {
        self.levels.iter().any(|level| match level {
            Level::Part {
                text,
                literal: true,
                ..
            } => path.contains(text.as_str()),
            _ => false,
        })
    }

    /// The levels at which `name` (a path by one of its names) is matched only by reading the
    /// glob's level as its text, every other level matched as the glob it is: `None` where the
    /// name is not matched so, or is matched with no level read as text.
    pub fn read(&self, name: &str) -> Option<Read> {
        let parts: Vec<&str> = name.split('/').collect();
        let mut read = Read::new();
        let mut failed = HashSet::new();
        self.align(0, &parts, 0, &mut read, &mut failed)
            .then_some(read)
    }

    fn align(
        &self,
        at: usize,
        parts: &[&str],
        part: usize,
        read: &mut Read,
        failed: &mut HashSet<(usize, usize, bool)>,
    ) -> bool {
        let Some(level) = self.levels.get(at) else {
            return part == parts.len() && !read.is_empty();
        };
        let key = (at, part, read.is_empty());
        if failed.contains(&key) {
            return false;
        }
        let found = match level {
            Level::Globstar => {
                (part..=parts.len()).any(|next| self.align(at + 1, parts, next, read, failed))
            }
            Level::Part {
                text,
                glob,
                literal,
            } => parts.get(part).is_some_and(|name| {
                let as_glob = level_matches(glob.as_ref(), name);
                if as_glob && self.align(at + 1, parts, part + 1, read, failed) {
                    return true;
                }
                if *literal && !as_glob && name == text {
                    read.push((at, part));
                    if self.align(at + 1, parts, part + 1, read, failed) {
                        return true;
                    }
                    read.pop();
                }
                false
            }),
        };
        if !found {
            failed.insert(key);
        }
        found
    }

    /// The glob with each level of `read` written so that it is read as its text, in the two
    /// ways a glob has: a `\` before each character, and each character in a class of its own.
    pub fn escaped(&self, read: &Read) -> [String; 2] {
        let with = |escape: fn(char) -> String| {
            self.written
                .iter()
                .enumerate()
                .map(|(at, text)| {
                    if read.iter().any(|(level, _)| *level == at) {
                        text.chars()
                            .map(|c| {
                                if is_plain(c) {
                                    c.to_string()
                                } else {
                                    escape(c)
                                }
                            })
                            .collect()
                    } else {
                        text.clone()
                    }
                })
                .collect::<Vec<String>>()
                .join("/")
        };
        [with(|c| format!("\\{c}")), with(|c| format!("[{c}]"))]
    }

    /// The level of the glob that was read as text last, as written.
    pub fn level(&self, read: &Read) -> &str {
        read.last()
            .and_then(|(at, _)| self.written.get(*at))
            .map_or("", String::as_str)
    }
}

/// A character no glob reads as syntax. What is not one is escaped when the remedy is written;
/// which remedy is offered is decided by matching it, not by this.
fn is_plain(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ') || !c.is_ascii()
}

/// The path `name` down to the level read as text last: the folder (or file) that is there.
pub fn there(name: &str, read: &Read) -> String {
    let last = read.last().map_or(0, |(_, part)| *part);
    name.split('/')
        .take(last + 1)
        .collect::<Vec<&str>>()
        .join("/")
}

/// What is said of a glob that misreads a path's name.
pub struct Misread {
    pub glob: String,
    /// The level of the glob that is read as syntax, as written.
    pub level: String,
    /// The path of that name that exists, from the project's root where it is under it.
    pub there: String,
    /// How many paths that exist the glob names when read as text, and misses as written.
    pub missed: usize,
    /// The glob written so that it matches them: the ways that were matched against the first
    /// of them and held, at most two.
    pub write: Vec<String>,
}

impl Misread {
    /// The cause, as a clause with no stop: what was written, how it is read, what is there.
    pub fn cause(&self) -> String {
        format!(
            "{} is read as pattern syntax and not as the characters of a name, so {} does not match {}, which exists ({} there that this glob misses)",
            quoted(&self.level),
            quoted(&self.glob),
            quoted(&self.there),
            if self.missed == 1 {
                "1 path".to_string()
            } else {
                format!("{} paths", self.missed)
            }
        )
    }

    /// What to write instead, as a sentence.
    pub fn remedy(&self) -> String {
        match self.write.as_slice() {
            [] => format!(
                "To name {}, escape the characters of {} that a glob reads as syntax.",
                quoted(&self.there),
                quoted(&self.level)
            ),
            [one] => format!(
                "To name {}, write {} (as it is written in a rule file's string).",
                quoted(&self.there),
                quoted(one)
            ),
            [one, other, ..] => format!(
                "To name {}, write {} or {} (each as it is written in a rule file's string).",
                quoted(&self.there),
                quoted(one),
                quoted(other)
            ),
        }
    }
}

/// A text as a rule file's string holds it.
fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

/// What `glob` misreads among `paths`, each with the names it is read by (the first is the one a
/// finding names it by): the paths `reading` names by reading a level as text and `as_written`
/// does not match. `None` where there is none.
pub fn among<'p>(
    glob: &str,
    reading: &Reading,
    paths: impl Iterator<Item = (&'p str, Vec<&'p str>)>,
    as_written: &dyn Fn(&str, &str) -> bool,
) -> Option<Misread> {
    let mut first: Option<(&str, String, Read)> = None;
    let mut missed = 0;
    for (path, names) in paths {
        if !reading.may_name(path) || as_written(glob, path) {
            continue;
        }
        let Some((name, read)) = names
            .iter()
            .find_map(|name| reading.read(name).map(|read| (*name, read)))
        else {
            continue;
        };
        missed += 1;
        if first.is_none() {
            first = Some((path, name.to_string(), read));
        }
    }
    let (path, name, read) = first?;
    Some(Misread {
        glob: glob.to_string(),
        level: reading.level(&read).to_string(),
        there: there(&name, &read),
        missed,
        write: reading
            .escaped(&read)
            .into_iter()
            .filter(|remedy| remedy != glob && as_written(remedy, path))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(glob: &str, name: &str) -> Option<Read> {
        Reading::of(glob).and_then(|reading| reading.read(name))
    }

    #[test]
    fn a_level_that_matches_its_own_text_is_never_misread() {
        for glob in [
            "src/app/**",
            "src/app/[slug]/**",
            "src/app/@slot/**",
            "**/*.ts",
            "knex",
        ] {
            assert!(Reading::of(glob).is_none(), "{glob}");
        }
    }

    #[test]
    fn a_negated_glob_and_an_escaped_level_name_no_path() {
        assert!(Reading::of("!src/app/(staff)/**").is_none());
        assert!(Reading::of("src/app/\\(staff\\)/**").is_none());
        assert!(Reading::of("").is_none());
    }

    #[test]
    fn a_level_read_as_its_text_names_the_folder_of_that_name() {
        assert_eq!(
            read("src/app/(staff)/**", "src/app/(staff)/rota/page.ts"),
            Some(vec![(2, 2)])
        );
        assert_eq!(
            read("**/(staff)/**", "/repo/src/app/(staff)/layout.ts"),
            Some(vec![(1, 4)])
        );
        for (glob, name) in [
            ("src/app/[...rest]/**", "src/app/[...rest]/thing.ts"),
            ("src/app/[[...opt]]/**", "src/app/[[...opt]]/thing.ts"),
            ("src/app/{a,b}/**", "src/app/{a,b}/thing.ts"),
            ("src/app/(.)photo/**", "src/app/(.)photo/thing.ts"),
        ] {
            assert!(read(glob, name).is_some(), "{glob}");
        }
    }

    #[test]
    fn a_path_the_glob_matches_as_a_glob_is_not_read_as_text() {
        // `(staff)` as a group is `staff`: matched with no level read as text.
        assert_eq!(read("src/app/(staff)/**", "src/app/staff/page.ts"), None);
        // Another folder, and a level short.
        assert_eq!(read("src/app/(staff)/**", "src/app/(shop)/page.ts"), None);
        assert_eq!(read("src/app/(staff)/*/x.ts", "src/app/(staff)/x.ts"), None);
    }

    #[test]
    fn the_other_levels_are_still_globs() {
        assert!(read("src/*/(staff)/**/*.ts", "src/app/(staff)/a/b/page.ts").is_some());
        assert!(read("src/*/(staff)/**/*.ts", "src/app/(staff)/a/b/page.css").is_none());
        // Many globstars are answered without trying every split twice.
        let deep = "a/".repeat(40) + "(x)/f.ts";
        assert!(read("**/**/**/**/**/**/**/**/(x)/**/**/**/g.ts", &deep).is_none());
    }

    #[test]
    fn what_is_there_is_named_down_to_the_level_read_as_text() {
        let reading = Reading::of("src/app/(staff)/**");
        let reading = reading.as_ref();
        let read = reading.and_then(|r| r.read("src/app/(staff)/rota/page.ts"));
        let read = read.unwrap_or_default();
        assert_eq!(
            there("src/app/(staff)/rota/page.ts", &read),
            "src/app/(staff)"
        );
        assert_eq!(reading.map(|r| r.level(&read)), Some("(staff)"));
        assert_eq!(
            reading.map(|r| r.escaped(&read)),
            Some([
                "src/app/\\(staff\\)/**".to_string(),
                "src/app/[(]staff[)]/**".to_string()
            ])
        );
        assert!(reading.is_some_and(|r| r.may_name("/x/src/app/(staff)/a.ts")));
        assert!(!reading.is_some_and(|r| r.may_name("/x/src/app/staff/a.ts")));
    }

    #[test]
    fn only_a_remedy_that_matches_is_offered() {
        let paths = ["src/app/(staff)/layout.ts", "src/app/(staff)/rota/page.ts"];
        let glob = "src/app/(staff)/**";
        let Some(reading) = Reading::of(glob) else {
            panic!("a reading was expected");
        };
        let listed = || paths.iter().map(|path| (*path, vec![*path]));
        // Matching as the engine's glob does: the first remedy alone holds here.
        let as_written = |glob: &str, path: &str| {
            Glob::new(glob, true).is_ok_and(|g| g.is_match(path)) && !glob.contains('[')
        };
        let found = among(glob, &reading, listed(), &as_written);
        let found = found.as_ref();
        assert_eq!(found.map(|m| m.missed), Some(2));
        assert_eq!(found.map(|m| m.there.as_str()), Some("src/app/(staff)"));
        assert_eq!(
            found.map(|m| m.write.clone()),
            Some(vec!["src/app/\\(staff\\)/**".to_string()])
        );
        assert!(found.is_some_and(|m| m.cause().contains("\"(staff)\" is read as pattern syntax")));
        assert!(found.is_some_and(|m| {
            m.remedy()
                .contains("write \"src/app/\\\\(staff\\\\)/**\" (")
        }));
        // Where the glob as written matches every path, nothing is misread.
        assert!(among(glob, &reading, listed(), &|_, _| true).is_none());
        // Each count of remedies has its sentence.
        let said = |write: Vec<String>, missed| {
            let said = Misread {
                glob: glob.to_string(),
                level: "(staff)".to_string(),
                there: "src/app/(staff)".to_string(),
                missed,
                write,
            };
            (said.cause(), said.remedy())
        };
        assert!(said(Vec::new(), 1).1.contains("escape the characters"));
        assert!(said(Vec::new(), 1).0.contains("(1 path there"));
        assert!(
            said(vec!["a".into(), "b".into()], 2)
                .1
                .contains("\"a\" or \"b\"")
        );
    }
}

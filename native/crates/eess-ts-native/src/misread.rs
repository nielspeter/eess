//! A glob written with a path's real name, where the glob language reads part of that name as
//! syntax (eess bug 1118): `src/app/(staff)/**` asks for `src/app/staff/…`, and the folder
//! `src/app/(staff)` is the one that is there.
//!
//! It is told by a property and by no list of characters: the glob, with a level of it read as
//! the text it is, names a path that exists, and the glob as written does not match that path. A
//! glob whose literal reading names nothing that exists is left alone, so a rule of absence over a
//! folder that is gone still passes (ADR-018 clause 3). Of a negated glob (`!src/app/(staff)/**`)
//! it is asked of the pattern behind its `!`: what the glob means to leave out, and does not.
use std::collections::HashSet;

use eess_kernel::glob::{Glob, negation};

/// One level of a glob, between two `/`.
enum Level {
    /// `**`: any number of levels.
    Globstar,
    Part {
        /// The name the level is read as when it is read as text ([`unescaped`]).
        text: String,
        /// The level as a glob of one name; `None` where it compiles to none.
        glob: Option<Glob>,
        /// Whether a path's level may be this text where the glob does not match it: the level
        /// does not match its own text.
        literal: bool,
    },
}

/// Whether the level `glob` (compiled from `<level>/**`) matches the name `name`. The level is
/// asked with a name below it: a text equal to the glob as written always matches, which is
/// picomatch's `test` and not the pattern's answer.
fn level_matches(glob: Option<&Glob>, name: &str) -> bool {
    glob.is_some_and(|glob| glob.is_match(&format!("{name}/-")))
}

/// The name a level is written for: without the `\` before an escaped character, and with a class
/// of one character (`[(]`) as that character. Both are ways to escape one ([`Reading::escaped`]).
fn unescaped(level: &str) -> String {
    let mut text = String::new();
    let mut rest = level;
    while let Some(c) = rest.chars().next() {
        let after = &rest[c.len_utf8()..];
        let mut next = after.chars();
        let (kept, left) = match (c, next.next(), next.next()) {
            ('\\', Some(one), _) => (one, &after[one.len_utf8()..]),
            ('[', Some(one), Some(']')) => (one, &after[one.len_utf8() + 1..]),
            _ => (c, after),
        };
        text.push(kept);
        rest = left;
    }
    text
}

/// A glob as its levels, or `None` where no level of it can be misread: every level matches its
/// own text.
pub struct Reading {
    /// The `!`s the glob starts with, as written: what is read is the pattern behind them.
    negation: String,
    pattern: String,
    levels: Vec<Level>,
    written: Vec<String>,
}

/// Where a path was matched by reading a level as its text: the level of the glob, and of the path.
type Read = Vec<(usize, usize)>;

impl Reading {
    pub fn of(glob: &str) -> Option<Reading> {
        let (pattern, _) = negation(glob);
        let written: Vec<String> = pattern.split('/').map(str::to_string).collect();
        let levels: Vec<Level> = written
            .iter()
            .map(|level| {
                if level == "**" {
                    return Level::Globstar;
                }
                let glob = Glob::new(&format!("{level}/**"), true).ok();
                let text = unescaped(level);
                Level::Part {
                    literal: !text.is_empty() && !level_matches(glob.as_ref(), &text),
                    text,
                    glob,
                }
            })
            .collect();
        levels
            .iter()
            .any(|level| matches!(level, Level::Part { literal: true, .. }))
            .then(|| Reading {
                negation: glob[..glob.len() - pattern.len()].to_string(),
                pattern: pattern.to_string(),
                levels,
                written,
            })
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

    /// The pattern with each level of `read` written so that it is read as its text, in the two
    /// ways a glob has: a `\` before each character, and each character in a class of its own.
    pub fn escaped(&self, read: &Read) -> [String; 2] {
        let with = |escape: fn(char) -> String| {
            self.levels
                .iter()
                .zip(&self.written)
                .enumerate()
                .map(|(at, (level, written))| match level {
                    Level::Part { text, .. } if read.iter().any(|(level, _)| *level == at) => text
                        .chars()
                        .map(|c| {
                            if is_plain(c) {
                                c.to_string()
                            } else {
                                escape(c)
                            }
                        })
                        .collect(),
                    _ => written.clone(),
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
    /// The glob written so that it names them, matched against the first of them.
    pub write: String,
    /// The other way to write it, where that one matched too.
    pub or: Option<String>,
}

impl Misread {
    /// The cause, as a clause with no stop: what was written, how it is read, what is there.
    pub fn cause(&self) -> String {
        let paths = if self.missed == 1 {
            "1 path of that name is".to_string()
        } else {
            format!("{} paths of that name are", self.missed)
        };
        format!(
            "{} is read as pattern syntax and not as the characters of a name, so {} does not name {}, which exists ({paths} missed)",
            quoted(&self.level),
            quoted(&self.glob),
            quoted(&self.there),
        )
    }

    /// What to write instead, as a sentence.
    pub fn remedy(&self) -> String {
        let (or, each) = match &self.or {
            Some(or) => (format!(" or {}", quoted(or)), "each "),
            None => (String::new(), ""),
        };
        format!(
            "To name {}, write {}{or} ({each}as it is written in a rule file's string).",
            quoted(&self.there),
            quoted(&self.write),
        )
    }
}

/// A text as a rule file's string holds it.
fn quoted(text: &str) -> String {
    serde_json::Value::String(text.to_string()).to_string()
}

/// What `glob` misreads among `paths`, each with the names it is read by (the first is the one a
/// finding names it by): the paths that `reading` names by reading a level as text, that the
/// pattern as written does not match, and that it matches once that level is escaped. The last is
/// the literal reading as the engine makes it: a name no glob of this spelling is read by (a
/// project-relative one from the repository's root) names no path here, and no way to write the
/// glob is offered that was not matched. `None` where there is none.
///
/// `matcher` compiles a pattern, with no `!` before it, as the engine reads it at the glob's site.
pub fn among<'p, M: Fn(&str) -> bool>(
    glob: &str,
    reading: &Reading,
    paths: impl Iterator<Item = (&'p str, Vec<&'p str>)>,
    matcher: impl Fn(&str) -> M,
) -> Option<Misread> {
    let as_written = matcher(&reading.pattern);
    let mut found: Option<(Misread, M)> = None;
    for (path, names) in paths {
        if !reading.may_name(path) || as_written(path) {
            continue;
        }
        if let Some((misread, as_text)) = &mut found {
            misread.missed += usize::from(as_text(path));
            continue;
        }
        found = names.iter().find_map(|name| {
            let read = reading.read(name)?;
            let mut ways = reading
                .escaped(&read)
                .into_iter()
                .map(|way| (format!("{}{way}", reading.negation), matcher(&way)))
                .filter(|(_, matches)| matches(path));
            let (write, as_text) = ways.next()?;
            Some((
                Misread {
                    glob: glob.to_string(),
                    level: reading.level(&read).to_string(),
                    there: there(name, &read),
                    missed: 1,
                    write,
                    or: ways.next().map(|(way, _)| way),
                },
                as_text,
            ))
        });
    }
    found.map(|(misread, _)| misread)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(glob: &str, name: &str) -> Option<Read> {
        Reading::of(glob).and_then(|reading| reading.read(name))
    }

    fn listed<'p>(paths: &'p [&'p str]) -> impl Iterator<Item = (&'p str, Vec<&'p str>)> {
        paths.iter().map(|path| (*path, vec![*path]))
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
    fn a_glob_that_escapes_a_name_is_never_misread() {
        for glob in [
            "src/app/\\(staff\\)/**",
            "src/app/[(]staff[)]/**",
            // Its text is `(staff)`, and it matches that: an unmatched `)` is itself.
            "src/app/\\(staff)/**",
            "",
            "!",
        ] {
            assert!(Reading::of(glob).is_none(), "{glob}");
        }
    }

    #[test]
    fn a_name_escaped_in_part_is_read_without_its_escapes() {
        for (glob, name) in [
            ("src/app/(staff\\)/**", "src/app/(staff)/page.ts"),
            ("src/app/\\[[...opt]]/**", "src/app/[[...opt]]/page.ts"),
            (
                "src/app/\\(shop\\)/(.)photo/**",
                "src/app/(shop)/(.)photo/a.ts",
            ),
        ] {
            assert!(read(glob, name).is_some(), "{glob}");
        }
        let written = Reading::of("src/app/(staff\\)/**").map(|r| r.escaped(&vec![(2, 2)]));
        assert_eq!(
            written.as_ref().map(|ways| ways[0].as_str()),
            Some("src/app/\\(staff\\)/**")
        );
        assert_eq!(unescaped("[(]é\\)[ab]\\"), "(é)[ab]\\");
    }

    #[test]
    fn a_level_no_regex_can_be_made_of_is_read_as_its_text() {
        // A range out of order: picomatch answers no path for it.
        assert!(read("src/app/[z-a]/**", "src/app/[z-a]/page.ts").is_some());
    }

    #[test]
    fn a_negated_glob_is_read_by_the_pattern_it_leaves_out() {
        assert_eq!(
            read("!src/app/(staff)/**", "src/app/(staff)/page.ts"),
            Some(vec![(2, 2)])
        );
        assert!(Reading::of("!src/app/staff/**").is_none());
        let paths = ["src/app/(staff)/page.ts"];
        let glob = "!src/app/(staff)/**";
        let found = Reading::of(glob).and_then(|reading| {
            among(glob, &reading, listed(&paths), |glob| {
                let glob = Glob::new(glob, true);
                move |path: &str| glob.as_ref().is_ok_and(|glob| glob.is_match(path))
            })
        });
        assert_eq!(
            found.as_ref().map(|m| (m.write.as_str(), m.or.as_deref())),
            Some(("!src/app/\\(staff\\)/**", Some("!src/app/[(]staff[)]/**")))
        );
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
        let paths = [
            "src/app/(staff)/layout.ts",
            "src/app/(staff)/rota/page.ts",
            "src/app/(shop)/page.ts",
        ];
        let glob = "src/app/(staff)/**";
        let Some(reading) = Reading::of(glob) else {
            panic!("a reading was expected");
        };
        // Matching as the engine's glob does, but for the ways to write it that hold `refused`.
        let among = |refused: &'static str| {
            among(glob, &reading, listed(&paths), |glob| {
                let refused = glob.contains(refused);
                let glob = Glob::new(glob, true);
                move |path: &str| !refused && glob.as_ref().is_ok_and(|glob| glob.is_match(path))
            })
        };
        let both = among("no such text");
        let both = both.as_ref();
        assert_eq!(both.map(|m| m.missed), Some(2));
        assert_eq!(both.map(|m| m.there.as_str()), Some("src/app/(staff)"));
        assert!(both.is_some_and(|m| {
            m.cause().contains("\"(staff)\" is read as pattern syntax")
                && m.cause().contains("(2 paths of that name are missed)")
        }));
        assert_eq!(
            both.map(Misread::remedy).as_deref(),
            Some(
                r#"To name "src/app/(staff)", write "src/app/\\(staff\\)/**" or "src/app/[(]staff[)]/**" (each as it is written in a rule file's string)."#
            )
        );
        let one = among("[");
        assert_eq!(
            one.as_ref().map(Misread::remedy).as_deref(),
            Some(
                r#"To name "src/app/(staff)", write "src/app/\\(staff\\)/**" (as it is written in a rule file's string)."#
            )
        );
        // Where no way to write the name is matched, the engine reads no such name by this glob.
        assert!(among("staff").is_none());
    }

    #[test]
    fn a_path_the_glob_matches_as_written_is_not_missed() {
        let glob = "**/(a|b)/**";
        let found = Reading::of(glob).and_then(|reading| {
            let paths = ["a/(a|b)/one.ts", "(a|b)/two.ts"];
            among(glob, &reading, listed(&paths), |glob| {
                let glob = Glob::new(glob, true);
                move |path: &str| glob.as_ref().is_ok_and(|glob| glob.is_match(path))
            })
        });
        // `a/…` is matched by the group: one path is missed, not two.
        assert_eq!(found.map(|m| m.cause().contains("1 path of")), Some(true));
    }
}

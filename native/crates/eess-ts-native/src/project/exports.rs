//! A package's `exports` and `imports` as TypeScript walks them (`loadModuleFromExports`,
//! `loadModuleFromExportsOrImports`, `loadModuleFromTargetExportOrImport`; bug 1252). Node, and the resolver
//! with it, takes the first condition that holds and then asks whether its file is there. TypeScript looks for a file at
//! each condition that holds and at each entry of a list, and goes on where there is none, also past a `null`.
//! It goes on to no other key: the one that fits a name best is asked alone.
//!
//! A `types@<range>` holds nowhere here, since the TypeScript of the project is not known. Of 1,457 packages 11 write
//! one, `types@<=5.0`.
use std::cmp::Reverse;

use serde_json::{Map, Value};

/// What a target names.
pub(super) enum Place<'p> {
    /// A path from the package's folder, `./dist/index.js`.
    File(&'p str),
    /// Another module by its name, which `imports` alone may give.
    Module(&'p str),
}

pub(super) struct Walk<'w> {
    pub(super) conditions: &'w [String],
    /// The file at a place, where there is one that is looked for.
    pub(super) found_at: &'w dyn Fn(Place) -> Option<String>,
}

impl Walk<'_> {
    /// The file that `exports` give a subpath: `.` for the package itself, else `./sub`.
    pub(super) fn exports(&self, exports: &Value, subpath: &str) -> Option<String> {
        let subpaths = exports
            .as_object()
            .filter(|map| map.keys().any(|key| key.starts_with('.')));
        if subpath == "." {
            let own = subpaths.map_or(Some(exports), |map| map.get("."));
            return self.target(own?, "", false);
        }
        let subpaths = subpaths.filter(|map| map.keys().all(|key| key.starts_with('.')));
        self.mapped(subpaths?, subpath)
    }

    /// The file that a map gives `name`, by its own key or by the best pattern (`comparePatternKeys`: the
    /// longest before its star, then one that has a star, then the longest).
    pub(super) fn mapped(&self, map: &Map<String, Value>, name: &str) -> Option<String> {
        if !name.ends_with('/')
            && !name.contains('*')
            && let Some(target) = map.get(name)
        {
            return self.target(target, "", false);
        }
        let patterns = map.iter().filter_map(|(key, target)| {
            let star = key.split_once('*');
            let rest = match star {
                Some((_, after)) if after.contains('*') => None,
                Some((before, after)) => name.strip_prefix(before)?.strip_suffix(after),
                None if key.ends_with('/') => name.strip_prefix(key.as_str()),
                None => None,
            }?;
            let before = star.map_or(key.len(), |(before, _)| before.len() + 1);
            let better = (Reverse(before), star.is_none(), Reverse(key.len()));
            Some((better, target, rest, star.is_some()))
        });
        let (_, target, rest, pattern) = patterns.min_by_key(|(better, ..)| *better)?;
        self.target(target, rest, pattern)
    }

    fn target(&self, target: &Value, rest: &str, pattern: bool) -> Option<String> {
        match target {
            Value::String(written) => self.place(written, rest, pattern),
            Value::Array(list) => list
                .iter()
                .find_map(|entry| self.target(entry, rest, pattern)),
            Value::Object(conditions) => conditions
                .iter()
                .filter(|(name, _)| *name == "default" || self.conditions.contains(name))
                .find_map(|(_, target)| self.target(target, rest, pattern)),
            _ => None,
        }
    }

    fn place(&self, written: &str, rest: &str, pattern: bool) -> Option<String> {
        if !pattern && !rest.is_empty() && !written.ends_with('/') {
            return None;
        }
        let named = if pattern {
            written.replace('*', rest)
        } else {
            format!("{written}{rest}")
        };
        let Some(inside) = written.strip_prefix("./") else {
            let is_module = !written.starts_with("../") && !written.starts_with('/');
            return is_module
                .then(|| (self.found_at)(Place::Module(&named)))
                .flatten();
        };
        let leaves = |path: &str| {
            path.split('/')
                .any(|part| matches!(part, "." | ".." | "node_modules"))
        };
        if leaves(inside) || leaves(rest) {
            return None;
        }
        (self.found_at)(Place::File(&named))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the walk asks for, in order, where nothing is there; and what it finds where `there` is.
    fn asked(exports: &str, subpath: &str) -> Vec<String> {
        let asked = std::cell::RefCell::new(Vec::new());
        let conditions = ["types", "import"].map(String::from);
        let found_at = |place: Place| {
            asked.borrow_mut().push(match place {
                Place::File(path) => path.to_string(),
                Place::Module(name) => format!("module {name}"),
            });
            None
        };
        let walk = Walk {
            conditions: &conditions,
            found_at: &found_at,
        };
        let exports: Value = serde_json::from_str(exports).unwrap();
        assert_eq!(walk.exports(&exports, subpath), None);
        asked.into_inner()
    }

    #[test]
    fn each_condition_that_holds_is_asked_in_the_order_written() {
        let of = r#"{"require": "./r.js", "import": "./i.mjs", "types": "./t.d.ts", "default": "./d.js"}"#;
        assert_eq!(asked(of, "."), ["./i.mjs", "./t.d.ts", "./d.js"]);
        let nested = r#"{".": [{"import": {"types": "./a.d.ts"}, "types": null}, "./b.js", "../c.js"], "./x": "./x.js"}"#;
        assert_eq!(asked(nested, "."), ["./a.d.ts", "./b.js"]);
        assert_eq!(asked(r#"{"types@<=5.0": "./old.d.ts"}"#, "."), [""; 0]);
    }

    #[test]
    fn the_best_key_is_asked_alone() {
        let of = r#"{"./*": "./all/*", "./a*": "./a/*.js", "./a*.js": "./js/*.js", "./ab": "./one.js", "./d/": "./dir/"}"#;
        assert_eq!(asked(of, "./ab"), ["./one.js"]);
        assert_eq!(asked(of, "./ac"), ["./a/c.js"]);
        assert_eq!(asked(of, "./ac.js"), ["./js/c.js"]);
        assert_eq!(asked(of, "./b/c"), ["./all/b/c"]);
        assert_eq!(asked(of, "./d/e.js"), ["./dir/e.js"]);
        assert_eq!(asked(of, "./../e"), [""; 0]);
        assert_eq!(asked(of, "."), [""; 0]);
        assert_eq!(asked(r#""./index.js""#, "./sub"), [""; 0]);
        let elsewhere = r#"{".": ["dep", "/etc/x.js"], "./n": "./node_modules/x.js"}"#;
        assert_eq!(asked(elsewhere, "."), ["module dep"]);
        assert_eq!(asked(elsewhere, "./n"), [""; 0]);
    }
}

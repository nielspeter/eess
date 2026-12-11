//! A hand-written `ExpressionMatcher` in a call condition (`calls()….notHaveArgumentContaining(m)`
//! and `haveArgumentContaining(m)`, decision record 4340): its `matches(node)` is the host's,
//! called back once per rule with every candidate node; which nodes are candidates, in what order
//! they are reported and what each finding says are the engine's, as eess-ts's
//! `findMatchesInEach` gives them over a call's arguments.
//!
//! A candidate under an argument is a descendant of one of the matcher's `syntaxKinds`, kind by
//! kind in the order the matcher names them, each kind in walk order (`getDescendantsOfKind`: a
//! node kind searched by `forEachChild`, so not inside JSDoc; a token or JSDoc kind by
//! `getChildren()`); the argument itself is one too when it is of such a kind and is not a block
//! (`findMatchesInCode`). The matches under every argument come first, then the arguments that
//! match themselves.
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde_json::Value;

use crate::ts_kinds::Tree;

/// A matcher the host answers, as a call condition holds it.
pub struct HostMatcher {
    pub id: u64,
    /// The kinds of `syntaxKinds`, by name, in the matcher's order.
    pub kinds: Vec<String>,
    /// What the host answered: by file, the walk's nodes `matches` holds for.
    answers: OnceLock<HashMap<String, HashSet<usize>>>,
}

impl HostMatcher {
    /// The matcher a plan names (`{"host": id, "description", "kinds": [name…]}`), or `None` when
    /// the value is not a host's.
    pub fn of(value: &Value) -> Option<Result<(HostMatcher, String), String>> {
        let id = value.get("host")?.as_u64();
        Some((|| {
            let id = id.ok_or("a host matcher without its number")?;
            let kinds: Vec<String> = value["kinds"]
                .as_array()
                .ok_or("a matcher written as a function without syntaxKinds: the native view answers one that names the kinds it matches")?
                .iter()
                .map(|k| k.as_str().map(str::to_string))
                .collect::<Option<_>>()
                .ok_or("a matcher's kind that is not a name")?;
            if kinds.is_empty() {
                return Err("a matcher written as a function without syntaxKinds: the native view answers one that names the kinds it matches".to_string());
            }
            if let Some(k) = kinds
                .iter()
                .find(|k| crate::syntax_kinds::number(k).is_none())
            {
                return Err(format!("a matcher's kind this engine does not know: {k}"));
            }
            let described = value["description"].as_str().unwrap_or("").to_string();
            Ok((
                HostMatcher {
                    id,
                    kinds,
                    answers: OnceLock::new(),
                },
                described,
            ))
        })())
    }

    /// Whether the host has answered for this rule.
    pub fn answered(&self) -> bool {
        self.answers.get().is_some()
    }

    /// What the host answered, set once.
    pub fn set(&self, kept: HashMap<String, HashSet<usize>>) -> Result<(), String> {
        self.answers
            .set(kept)
            .map_err(|_| "a matcher answered twice".to_string())
    }

    /// Whether the host's `matches` held for node `i` of `path`'s walk.
    pub fn holds(&self, path: &str, i: usize) -> bool {
        self.answers
            .get()
            .and_then(|a| a.get(path))
            .is_some_and(|set| set.contains(&i))
    }
}

/// The keys a key function gave: by file and call span.
pub type Keys = HashMap<String, HashMap<(u32, u32), Vec<String>>>;

/// A `crossProject()` side's key function the host answers (`side(name, calls(p)…, (call) => key)`):
/// by file and call span, the keys it gave each call.
pub struct HostKey {
    pub id: u64,
    answers: OnceLock<Keys>,
}

impl HostKey {
    pub fn new(id: u64) -> Self {
        HostKey {
            id,
            answers: OnceLock::new(),
        }
    }

    /// Whether the host has answered for this rule.
    pub fn answered(&self) -> bool {
        self.answers.get().is_some()
    }

    /// What the host answered, set once.
    pub fn set(&self, kept: Keys) -> Result<(), String> {
        self.answers
            .set(kept)
            .map_err(|_| "a key function answered twice".to_string())
    }

    /// The keys the host gave the call at `at` in `path` (none where it was not asked).
    pub fn keys(&self, path: &str, at: (u32, u32)) -> Vec<String> {
        self.answers
            .get()
            .and_then(|a| a.get(path))
            .and_then(|calls| calls.get(&at))
            .cloned()
            .unwrap_or_default()
    }
}

/// The node an argument is: the outermost node of the walk with its span (a syntax list aside).
fn root_of(tree: &Tree, start: u32, end: u32) -> Option<usize> {
    tree.nodes
        .iter()
        .position(|n| n.start == start && n.end == end && n.kind != "SyntaxList")
}

/// Under one argument (`start..end`): the candidates below it, in eess-ts's order, and the
/// argument itself where it is one. `None` where the walk has no node of the argument's span.
pub fn candidates(
    tree: &Tree,
    kinds: &[String],
    start: u32,
    end: u32,
) -> Option<(Vec<usize>, Option<usize>)> {
    let root = root_of(tree, start, end)?;
    let first_node = crate::syntax_kinds::number("FirstNode").unwrap_or(u16::MAX);
    let first_jsdoc = crate::syntax_kinds::number("FirstJSDocNode").unwrap_or(u16::MAX);
    let below: Vec<usize> = (root + 1..tree.nodes.len())
        .take_while(|&j| tree.is_under(root, j))
        .collect();
    // Whether a node lies in a JSDoc comment, below the root.
    let in_jsdoc = |mut j: usize| loop {
        if tree.nodes[j].kind.starts_with("JSDoc") {
            break true;
        }
        match tree.walk_parent(j) {
            Some(p) if p != root => j = p,
            _ => break false,
        }
    };
    let mut inner = Vec::new();
    for kind in kinds {
        let number = crate::syntax_kinds::number(kind).unwrap_or(0);
        let by_children = number < first_node || number >= first_jsdoc;
        inner.extend(
            below
                .iter()
                .copied()
                .filter(|&j| tree.nodes[j].kind == kind && (by_children || !in_jsdoc(j))),
        );
    }
    let kind = tree.nodes[root].kind;
    let own = (kind != "Block" && kinds.iter().any(|k| k == kind)).then_some(root);
    Some((inner, own))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(names: &[&str]) -> Vec<String> {
        names.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn an_argument_s_candidates_come_kind_by_kind_then_the_argument_itself() {
        let source = "f({ a: [1], b: { c: 2 } }, x)\n";
        let tree = crate::ts_kinds::file_tree("f.ts", source).unwrap();
        let (inner, own) = candidates(
            &tree,
            &kinds(&["ArrayLiteralExpression", "ObjectLiteralExpression"]),
            2,
            25,
        )
        .unwrap();
        let shown: Vec<&str> = inner.iter().map(|&i| tree.nodes[i].kind).collect();
        assert_eq!(shown, ["ArrayLiteralExpression", "ObjectLiteralExpression"]);
        assert_eq!(tree.nodes[inner[1]].start, 15);
        assert_eq!(
            own.map(|i| tree.nodes[i].kind),
            Some("ObjectLiteralExpression")
        );
        // An argument of no such kind is not a candidate itself.
        let (inner, own) = candidates(&tree, &kinds(&["ObjectLiteralExpression"]), 27, 28).unwrap();
        assert!(inner.is_empty() && own.is_none());
        // No node of that span: no candidates, never a guess.
        assert!(candidates(&tree, &kinds(&["Identifier"]), 3, 9).is_none());
    }

    #[test]
    fn a_node_kind_is_not_searched_inside_jsdoc_and_a_token_kind_is() {
        let source =
            "g(function () {\n  /** @type {Array<string>} */\n  const s = []\n  return s\n})\n";
        let tree = crate::ts_kinds::file_tree("f.ts", source).unwrap();
        let start = 2;
        let end = source.rfind('}').unwrap() as u32 + 1;
        let (inner, _) = candidates(&tree, &kinds(&["TypeReference"]), start, end).unwrap();
        assert!(
            inner.is_empty(),
            "a TypeReference inside JSDoc is not searched"
        );
        let (inner, _) = candidates(&tree, &kinds(&["StringKeyword"]), start, end).unwrap();
        assert_eq!(
            inner.len(),
            1,
            "a keyword kind is searched through getChildren()"
        );
    }

    #[test]
    fn a_block_argument_is_searched_below_and_never_matched_itself() {
        let source = "h(() => { return 1 })\n";
        let tree = crate::ts_kinds::file_tree("f.ts", source).unwrap();
        let block = tree.nodes.iter().position(|n| n.kind == "Block").unwrap();
        let (s, e) = (tree.nodes[block].start, tree.nodes[block].end);
        let (_, own) = candidates(&tree, &kinds(&["Block"]), s, e).unwrap();
        assert!(own.is_none());
    }

    #[test]
    fn a_plan_s_matcher_is_read_or_declined_by_name() {
        let value =
            serde_json::json!({ "host": 3, "description": "d", "kinds": ["CallExpression"] });
        let (m, described) = HostMatcher::of(&value).unwrap().unwrap();
        assert_eq!((m.id, described.as_str()), (3, "d"));
        assert!(!m.answered() && !m.holds("a.ts", 1));
        m.set(HashMap::from([("a.ts".to_string(), HashSet::from([1]))]))
            .unwrap();
        assert!(m.answered() && m.holds("a.ts", 1) && !m.holds("a.ts", 2));
        assert!(m.set(HashMap::new()).is_err(), "answered once");
        for bad in [
            serde_json::json!({ "host": 1, "kinds": [] }),
            serde_json::json!({ "host": 1 }),
            serde_json::json!({ "host": 1, "kinds": ["NoSuchKind"] }),
            serde_json::json!({ "host": "x", "kinds": ["CallExpression"] }),
            serde_json::json!({ "host": 1, "kinds": [7] }),
        ] {
            assert!(HostMatcher::of(&bad).unwrap().is_err(), "{bad}");
        }
        assert!(HostMatcher::of(&serde_json::json!({ "chain": [] })).is_none());
    }

    #[test]
    fn a_key_function_s_answers_are_set_once_and_read_by_call() {
        let k = HostKey::new(2);
        assert!(!k.answered() && k.keys("a.ts", (1, 2)).is_empty());
        let answers = HashMap::from([(
            "a.ts".to_string(),
            HashMap::from([((1, 2), vec!["GET /a".to_string()])]),
        )]);
        k.set(answers).unwrap();
        assert!(k.answered());
        assert_eq!(k.keys("a.ts", (1, 2)), ["GET /a"]);
        assert!(k.keys("a.ts", (3, 4)).is_empty() && k.keys("b.ts", (1, 2)).is_empty());
        assert!(k.set(HashMap::new()).is_err(), "answered once");
    }
}

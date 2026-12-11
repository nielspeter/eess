//! A hand-written `ExpressionMatcher` in a class body condition (`classes()….should()
//! .satisfy(classNotContain(m))`, `classContain(m)`, finding 4674): its `matches(node)`, or a
//! trivia matcher's `matchedTriviaPositions(node)`, is the host's, called back once per rule with
//! every candidate node; which nodes are candidates, in what order the matches come and what each
//! finding says are the engine's, as eess-ts's `searchClassBody` (`helpers/body-traversal.ts`,
//! eess main 8595143) gives them:
//!
//! - the class's search regions in its passes' order (`ClassExtra::regions`: bodies, then
//!   defaults, initializers and static blocks, then the wiring under `'all-code'`, then the code of
//!   destructured parameters), each searched by `findMatchesInNode` (a body) or
//!   `findMatchesInExpression` (an expression: the root itself first, where it is of a kind the
//!   matcher names and it matches);
//! - a by-kind matcher (`findMatchesByKind`) is asked of a root's descendants of its kinds, kind by
//!   kind, each in walk order;
//! - a trivia matcher (`triviaMatches`) is asked of the root and its descendants (of its kinds, or
//!   all of them), each comment position kept once per root, in position order;
//! - for a trivia matcher, last, the comments of each member's parameter list that nothing above
//!   found (`parameterListComments`): the parens' and the list's, positioned between the parens,
//!   a parameter decorator's left out under `'member-code'`, all in position order.
//!
//! A matcher with neither kinds nor trivia (`findMatchesBroad`) is declined by name.
//!
//! The same matcher in a module body condition (`modules()….should().notContain(m)`,
//! `contain(m)`, finding 4790) is asked of the whole file as `searchModuleBody` asks it without
//! `scopeToModule` (`findMatchesInNode(sourceFile)`): there a matcher with neither kinds nor trivia
//! is asked of every node below the file, and of its matches the innermost are kept
//! (`findMatchesBroad`).
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde_json::Value;

use crate::rest::ClassExtra;
use crate::ts_kinds::Tree;

/// What a trivia matcher gave: by file and node, the byte positions of the comments it matched.
pub type Positions = HashMap<String, HashMap<usize, Vec<u32>>>;

/// A matcher written by hand that a class body condition searches with.
pub struct HostSearch {
    pub id: u64,
    /// The kinds of `syntaxKinds`, by name, in the matcher's order (none: every node).
    pub kinds: Vec<String>,
    /// A trivia matcher (`matchedTriviaPositions`): asked for the comments it matches.
    pub trivia: bool,
    /// What `matches` held for: by file, the walk's nodes.
    matched: OnceLock<HashMap<String, HashSet<usize>>>,
    /// What `matchedTriviaPositions` gave: by file and node, the comments' byte positions.
    positions: OnceLock<Positions>,
}

/// One match of a class search: the node, and the comment it is about (a byte position).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub node: usize,
    pub comment: Option<u32>,
}

impl HostSearch {
    /// The matcher a plan names (`{"host": id, "description", "kinds": [name…], "trivia"?}`), or
    /// `None` when the value is not a host's.
    pub fn of(value: &Value) -> Option<Result<(HostSearch, String), String>> {
        Self::read(value, false)
    }

    /// The matcher of a module body condition (`modules()….should().notContain(m)`, finding
    /// 4790): as [`HostSearch::of`], and a matcher with neither kinds nor trivia is read too,
    /// which `searchModuleBody` asks of every node of the file (`findMatchesBroad`).
    pub fn of_module(value: &Value) -> Option<Result<(HostSearch, String), String>> {
        Self::read(value, true)
    }

    fn read(value: &Value, broad: bool) -> Option<Result<(HostSearch, String), String>> {
        let id = value.get("host")?.as_u64();
        Some((|| {
            let id = id.ok_or("a host matcher without its number")?;
            let trivia = value["trivia"].as_bool() == Some(true);
            let kinds: Vec<String> = value["kinds"]
                .as_array()
                .ok_or("a matcher written as a function without syntaxKinds: the native view answers one that names the kinds it matches")?
                .iter()
                .map(|k| k.as_str().map(str::to_string))
                .collect::<Option<_>>()
                .ok_or("a matcher's kind that is not a name")?;
            if kinds.is_empty() && !trivia && !broad {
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
                HostSearch {
                    id,
                    kinds,
                    trivia,
                    matched: OnceLock::new(),
                    positions: OnceLock::new(),
                },
                described,
            ))
        })())
    }

    /// Whether the host has answered for this rule.
    pub fn answered(&self) -> bool {
        if self.trivia {
            self.positions.get().is_some()
        } else {
            self.matched.get().is_some()
        }
    }

    /// What `matches` answered, set once.
    pub fn set_matched(&self, kept: HashMap<String, HashSet<usize>>) -> Result<(), String> {
        self.matched
            .set(kept)
            .map_err(|_| "a matcher answered twice".to_string())
    }

    /// What `matchedTriviaPositions` answered, set once.
    pub fn set_positions(&self, kept: Positions) -> Result<(), String> {
        self.positions
            .set(kept)
            .map_err(|_| "a matcher answered twice".to_string())
    }

    /// The candidates of one root, in eess-ts's order: for a by-kind matcher the nodes it is asked
    /// of (the root itself first where an expression is tested, `own`); for a trivia matcher the
    /// root, then the nodes below it it is asked of.
    fn of_root(&self, tree: &Tree, root: usize, expression: bool) -> Vec<usize> {
        let (start, end) = (tree.nodes[root].start, tree.nodes[root].end);
        let below = || {
            (root + 1..tree.nodes.len())
                .take_while(|&j| tree.is_under(root, j))
                .collect::<Vec<usize>>()
        };
        if self.trivia {
            let mut out = vec![root];
            if self.kinds.is_empty() {
                out.extend(below());
            } else if let Some((inner, _)) = super::candidates(tree, &self.kinds, start, end) {
                out.extend(inner);
            }
            return out;
        }
        match super::candidates(tree, &self.kinds, start, end) {
            Some((inner, own)) => {
                let own = if expression { own } else { None };
                own.into_iter().chain(inner).collect()
            }
            None => Vec::new(),
        }
    }

    /// Every node the host is asked of for the classes `classes` of a file, once each, in order.
    pub fn candidates(
        &self,
        tree: &Tree,
        classes: &[&ClassExtra],
        all_code: bool,
    ) -> Result<Vec<usize>, String> {
        let mut seen: HashSet<usize> = HashSet::new();
        let mut out = Vec::new();
        for extra in classes {
            let mut push = |i: usize| {
                if seen.insert(i) {
                    out.push(i);
                }
            };
            for (root, expression) in roots(tree, extra, all_code)? {
                self.of_root(tree, root, expression)
                    .into_iter()
                    .for_each(&mut push);
            }
            if self.trivia {
                for (_, _, list) in parameter_roots(tree, extra) {
                    for root in list {
                        self.of_root(tree, root, false)
                            .into_iter()
                            .for_each(&mut push);
                    }
                }
            }
        }
        Ok(out)
    }

    /// Whether the matcher names neither kinds nor trivia (`findMatchesBroad`).
    fn broad(&self) -> bool {
        self.kinds.is_empty() && !self.trivia
    }

    /// Every node the host is asked of for a whole module (`searchModuleBody` without
    /// `scopeToModule`: `findMatchesInNode(sourceFile)`), once each, in order: a by-kind matcher's
    /// descendants of its kinds, a trivia matcher's file and its descendants, a broad matcher's
    /// every descendant (`allDescendants`, the file itself left out).
    pub fn module_candidates(&self, tree: &Tree) -> Vec<usize> {
        if tree.nodes.is_empty() {
            return Vec::new();
        }
        if self.broad() {
            return (1..tree.nodes.len()).collect();
        }
        let mut seen: HashSet<usize> = HashSet::new();
        self.of_root(tree, 0, false)
            .into_iter()
            .filter(|&i| seen.insert(i))
            .collect()
    }

    /// The matches of a whole module, in eess-ts's order (`searchModuleBody`): a broad matcher's
    /// innermost (`findMatchesBroad`: a match with another inside it left out, of matches sharing
    /// a span the last the walk visits), a by-kind matcher's in kind and walk order, a trivia
    /// matcher's comments once each in position order.
    pub fn module_found(&self, path: &str, tree: &Tree) -> Vec<Found> {
        if tree.nodes.is_empty() {
            return Vec::new();
        }
        if self.trivia {
            let positions = self.positions.get().and_then(|m| m.get(path));
            let mut seen: HashSet<u32> = HashSet::new();
            let mut out = Vec::new();
            for node in self.of_root(tree, 0, false) {
                for &comment in positions
                    .and_then(|p| p.get(&node))
                    .map_or(&[][..], Vec::as_slice)
                {
                    if seen.insert(comment) {
                        out.push(Found {
                            node,
                            comment: Some(comment),
                        });
                    }
                }
            }
            out.sort_by_key(|f| f.comment);
            return out;
        }
        let matched = self.matched.get().and_then(|m| m.get(path));
        let holds = |i: &usize| matched.is_some_and(|m| m.contains(i));
        let found = |node| Found {
            node,
            comment: None,
        };
        if !self.broad() {
            return self
                .of_root(tree, 0, false)
                .into_iter()
                .filter(holds)
                .map(found)
                .collect();
        }
        let matching: Vec<usize> = (1..tree.nodes.len()).filter(holds).collect();
        let inside = |o: usize, m: usize| {
            let (a, b) = (&tree.nodes[o], &tree.nodes[m]);
            o != m
                && a.start >= b.start
                && a.end <= b.end
                && ((a.start, a.end) != (b.start, b.end) || o > m)
        };
        matching
            .iter()
            .copied()
            .filter(|&m| !matching.iter().any(|&o| inside(o, m)))
            .map(found)
            .collect()
    }

    /// The matches of one class, in eess-ts's order (`searchClassBody`); `Err` where a region has
    /// no node in the walk.
    pub fn found(
        &self,
        path: &str,
        tree: &Tree,
        extra: &ClassExtra,
        all_code: bool,
    ) -> Result<Vec<Found>, String> {
        let matched = self.matched.get().and_then(|m| m.get(path));
        let positions = self.positions.get().and_then(|m| m.get(path));
        let at = |i: usize| -> &[u32] {
            positions
                .and_then(|p| p.get(&i))
                .map_or(&[][..], Vec::as_slice)
        };
        // `triviaMatches` of one root: each comment once, the first node naming it, by position.
        let trivia_of = |root: usize| -> Vec<Found> {
            let mut seen: HashSet<u32> = HashSet::new();
            let mut out = Vec::new();
            for node in self.of_root(tree, root, false) {
                for &comment in at(node) {
                    if seen.insert(comment) {
                        out.push(Found {
                            node,
                            comment: Some(comment),
                        });
                    }
                }
            }
            out.sort_by_key(|f| f.comment);
            out
        };
        let mut out: Vec<Found> = Vec::new();
        for (root, expression) in roots(tree, extra, all_code)? {
            if self.trivia {
                out.extend(trivia_of(root));
            } else {
                out.extend(
                    self.of_root(tree, root, expression)
                        .into_iter()
                        .filter(|i| matched.is_some_and(|m| m.contains(i)))
                        .map(|node| Found {
                            node,
                            comment: None,
                        }),
                );
            }
        }
        if self.trivia {
            let mut seen: HashSet<u32> = out.iter().filter_map(|f| f.comment).collect();
            let mut listed: Vec<Found> = Vec::new();
            for (open, close, list) in parameter_roots(tree, extra) {
                for root in list {
                    for f in trivia_of(root) {
                        let Some(comment) = f.comment else { continue };
                        if seen.contains(&comment) || comment < open || comment >= close {
                            continue;
                        }
                        if !all_code
                            && extra
                                .parameter_wiring
                                .iter()
                                .any(|(start, end)| comment >= *start && comment < *end)
                        {
                            continue;
                        }
                        seen.insert(comment);
                        listed.push(f);
                    }
                }
            }
            listed.sort_by_key(|f| f.comment);
            out.extend(listed);
        }
        Ok(out)
    }
}

/// The node a region is: the outermost node of the walk with its span (a syntax list aside).
fn root_of(tree: &Tree, start: u32, end: u32) -> Option<usize> {
    tree.nodes
        .iter()
        .position(|n| n.start == start && n.end == end && n.kind != "SyntaxList")
}

/// The class's search roots in its passes' order, each with whether it is an expression.
fn roots(tree: &Tree, extra: &ClassExtra, all_code: bool) -> Result<Vec<(usize, bool)>, String> {
    extra
        .regions
        .iter()
        .filter(|r| all_code || !r.wiring)
        .map(|r| {
            root_of(tree, r.start, r.end)
                .map(|i| (i, r.expression))
                .ok_or_else(|| {
                    format!("a class region at byte {} has no node in the walk", r.start)
                })
        })
        .collect()
}

/// Each member's parameter list (`parameterListComments`): where comments in it lie (after the
/// `(`, before the `)`), and the roots searched for them: the parens, then the member's syntax
/// lists. A list whose parens the walk does not hold is left out.
fn parameter_roots(tree: &Tree, extra: &ClassExtra) -> Vec<(u32, u32, Vec<usize>)> {
    let mut out = Vec::new();
    for &(open, close) in &extra.parameter_lists {
        let Some(paren) = tree
            .nodes
            .iter()
            .position(|n| n.kind == "OpenParenToken" && n.end == open)
        else {
            continue;
        };
        let Some(member) = tree.walk_parent(paren) else {
            continue;
        };
        let children: Vec<usize> = (0..tree.nodes.len())
            .filter(|&j| tree.walk_parent(j) == Some(member))
            .collect();
        let Some(&closing) = children
            .iter()
            .find(|&&j| tree.nodes[j].kind == "CloseParenToken" && tree.nodes[j].start == close)
        else {
            continue;
        };
        let mut list = vec![paren, closing];
        list.extend(
            children
                .iter()
                .copied()
                .filter(|&j| tree.nodes[j].kind == "SyntaxList"),
        );
        out.push((open, close, list));
    }
    out
}

/// A position a host gave (UTF-16, as TypeScript counts), as a byte position of `source`; `None`
/// past its end.
pub fn byte_of(source: &str, utf16: u64) -> Option<u32> {
    let mut units = 0u64;
    for (byte, c) in source.char_indices() {
        if units == utf16 {
            return u32::try_from(byte).ok();
        }
        units += c.len_utf16() as u64;
        if units > utf16 {
            return None;
        }
    }
    (units == utf16)
        .then(|| u32::try_from(source.len()).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extra_of(source: &str) -> ClassExtra {
        let facts =
            crate::reader::read_held("c.ts", source.to_string(), &crate::reader::Matchers::none());
        facts.classes[0].extra.clone()
    }

    #[test]
    fn a_by_kind_matcher_is_asked_of_each_region_s_nodes_of_its_kinds_only() {
        let source = "export class Plain {\n  field = 1\n  m() { return f(2) }\n}\n";
        let tree = crate::ts_kinds::file_tree("c.ts", source).unwrap();
        let extra = extra_of(source);
        let (search, _) = HostSearch::of(
            &serde_json::json!({ "host": 0, "description": "d", "kinds": ["CallExpression"] }),
        )
        .unwrap()
        .unwrap();
        let asked = search.candidates(&tree, &[&extra], true).unwrap();
        let shown: Vec<&str> = asked.iter().map(|&i| tree.nodes[i].kind).collect();
        assert_eq!(shown, ["CallExpression"], "the literal `1` is never asked");
        search
            .set_matched(HashMap::from([(
                "c.ts".to_string(),
                HashSet::from([asked[0]]),
            )]))
            .unwrap();
        let found = search.found("c.ts", &tree, &extra, true).unwrap();
        assert_eq!(
            found,
            [Found {
                node: asked[0],
                comment: None
            }]
        );
        // A field initializer that is itself a call is tested first.
        let source = "export class C {\n  field = g()\n}\n";
        let tree = crate::ts_kinds::file_tree("c.ts", source).unwrap();
        let asked = search
            .candidates(&tree, &[&extra_of(source)], true)
            .unwrap();
        assert_eq!(asked.len(), 1);
        assert_eq!(tree.nodes[asked[0]].kind, "CallExpression");
    }

    #[test]
    fn a_trivia_matcher_is_asked_of_each_root_and_keeps_a_comment_once() {
        let source = "export class Trivia {\n  field =\n    // TODO: a real value\n    1\n}\n";
        let tree = crate::ts_kinds::file_tree("c.ts", source).unwrap();
        let extra = extra_of(source);
        let (search, _) = HostSearch::of(&serde_json::json!({
            "host": 0, "description": "d", "kinds": ["NumericLiteral"], "trivia": true,
        }))
        .unwrap()
        .unwrap();
        let asked = search.candidates(&tree, &[&extra], true).unwrap();
        // The initializer is the root and the literal: asked once.
        assert_eq!(asked.len(), 1);
        let comment = source.find("// TODO").unwrap() as u32;
        search
            .set_positions(HashMap::from([(
                "c.ts".to_string(),
                HashMap::from([(asked[0], vec![comment, comment])]),
            )]))
            .unwrap();
        let found = search.found("c.ts", &tree, &extra, true).unwrap();
        assert_eq!(
            found,
            [Found {
                node: asked[0],
                comment: Some(comment)
            }]
        );
    }

    #[test]
    fn a_comment_in_a_parameter_list_comes_last_and_once() {
        let source =
            "export class C {\n  m(/* TODO */ g = 1) {\n    // TODO body\n    return g\n  }\n}\n";
        let tree = crate::ts_kinds::file_tree("c.ts", source).unwrap();
        let extra = extra_of(source);
        let (search, _) = HostSearch::of(&serde_json::json!({
            "host": 0, "description": "d", "kinds": [], "trivia": true,
        }))
        .unwrap()
        .unwrap();
        let asked = search.candidates(&tree, &[&extra], true).unwrap();
        let param = source.find("/* TODO */").unwrap() as u32;
        let body = source.find("// TODO body").unwrap() as u32;
        // Every node naming the parameter's comment answers it, the body's comment by its statement.
        let mut answers: HashMap<usize, Vec<u32>> = HashMap::new();
        for &i in &asked {
            let n = &tree.nodes[i];
            if n.pos <= param && n.start > param {
                answers.entry(i).or_default().push(param);
            }
            if n.kind == "ReturnStatement" {
                answers.entry(i).or_default().push(body);
            }
        }
        search
            .set_positions(HashMap::from([("c.ts".to_string(), answers)]))
            .unwrap();
        let found: Vec<Option<u32>> = search
            .found("c.ts", &tree, &extra, true)
            .unwrap()
            .iter()
            .map(|f| f.comment)
            .collect();
        assert_eq!(found, [Some(body), Some(param)]);
    }

    #[test]
    fn a_plan_s_class_matcher_is_read_or_declined_by_name() {
        assert!(HostSearch::of(&serde_json::json!({ "chain": [] })).is_none());
        for bad in [
            serde_json::json!({ "host": 1, "kinds": [] }),
            serde_json::json!({ "host": 1 }),
            serde_json::json!({ "host": 1, "kinds": ["NoSuchKind"] }),
        ] {
            assert!(HostSearch::of(&bad).unwrap().is_err(), "{bad}");
        }
        assert!(
            HostSearch::of(&serde_json::json!({ "host": 1, "kinds": [], "trivia": true }))
                .unwrap()
                .is_ok()
        );
    }

    #[test]
    fn a_host_s_utf16_position_is_read_as_a_byte_position() {
        let source = "é😀x";
        assert_eq!(byte_of(source, 0), Some(0));
        assert_eq!(byte_of(source, 1), Some(2));
        assert_eq!(byte_of(source, 3), Some(6));
        assert_eq!(byte_of(source, 4), Some(7));
        assert_eq!(byte_of(source, 2), None, "inside a surrogate pair");
        assert_eq!(byte_of(source, 9), None);
    }

    /// A matcher's `matches` and its `matchedTriviaPositions` are each answered once: a second
    /// answer is refused, never merged.
    #[test]
    fn a_matcher_is_answered_once() {
        let search = HostSearch {
            id: 1,
            kinds: Vec::new(),
            trivia: false,
            matched: OnceLock::new(),
            positions: OnceLock::new(),
        };
        assert!(!search.answered());
        assert_eq!(search.set_matched(HashMap::new()), Ok(()));
        assert!(search.answered());
        let twice = Some("a matcher answered twice");
        assert_eq!(search.set_matched(HashMap::new()).err().as_deref(), twice);
        assert_eq!(search.set_positions(HashMap::new()), Ok(()));
        assert_eq!(search.set_positions(HashMap::new()).err().as_deref(), twice);
    }
}

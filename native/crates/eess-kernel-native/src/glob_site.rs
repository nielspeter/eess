//! `glob-site.ts`: the globs a rule declares, as a tree of `any`/`all` nodes over leaves (plan 0377).
//! A leaf is a declared glob (its text, its kind, its polarity, its base) and, once stamped, where in
//! the rule it sits and which call wrote it; an opaque leaf is a part of the rule whose globs cannot
//! be known. The tree is data: these functions build, negate and count it.
use serde::{Deserialize, Serialize};

/// `GlobKind`: what a glob is matched against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GlobKind {
    FilePath,
    ParentDir,
    ImportTarget,
    Specifier,
    Literal,
}

/// `GlobPosition`: where in a rule a glob sits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GlobPosition {
    Selector,
    Discovery,
    Condition,
    Exclusion,
}

impl GlobPosition {
    /// `isFaultPosition`: whether a glob that matches nothing here is a configuration fault (a
    /// selector or a discovery glob), not an answer (a condition or an exclusion).
    pub fn is_fault(self) -> bool {
        match self {
            GlobPosition::Selector | GlobPosition::Discovery => true,
            GlobPosition::Condition | GlobPosition::Exclusion => false,
        }
    }
}

/// `GlobBase`: the paths a glob was written against.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GlobBase {
    Absolute,
    TsconfigRelative,
    Normalized,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Polarity {
    Positive,
    Negative,
}

/// `DeclaredGlob`, and a `GlobSite` when `position` and `origin` are set (`stampGlobs`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leaf {
    pub glob: String,
    pub kind: GlobKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub polarity: Option<Polarity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<GlobBase>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<GlobPosition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Op {
    Any,
    All,
}

/// `OpaqueGlob`: `{ opaque: true }`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Opaque {
    pub opaque: OpaqueTrue,
}

/// The one value `opaque` holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "bool", into = "bool")]
pub struct OpaqueTrue;

impl TryFrom<bool> for OpaqueTrue {
    type Error = &'static str;
    fn try_from(b: bool) -> Result<Self, Self::Error> {
        if b {
            Ok(OpaqueTrue)
        } else {
            Err("an opaque leaf is `opaque: true`")
        }
    }
}

impl From<OpaqueTrue> for bool {
    fn from(_: OpaqueTrue) -> bool {
        true
    }
}

/// A child of a node: a node, an opaque leaf, or a glob.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Child {
    Node(Tree),
    Opaque(Opaque),
    Leaf(Leaf),
}

/// `GlobTree`
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tree {
    pub op: Op,
    pub children: Vec<Child>,
}

/// `OPAQUE`
pub const OPAQUE: Opaque = Opaque { opaque: OpaqueTrue };

impl Child {
    /// `isGlobNode`
    pub fn is_node(&self) -> bool {
        matches!(self, Child::Node(_))
    }
    /// `isOpaqueGlob`
    pub fn is_opaque(&self) -> bool {
        matches!(self, Child::Opaque(_))
    }
}

/// `countDeclaredGlobs`: the globs of the tree, opaque leaves not counted.
pub fn count_declared_globs(tree: &Tree) -> usize {
    tree.children
        .iter()
        .map(|c| match c {
            Child::Node(t) => count_declared_globs(t),
            Child::Opaque(_) => 0,
            Child::Leaf(_) => 1,
        })
        .sum()
}

/// `globAnyOf(globs, kind, base?)`
pub fn glob_any_of(globs: &[String], kind: GlobKind, base: Option<GlobBase>) -> Tree {
    Tree {
        op: Op::Any,
        children: globs
            .iter()
            .map(|glob| {
                Child::Leaf(Leaf {
                    glob: glob.clone(),
                    kind,
                    polarity: None,
                    base,
                    position: None,
                    origin: None,
                })
            })
            .collect(),
    }
}

/// `globNode(leaf)`: the leaf as a one-child `any` node.
pub fn glob_node(leaf: Leaf) -> Tree {
    Tree {
        op: Op::Any,
        children: vec![Child::Leaf(leaf)],
    }
}

/// `negateGlobs`: `any` and `all` swap at every node, and every glob's polarity flips (an absent
/// polarity is positive); an opaque leaf stays opaque.
pub fn negate_globs(tree: &Tree) -> Tree {
    Tree {
        op: match tree.op {
            Op::All => Op::Any,
            Op::Any => Op::All,
        },
        children: tree
            .children
            .iter()
            .map(|c| match c {
                Child::Node(t) => Child::Node(negate_globs(t)),
                Child::Opaque(o) => Child::Opaque(*o),
                Child::Leaf(l) => Child::Leaf(Leaf {
                    polarity: Some(match l.polarity {
                        None | Some(Polarity::Positive) => Polarity::Negative,
                        Some(Polarity::Negative) => Polarity::Positive,
                    }),
                    ..l.clone()
                }),
            })
            .collect(),
    }
}

/// `combineGlobs(op, inputs)`: a node over the inputs, an input with no tree read as opaque.
pub fn combine_globs(op: Op, inputs: Vec<Option<Tree>>) -> Tree {
    Tree {
        op,
        children: inputs
            .into_iter()
            .map(|t| t.map_or(Child::Opaque(OPAQUE), Child::Node))
            .collect(),
    }
}

/// `stampGlobs(declared, position, origin)`: every glob given its position and its origin.
pub fn stamp_globs(tree: &Tree, position: GlobPosition, origin: &dyn Fn(&Leaf) -> String) -> Tree {
    Tree {
        op: tree.op,
        children: tree
            .children
            .iter()
            .map(|c| match c {
                Child::Node(t) => Child::Node(stamp_globs(t, position, origin)),
                Child::Opaque(o) => Child::Opaque(*o),
                Child::Leaf(l) => Child::Leaf(Leaf {
                    position: Some(position),
                    origin: Some(origin(l)),
                    ..l.clone()
                }),
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An opaque leaf is `opaque: true` only: `false` is refused by name, never read as a leaf.
    #[test]
    fn an_opaque_leaf_that_is_not_true_is_refused() {
        assert_eq!(
            serde_json::from_str::<Opaque>(r#"{"opaque":true}"#).ok(),
            Some(Opaque { opaque: OpaqueTrue })
        );
        let refused = serde_json::from_str::<Opaque>(r#"{"opaque":false}"#)
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
        assert!(
            refused.starts_with("an opaque leaf is `opaque: true`"),
            "{refused}"
        );
    }

    #[test]
    fn negating_twice_gives_the_tree_back_with_explicit_polarity() {
        let tree = combine_globs(
            Op::All,
            vec![
                Some(glob_any_of(&["a".into()], GlobKind::FilePath, None)),
                None,
            ],
        );
        let twice = negate_globs(&negate_globs(&tree));
        assert_eq!(twice.op, Op::All);
        assert_eq!(count_declared_globs(&twice), 1);
        assert!(twice.children[1].is_opaque());
    }
}

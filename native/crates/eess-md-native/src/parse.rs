//! eess-md's `parseMarkdown` over the tree held as JSON: GFM with YAML front matter, and the choice
//! between the front-matter and the plain reading of a document.
use markdown::mdast::Node;
use markdown::{ParseOptions, to_mdast};
use serde_json::{Value, json};

use crate::front_matter;
use crate::model::NotRead;

fn mdast(text: &str, options: &ParseOptions) -> Option<Node> {
    to_mdast(text, options).ok()
}

fn value_of(node: Option<Node>) -> Value {
    node.map_or(json!({ "type": "root", "children": [] }), |node| {
        crate::node_json(&node)
    })
}

/// A document as it was read: its tree, and why a line-1 `---` block was not read as front matter.
pub struct Parsed {
    pub root: Value,
    /// `frontMatterNotRead`
    pub not_read: Option<NotRead>,
}

/// `parseFresh`: a line-1 `---` block is front matter only if it is a YAML mapping that holds
/// nothing a Markdown reader checks; otherwise the whole document is read as Markdown.
pub fn parse_full(text: &str) -> Parsed {
    let (picked, not_read) = picked(text);
    let mut root = value_of(picked);
    crate::adapt::adapt(&mut root, text);
    Parsed { root, not_read }
}

/// The reading eess-md picks, as parsed, and why a line-1 `---` block was not read as front matter.
fn picked(text: &str) -> (Option<Node>, Option<NotRead>) {
    let mut picked = mdast(text, &front_matter::options(text, true));
    let mut not_read = None;
    if let Some(block) = picked.as_ref().and_then(front_matter::block)
        && front_matter::plain_reading_needed(block)
    {
        let whole = mdast(text, &front_matter::options(text, false));
        let because = match &whole {
            Some(whole) => front_matter::not_front_matter_because(block, whole),
            None => front_matter::yaml_refusal_at(&block.value, Some(front_matter::lines(block).0)),
        };
        if let Some(because) = because {
            not_read = Some(NotRead {
                because,
                last_line: front_matter::lines(block).1 as u64,
            });
            picked = whole;
        }
    }
    (picked, not_read)
}

/// The tree alone.
pub fn parse(text: &str) -> Value {
    parse_full(text).root
}

/// A document's tree as [`parse`] gives it: the parser's own tree with the adapter's steps
/// (`handoff::tree::adapted`), or, where those leave it to the value's way, the value (finding
/// 4620: the same fields, without building the value; finding 4278 measured the typed trees of
/// both readings at 15 bytes per byte of text, the value at 81).
pub enum Tree {
    Typed(Node),
    Value(Value),
}

/// `$body` with `$root` bound to a [`Tree`]'s root, typed or the value: a reader written over
/// `handoff::tree::MdNode` reads both alike (finding 4622).
#[macro_export]
macro_rules! with_root {
    ($tree:expr, |$root:ident| $body:expr) => {
        match $tree {
            $crate::parse::Tree::Typed($root) => $body,
            $crate::parse::Tree::Value($root) => $body,
        }
    };
}
pub use crate::with_root;

/// [`parse`]'s tree, read as [`Tree`].
pub fn tree(text: &str) -> Tree {
    if let Some(mut node) = picked(text).0
        && crate::handoff::tree::adapted(&mut node, text)
    {
        return Tree::Typed(node);
    }
    Tree::Value(parse(text))
}

#[cfg(test)]
mod tests {
    use super::parse;
    use serde_json::{Value, json};

    /// The root's lists: whether each is ordered, and its items' children's types.
    fn lists(text: &str) -> Value {
        let root = parse(text);
        let shape = |list: &Value| {
            let items = list["children"].as_array().map_or(Vec::new(), |items| {
                items
                    .iter()
                    .map(|item| {
                        json!(item["children"].as_array().map_or(Vec::new(), |c| {
                            c.iter().map(|n| n["type"].clone()).collect()
                        }))
                    })
                    .collect()
            });
            json!([list["type"], list["ordered"], items])
        };
        json!(
            root["children"]
                .as_array()
                .map_or(Vec::new(), |c| c.iter().map(shape).collect())
        )
    }

    /// Finding 6077: an ordered item holding a fence never closed, then a bullet at the item's
    /// indent or less, panicked the parser (`mismatched (non-jsx): ListOrdered / ListUnordered`, the
    /// vendored crate's patch 10). Each is micromark's tree: the ordered list, then the bullet list.
    #[test]
    fn a_fence_left_open_in_an_ordered_item_before_a_bullet_ends_with_the_item() {
        assert_eq!(
            lists("1. Run:\n   ```sh\n   npm test\n- see `missing.ts:1`\n"),
            json!([
                ["list", true, [["paragraph", "code"]]],
                ["list", false, [["paragraph"]]]
            ])
        );
        for text in [
            "1. ```\n  - see `missing.ts:1`\n",
            "1. ```\n  - ````a`b `missing.ts:1`\n",
        ] {
            assert_eq!(
                lists(text),
                json!([["list", true, [["code"]]], ["list", false, [["paragraph"]]]]),
                "{text}"
            );
        }
        // Two items of one list, the first one's fence left open, stay one list (they nested).
        assert_eq!(
            lists("- a\n  ```\n  x\n- see `missing.ts:1`\n"),
            json!([["list", false, [["paragraph", "code"], ["paragraph"]]]])
        );
    }
}

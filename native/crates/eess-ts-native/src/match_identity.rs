//! What a baseline knows a finding by (`ArchViolation.identity`), where eess-ts names it from the
//! code around the finding: `identifyMatches` (`conditions/match-identity.ts`) for a body
//! condition's matches, and `identityName` (`core/metric-violation.ts`) for a metric.
use std::collections::HashMap;

use crate::rest::FrameSpan;

/// How many matches this run gave no identity because this engine cannot name the node eess-ts
/// names them by (finding 3925): a baseline would key them otherwise, so a run that writes or
/// applies one is declined while this is not zero.
pub static UNNAMED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Each file's walk as ts-morph's, rebuilt once per text: `None` where this engine declines the
/// file. Built from the text the project holds (`source`), as eess-ts names a match from its
/// in-memory project: a project built by hand has no file on disk, and a file written again
/// after the project read it is judged as the project holds it. Keyed by the path and that
/// text, so another text at the same path is walked again.
fn tree_of(path: &str, source: &str) -> Option<std::sync::Arc<crate::ts_kinds::Tree>> {
    type Built = Option<std::sync::Arc<crate::ts_kinds::Tree>>;
    type Cache = std::sync::Mutex<HashMap<String, (String, Built)>>;
    static TREES: std::sync::OnceLock<Cache> = std::sync::OnceLock::new();
    let trees = TREES.get_or_init(Default::default);
    if let Some(known) = trees.lock().ok().and_then(|t| {
        t.get(path)
            .filter(|(text, _)| text == source)
            .map(|(_, b)| b.clone())
    }) {
        return known;
    }
    let built = crate::ts_kinds::file_tree(path, source)
        .ok()
        .map(std::sync::Arc::new);
    if let Ok(mut t) = trees.lock() {
        // Shared by every run and handle of the process, and each entry holds a file's text and
        // walk: bounded, so a host that judges project after project does not keep them all
        // (finding 4164). Keyed by path and text, so sharing gives each run its own file's walk.
        if t.len() >= TREES_AT_MOST {
            t.clear();
        }
        t.insert(path.to_string(), (source.to_string(), built.clone()));
    }
    built
}

/// The walk of a file as the project holds it, shared with the identities' walks: `None` where
/// this engine does not rebuild the file.
pub(crate) fn walk(path: &str, source: &str) -> Option<std::sync::Arc<crate::ts_kinds::Tree>> {
    tree_of(path, source)
}

/// How many files' walks [`tree_of`] keeps before it starts again.
const TREES_AT_MOST: usize = 4096;

/// `getElementName` of the node a broad match (`expression()`) of this span is: of the nodes
/// sharing the span, the last the walk visits. `None` where the file is not rebuilt or no node
/// has the span.
pub(crate) fn broad_match_name(path: &str, source: &str, start: u32, end: u32) -> Option<String> {
    let tree = tree_of(path, source)?;
    tree.deepest_at(start, end).map(|i| tree.element_name(i))
}

/// The spans of the file walk's innermost nodes under the node of this span whose text holds
/// (`findMatchesBroad` from it), in walk order; `None` where the file is not rebuilt.
pub(crate) fn innermost_spans(
    path: &str,
    source: &str,
    start: u32,
    end: u32,
    holds: &dyn Fn(&str) -> bool,
) -> Option<Vec<(u32, u32)>> {
    let tree = tree_of(path, source)?;
    Some(
        tree.innermost_under(start, end, holds)
            .into_iter()
            .map(|i| (tree.nodes[i].start, tree.nodes[i].end))
            .collect(),
    )
}

/// `getElementName` of the node a broad match is: the node of its span, unless the span is none
/// this engine can tell.
pub(crate) fn matched_node_name(
    path: &str,
    source: &str,
    start: u32,
    end: u32,
    node: crate::reader::MatchedNode,
) -> Option<String> {
    match node {
        crate::reader::MatchedNode::Own => broad_match_name(path, source, start, end),
        crate::reader::MatchedNode::Unknown => None,
    }
}

/// `getElementName` of the `PropertyAssignment` a `property()` match is.
pub(crate) fn property_match_name(
    path: &str,
    source: &str,
    start: u32,
    end: u32,
) -> Option<String> {
    let tree = tree_of(path, source)?;
    tree.of_kind_at("PropertyAssignment", start, end)
        .map(|i| tree.element_name(i))
}

/// `getElementName` of the node a comment starting at `comment` is trivia of, in a search of the
/// whole file (`searchModuleBody`: the source file and every node in it).
pub(crate) fn comment_owner_name(path: &str, source: &str, comment: u32) -> Option<String> {
    let tree = tree_of(path, source)?;
    tree.trivia_owner(comment, None)
        .map(|i| tree.element_name(i))
}

/// Whether the node a comment is trivia of in the whole file lies in a class member's parameter
/// list (its parens, the list, a parameter): the class search reads those from the parens and the
/// lists, which come first in the walk too (`parameterListComments`), so that node is the one.
pub(crate) fn in_parameter_list(path: &str, source: &str, comment: u32) -> bool {
    let Some(tree) = tree_of(path, source) else {
        return false;
    };
    let Some(owner) = tree.trivia_owner(comment, None) else {
        return false;
    };
    const MEMBERS: [&str; 4] = [
        "Constructor",
        "MethodDeclaration",
        "GetAccessor",
        "SetAccessor",
    ];
    if MEMBERS.contains(&tree.nodes[owner].kind) {
        return false;
    }
    let mut at = Some(owner);
    while let Some(i) = at {
        let kind = tree.nodes[i].kind;
        if MEMBERS.contains(&kind) {
            return true;
        }
        if matches!(
            kind,
            "Block" | "ArrowFunction" | "FunctionExpression" | "Decorator"
        ) {
            return false;
        }
        at = tree.nodes[i].parent;
    }
    false
}

/// `getElementName` of the node a comment is trivia of in a search from a narrower root (a
/// statement, a function's own node, a member body, an initializer, a call's argument or a
/// callback's body), the root given by its span (`start`, `end`). `triviaMatches` visits the root
/// first and then its descendants, the first to hold the comment winning:
/// - the root, when its own leading or trailing ranges hold the comment;
/// - else the first node of the walk that holds it, which lies in the root: no node the walk
///   visits before the root can hold a comment after the root's first token and before its end
///   (an ancestor's leading trivia ends before the root's first token and its trailing trivia
///   starts after the root's end; a node before the root ends before the root's first token, and
///   its trailing trivia stops at that token).
///
/// A comment whose first holder in the walk lies outside the root, a root that is no node of the
/// walk, and a file the walk does not rebuild are not named.
pub(crate) fn comment_name_from_root(
    path: &str,
    source: &str,
    comment: u32,
    start: u32,
    end: u32,
) -> Option<String> {
    let tree = tree_of(path, source)?;
    let root = tree.root_at(start, end)?;
    let owner = tree.trivia_owner(comment, Some(root))?;
    tree.is_under(root, owner).then(|| tree.element_name(owner))
}

/// `getElementName` of a search root that is a match itself (an argument, a concise callback
/// body), by its span; `None` where it is no node of the walk.
pub(crate) fn root_name(path: &str, source: &str, start: u32, end: u32) -> Option<String> {
    let tree = tree_of(path, source)?;
    tree.root_at(start, end).map(|i| tree.element_name(i))
}

/// `enclosingScopeName` of a node spanning `[start, end)`: the names of the declarations around
/// it, outermost first, up to the first top-level one; `None` when no named declaration encloses
/// it. A frame with the node's own span is the node, not around it.
pub(crate) fn scope_around(frames: &[FrameSpan], start: u32, end: u32) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for frame in frames
        .iter()
        .rev()
        .filter(|f| f.start <= start && end <= f.end && (f.start, f.end) != (start, end))
    {
        if let Some(name) = &frame.name {
            parts.insert(0, name);
        }
        if frame.top {
            break;
        }
    }
    (!parts.is_empty()).then(|| parts.join("."))
}

/// `identityName`: a metric subject's own name, prefixed by the scope around it unless it
/// already carries it (`Repo.save` under `Repo`).
pub(crate) fn metric_name(own: &str, scope: Option<&str>) -> String {
    match scope {
        Some(scope)
            if !(own.starts_with(&format!("{scope}.")) || own.ends_with(&format!(".{scope}"))) =>
        {
            format!("{scope}.{own}")
        }
        _ => own.to_string(),
    }
}

/// What kind of node a matcher's match is, by the match's rank: the kind `getElementName` names a
/// match by when no declaration encloses it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NodeKind {
    Call,
    /// A property access (`a.b`, `this.#x`, a dotted name in a heritage clause or a JSX tag).
    Access,
    New,
    Jsx,
    JsxText,
    TypeAssertion,
    NonNull,
    /// `expression()`'s innermost node: its kind is read off the file's walk.
    Broad,
    /// A `property()` match: a `PropertyAssignment`, named off the file's walk.
    Property,
    /// A `comment()` match: named by the node it is trivia of, off the file's walk.
    Comment,
    /// A kind this engine does not tell apart: a matcher supplied as data.
    Unknown,
}

impl NodeKind {
    pub(crate) fn of_fn(matcher: &crate::functions::FnMatcher) -> NodeKind {
        use crate::functions::FnMatcher;
        match matcher {
            FnMatcher::Call(_) => NodeKind::Call,
            FnMatcher::Access(_) => NodeKind::Access,
            FnMatcher::New(_) => NodeKind::New,
            FnMatcher::JsxElement(_) => NodeKind::Jsx,
            FnMatcher::JsxText => NodeKind::JsxText,
            FnMatcher::TypeAssertion { .. } => NodeKind::TypeAssertion,
            FnMatcher::NonNull => NodeKind::NonNull,
            FnMatcher::Expression(..) => NodeKind::Broad,
            FnMatcher::Property(..) => NodeKind::Property,
            FnMatcher::Comment(_) => NodeKind::Comment,
        }
    }
    pub(crate) fn of_builtin(builtin: &crate::rest::Builtin) -> NodeKind {
        use crate::rest::Builtin;
        match builtin {
            Builtin::Call(_) => NodeKind::Call,
            Builtin::Access(_) => NodeKind::Access,
            Builtin::New(_) => NodeKind::New,
            Builtin::JsxElement(_) => NodeKind::Jsx,
            Builtin::JsxText => NodeKind::JsxText,
            Builtin::TypeAssertion { .. } => NodeKind::TypeAssertion,
            Builtin::NonNull => NodeKind::NonNull,
            Builtin::Expression(..) => NodeKind::Broad,
            Builtin::Property { .. } => NodeKind::Property,
            Builtin::Comment(_) => NodeKind::Comment,
        }
    }
    /// The TypeScript kind of a match of this rank (the reader records the rank per node seen).
    pub(crate) fn name(self, rank: u8) -> Option<&'static str> {
        Some(match (self, rank) {
            (NodeKind::Call, _) => "CallExpression",
            (NodeKind::Access, _) => "PropertyAccessExpression",
            (NodeKind::New, _) => "NewExpression",
            (NodeKind::Jsx, 0) => "JsxElement",
            (NodeKind::Jsx, _) => "JsxSelfClosingElement",
            (NodeKind::JsxText, 0) => "JsxText",
            (NodeKind::JsxText, _) => "JsxExpression",
            (NodeKind::TypeAssertion, 0) => "AsExpression",
            (NodeKind::TypeAssertion, _) => "TypeAssertionExpression",
            (NodeKind::NonNull, _) => "NonNullExpression",
            (NodeKind::Broad | NodeKind::Property | NodeKind::Comment | NodeKind::Unknown, _) => {
                return None;
            }
        })
    }
}

/// `identifyMatches(kind, file, nodes, description)`, one match at a time in the order they are
/// reported: `<kind>::<file>::<name>::<description>#<n>`, numbered within each name.
pub(crate) struct Identities<'a> {
    kind: &'static str,
    file: &'a str,
    description: &'a str,
    ordinals: HashMap<String, u32>,
}

impl<'a> Identities<'a> {
    pub(crate) fn new(kind: &'static str, file: &'a str, description: &'a str) -> Self {
        Identities {
            kind,
            file,
            description,
            ordinals: HashMap::new(),
        }
    }

    /// The next match's identity. `name` is `getElementName` of the matched node: the scope around
    /// it, or its kind where nothing encloses it; `None` when this engine cannot name it, and then
    /// the match takes no identity and no number.
    pub(crate) fn next(&mut self, name: Option<&str>) -> Option<String> {
        let Some(name) = name else {
            UNNAMED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            return None;
        };
        let ordinal = self.ordinals.entry(name.to_string()).or_insert(0);
        *ordinal += 1;
        Some(format!(
            "{}::{}::{name}::{}#{ordinal}",
            self.kind, self.file, self.description
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(start: u32, end: u32, name: Option<&str>, top: bool) -> FrameSpan {
        FrameSpan {
            start,
            end,
            name: name.map(str::to_string),
            top,
        }
    }

    /// A comment after a U+2028 or U+2029 line break is owned as after a `\n`. Before finding 5023
    /// the leading-trivia scan stepped one byte into the three-byte break and the slice after it
    /// aborted the process.
    #[test]
    fn a_comment_after_a_unicode_line_break_has_an_owner() {
        let named = |line_break: &str| {
            let source = format!("foo();{line_break}// TODO x\nfunction bar() {{}}\n");
            let at = source.find("// TODO").unwrap() as u32;
            comment_owner_name("/no/such/folder/b.ts", &source, at)
        };
        let plain = named("\n");
        assert!(plain.is_some());
        assert_eq!(named("\u{2028}"), plain);
        assert_eq!(named("\u{2029}"), plain);
    }

    /// A project built by hand holds files no disk does, and a file on disk may be written again
    /// after the project read it: a match is named from the text the project holds (finding 4674,
    /// eess-ts's `identifyMatches` over its in-memory project).
    #[test]
    fn a_match_is_named_from_the_text_the_project_holds_not_the_disk() {
        let source = "export class C { delta }\n";
        let at = source.find("delta").unwrap() as u32;
        let held = "/no/such/folder/a.ts";
        assert_eq!(
            broad_match_name(held, source, at, at + 5).as_deref(),
            Some("C.delta")
        );
        // The same path with another text is walked again.
        let other = "export class D { delta }\n";
        assert_eq!(
            broad_match_name(held, other, at, at + 5).as_deref(),
            Some("D.delta")
        );
    }

    #[test]
    fn a_scope_is_the_declarations_around_up_to_the_top_level_one() {
        let frames = [
            frame(0, 100, Some("Outer"), true),
            frame(10, 90, Some("method"), false),
            frame(20, 30, None, false),
        ];
        assert_eq!(
            scope_around(&frames, 22, 25).as_deref(),
            Some("Outer.method")
        );
        assert_eq!(scope_around(&frames, 10, 90).as_deref(), Some("Outer"));
        assert_eq!(scope_around(&frames, 200, 210), None);
    }

    #[test]
    fn a_metric_name_is_prefixed_unless_it_carries_its_scope() {
        assert_eq!(metric_name("build", Some("makeBeta")), "makeBeta.build");
        assert_eq!(metric_name("Repo.save", Some("Repo")), "Repo.save");
        assert_eq!(metric_name("save", Some("save")), "save.save");
        assert_eq!(metric_name("takesFive", None), "takesFive");
    }

    #[test]
    fn matches_are_numbered_within_their_name() {
        let mut ids = Identities::new("module-body", "/p/a.ts", "call to 'eval'");
        assert_eq!(
            ids.next(Some("run")).as_deref(),
            Some("module-body::/p/a.ts::run::call to 'eval'#1")
        );
        assert_eq!(ids.next(None), None);
        assert_eq!(
            ids.next(Some("CallExpression")).as_deref(),
            Some("module-body::/p/a.ts::CallExpression::call to 'eval'#1")
        );
        assert_eq!(
            ids.next(Some("run")).as_deref(),
            Some("module-body::/p/a.ts::run::call to 'eval'#2")
        );
    }
}

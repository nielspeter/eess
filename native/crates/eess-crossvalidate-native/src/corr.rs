//! The kernel's `correspondence(...).should().beComplete({ direction })`, by key.
use eess_kernel::collect_result::{CollectResult, with_source_empty};
use eess_kernel::notes::Looked;
use eess_kernel::terminal::{self, TerminalRule};
use eess_kernel::{Session, Violation};

use crate::preset::receipt;

pub struct Item {
    pub key: String,
    /// `identify(element)`
    pub name: String,
    pub file: Option<String>,
    pub line: Option<u64>,
}

pub struct Side {
    pub label: String,
    pub items: Vec<Item>,
    pub source_empty: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Direction {
    LeftToRight,
    RightToLeft,
    Both,
}

impl Direction {
    /// The direction a binding's `completeness` names, `default` when it is absent. The kernel's
    /// `completeness()` tests only `!== 'right-to-left'` and `!== 'left-to-right'`, so any other
    /// text is both directions (finding 5007).
    pub fn of(name: Option<&str>, default: Direction) -> Self {
        match name {
            None => default,
            Some("left-to-right") => Self::LeftToRight,
            Some("right-to-left") => Self::RightToLeft,
            Some(_) => Self::Both,
        }
    }
}

/// `violationFor`'s keys (`correspondence.ts`), in its order: `ruleId` and `codeFrame` written
/// whatever their value (finding 4596).
const VIOLATION_FOR: [&str; 7] = [
    "rule",
    "ruleId",
    "element",
    "file",
    "line",
    "message",
    "codeFrame",
];

fn violation(item: &Item, message: String, rule_id: Option<&str>) -> Violation {
    crate::preset::shaped(
        Violation {
            rule: "correspondence".to_string(),
            rule_id: rule_id.map(str::to_string),
            element: item.name.clone(),
            file: item
                .file
                .clone()
                .unwrap_or_else(|| "<selection>".to_string()),
            line: crate::numbers::line(item.line.unwrap_or(0)),
            message,
            ..Violation::default()
        },
        &VIOLATION_FOR,
    )
}

/// `CorrespondenceBuilder.collectViolations()` for one `beComplete`.
pub fn collect(
    left: &Side,
    right: &Side,
    direction: Direction,
    rule_id: Option<&str>,
    suggest_left: Option<&str>,
) -> CollectResult {
    let keys = |s: &Side| s.items.iter().map(|i| i.key.clone()).collect::<Vec<_>>();
    let matched = eess_kernel::matching::match_selections(&keys(left), &keys(right));
    let mut out = Vec::new();
    if direction != Direction::RightToLeft {
        let extra = suggest_left.map_or(String::new(), |s| format!("\n  {s}"));
        for &i in &matched.left_unmatched {
            let item = &left.items[i];
            out.push(violation(
                item,
                format!(
                    "{} \"{}\" has no matching {}{extra}",
                    left.label, item.name, right.label
                ),
                rule_id,
            ));
        }
        for &i in &matched.left_ambiguous {
            let item = &left.items[i];
            out.push(violation(
                item,
                format!(
                    "{} \"{}\" matches multiple {}s — the correspondence is ambiguous",
                    left.label, item.name, right.label
                ),
                rule_id,
            ));
        }
    }
    if direction != Direction::LeftToRight {
        for &i in &matched.right_unmatched {
            let item = &right.items[i];
            out.push(violation(
                item,
                format!(
                    "{} \"{}\" has no matching {}",
                    right.label, item.name, left.label
                ),
                rule_id,
            ));
        }
    }
    let examined = (if direction == Direction::RightToLeft {
        0
    } else {
        left.items.len()
    }) + (if direction == Direction::LeftToRight {
        0
    } else {
        right.items.len()
    });
    let sides = [left, right].map(|side| (side.label.as_str(), side.items.len()));
    let looked = Looked::at_part(("correspondence", rule_id), examined, None, "").of_sides(sides);
    with_source_empty(
        left.source_empty || right.source_empty,
        receipt(out, looked),
    )
}

/// `.rule({ id, because }).violations()` on a correspondence, with an optional `.expectNonEmpty()`.
#[expect(
    clippy::too_many_arguments,
    reason = "the arguments of eess's correspondence check, one for one"
)]
pub fn violations(
    left: &Side,
    right: &Side,
    direction: Direction,
    id: &str,
    because: Option<&str>,
    expect_empty: Option<bool>,
    suggest_left: Option<&str>,
    io: &mut Session,
) -> CollectResult {
    let rule = TerminalRule {
        description: id.to_string(),
        id: Some(id.to_string()),
        reason: because.map(str::to_string),
        expect_empty,
        asserts_cardinality: true,
        ..TerminalRule::default()
    };
    terminal::violations(
        io,
        &rule,
        collect(left, right, direction, Some(id), suggest_left),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `completeness()` (`packages/core/src/correspondence.ts`) checks each direction with `!==`, so
    /// a value that is neither one is both (finding 5007); an absent one is the binding's default.
    #[test]
    fn a_completeness_that_names_neither_direction_is_both() {
        let of = |name| Direction::of(name, Direction::LeftToRight);
        assert!(matches!(of(None), Direction::LeftToRight));
        assert!(matches!(of(Some("left-to-right")), Direction::LeftToRight));
        assert!(matches!(of(Some("right-to-left")), Direction::RightToLeft));
        assert!(matches!(of(Some("both")), Direction::Both));
        assert!(matches!(of(Some("Both")), Direction::Both));
        assert!(matches!(of(Some("")), Direction::Both));
    }

    /// Each side says how many it holds, the one that the direction does not ask about too: that is the one that falls unseen.
    #[test]
    fn a_binding_of_two_sides_says_how_many_each_holds() {
        let side = |label: &str, keys: &[&str]| Side {
            label: label.to_owned(),
            items: keys
                .iter()
                .map(|key| Item {
                    key: (*key).to_owned(),
                    name: (*key).to_owned(),
                    file: None,
                    line: None,
                })
                .collect(),
            source_empty: false,
        };
        let (left, right) = (side("citation", &["a"]), side("test", &["a", "b", "c"]));
        let of = |direction| {
            let receipt = collect(&left, &right, direction, Some("x/y"), None);
            assert!(receipt.violations.is_empty() || direction != Direction::LeftToRight);
            let evidence = receipt.evidence.unwrap();
            let looked = serde_json::json!(evidence.looked);
            assert_eq!(looked[0]["examined"], evidence.examined);
            looked
        };
        let entry = |examined: u32| {
            serde_json::json!([{ "rule": "correspondence", "ruleId": "x/y", "examined": examined, "unit": "subjects",
                "sides": [{ "label": "citation", "count": 1 }, { "label": "test", "count": 3 }] }])
        };
        assert_eq!(of(Direction::LeftToRight), entry(1));
        assert_eq!(of(Direction::Both), entry(4));
    }
}

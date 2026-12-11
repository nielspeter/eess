//! `unique-by.ts`: the members of a selection that share a key, each told of the others.
use std::collections::HashMap;

/// `byLocation`: runs of digits compare as numbers, the rest by unit.
fn by_location(a: &str, b: &str) -> std::cmp::Ordering {
    fn parts(s: &str) -> Vec<Vec<u16>> {
        let mut out: Vec<Vec<u16>> = Vec::new();
        let mut digit = None;
        for c in s.encode_utf16() {
            let d = (48..=57).contains(&c);
            if digit == Some(d) {
                if let Some(last) = out.last_mut() {
                    last.push(c);
                }
            } else {
                out.push(vec![c]);
                digit = Some(d);
            }
        }
        out
    }
    /// A run of digits without its leading zeros.
    fn value(n: &[u16]) -> &[u16] {
        n.iter().position(|c| *c != 48).map_or(&[], |at| &n[at..])
    }
    let (pa, pb) = (parts(a), parts(b));
    for (x, y) in pa.iter().zip(&pb) {
        if x == y {
            continue;
        }
        if (48..=57).contains(&x[0]) && (48..=57).contains(&y[0]) {
            // eess keeps one zero of a run of zeros (`/^0+(?=\d)/`); stripping them all orders
            // the same: an empty run is shorter than any other, as `0` is smaller.
            // As numbers: the longer is larger, then digit by digit; equal numbers fall through.
            let (vx, vy) = (value(x), value(y));
            let as_numbers = vx.len().cmp(&vy.len()).then_with(|| vx.cmp(vy));
            if as_numbers.is_ne() {
                return as_numbers;
            }
        }
        // `x < y ? -1 : 1`: the two differ here.
        return x.cmp(y);
    }
    // Every part both have is equal, so one text begins the other (or they are the same): eess's
    // length test and its comparison of the texts both put the shorter first.
    pa.len().cmp(&pb.len())
}

/// `uniqueByCondition(...).evaluate`: `key`, `name` and `at` per element; the message per member of
/// a group of two or more, in the order the groups first appear.
pub fn unique_by<T>(
    elements: &[T],
    key: impl Fn(&T) -> String,
    name: impl Fn(&T) -> String,
    at: impl Fn(&T) -> String,
    what: &str,
    why: Option<&str>,
) -> Vec<(usize, String)> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, e) in elements.iter().enumerate() {
        let k = key(e);
        match groups.get_mut(&k) {
            Some(g) => g.push(i),
            None => {
                groups.insert(k.clone(), vec![i]);
                order.push(k);
            }
        }
    }
    let tail = why.map_or(String::new(), |w| format!("; {w}"));
    let mut out = Vec::new();
    for k in &order {
        let group = &groups[k];
        if group.len() < 2 {
            continue;
        }
        for &i in group {
            let mut others: Vec<String> = group
                .iter()
                .filter(|j| **j != i)
                .map(|j| at(&elements[*j]))
                .collect();
            others.sort_by(|a, b| by_location(a, b));
            let listed = others
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            let more = if others.len() > 10 {
                format!(" and {} more", others.len() - 10)
            } else {
                String::new()
            };
            let count = format!(
                "{} other{}",
                others.len(),
                if others.len() == 1 { "" } else { "s" }
            );
            out.push((
                i,
                format!(
                    "{} has the same {what} as {count}: {listed}{more}{tail}",
                    name(&elements[i])
                ),
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::unique_by;

    /// eess's answers (`tests/eess_pool/record.mjs`, `uniqueByCondition` of eess-main's
    /// packages/core): groups alone, of two, three, eleven and twelve, interleaved, with and without
    /// a reason, and every pair of a set of locations listed in `byLocation`'s order.
    #[test]
    fn groups_are_reported_as_eess_reports_them() {
        let doc: serde_json::Value =
            serde_json::from_str(include_str!("../tests/eess_pool/unique_by.json")).unwrap();
        assert_eq!(doc["schema"], "eess-pool-answers/1");
        let mut wrong = Vec::new();
        let groups = doc["uniqueBy"].as_array().unwrap();
        for group in groups {
            let elements: Vec<[String; 3]> =
                serde_json::from_value(group["elements"].clone()).unwrap();
            let eess: Vec<(usize, String)> =
                serde_json::from_value(group["answer"].clone()).unwrap();
            let native = unique_by(
                &elements,
                |e| e[0].clone(),
                |e| e[1].clone(),
                |e| e[2].clone(),
                group["what"].as_str().unwrap(),
                group["why"].as_str(),
            );
            if native != eess {
                wrong.push(format!(
                    "{elements:?}:\n eess   {eess:?}\n native {native:?}"
                ));
            }
        }
        assert!(groups.len() > 250, "{} groups judged", groups.len());
        assert!(
            wrong.is_empty(),
            "{} differ from eess:\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    }
}

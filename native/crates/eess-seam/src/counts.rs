//! The denominator (finding 5956, step 14, decision D1): what a host process asked of the native
//! engines and what it did itself, counted where the host says, and written as the count file the
//! proofs read (finding 4880). A host counts only when asked to (Node: `EESS_NATIVE_COUNTS=1`), so a
//! run that does not ask pays nothing.
//!
//! Its text is what core's JavaScript wrote before the counting moved here, byte for byte:
//! `JSON.stringify` of `{pid, thread, argv, dialects, javascript, host, reported}`, each table an
//! `Object.fromEntries` of a `Map` (the keys in the order first counted, but any that is an array
//! index first, ascending, as an object holds them). Every text is kept as the host's UTF-16 units, so
//! a half of a surrogate pair is written as `JSON.stringify` writes it (`\udxxx`).

/// One text, as the host's UTF-16 code units.
pub type Units = Vec<u16>;

/// What a count is of: the table it goes into (`count(kind, what)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A rule the native engine judged, by its dialect's tally (`what`).
    Judged,
    /// Work the JavaScript engine still did, by what.
    Javascript,
    /// Work the host did that is no engine of eess's (a third-party package), by what.
    Host,
    /// A terminal or report the native kernel answered, by what (finding 4285).
    Reported,
}

impl Kind {
    /// The kind a host names, if it is one.
    pub fn named(name: &str) -> Option<Kind> {
        match name {
            "judged" => Some(Kind::Judged),
            "javascript" => Some(Kind::Javascript),
            "host" => Some(Kind::Host),
            "reported" => Some(Kind::Reported),
            _ => None,
        }
    }
}

/// How long a decline's detail is in its key, in UTF-16 units (`detail.slice(0, 120)`).
const DETAIL_UNITS: usize = 120;

/// Counts by key, in the order each key was first counted.
#[derive(Debug, Default)]
struct Table(Vec<(Units, u64)>);

impl Table {
    fn add(&mut self, key: &[u16]) {
        match self.0.iter_mut().find(|(k, _)| k == key) {
            Some((_, n)) => *n += 1,
            None => self.0.push((key.to_vec(), 1)),
        }
    }

    fn write(&self, out: &mut String) {
        write_object(out, &self.0, |out, n| out.push_str(&n.to_string()));
    }
}

/// One dialect's tally: rules judged, and declined by reason.
#[derive(Debug, Default)]
struct Tally {
    judged: u64,
    declined: Table,
}

/// One host thread's counts.
#[derive(Debug, Default)]
pub struct Counts {
    dialects: Vec<(Units, Tally)>,
    javascript: Table,
    host: Table,
    reported: Table,
}

impl Counts {
    fn tally(&mut self, dialect: &[u16]) -> &mut Tally {
        let at = match self.dialects.iter().position(|(d, _)| d == dialect) {
            Some(at) => at,
            None => {
                self.dialects.push((dialect.to_vec(), Tally::default()));
                self.dialects.len() - 1
            }
        };
        &mut self.dialects[at].1
    }

    /// One more of `what`, of `kind`.
    pub fn count(&mut self, kind: Kind, what: &[u16]) {
        match kind {
            Kind::Judged => self.tally(what).judged += 1,
            Kind::Javascript => self.javascript.add(what),
            Kind::Host => self.host.add(what),
            Kind::Reported => self.reported.add(what),
        }
    }

    /// A rule `dialect`'s tally declined: counted by `reason` and the first line of `detail`, at most
    /// 120 units of it (`` `${reason}: ${detail.split('\n')[0].slice(0, 120)}` ``).
    pub fn declined(&mut self, dialect: &[u16], reason: &[u16], detail: &[u16]) {
        let line = detail
            .split(|&u| u == u16::from(b'\n'))
            .next()
            .unwrap_or(&[]);
        let mut key = reason.to_vec();
        key.extend(": ".encode_utf16());
        key.extend(line.iter().take(DETAIL_UNITS));
        self.tally(dialect).declined.add(&key);
    }

    /// The count file's text, its line break included: `pid`, `thread` and `argv` are the host's.
    pub fn written(&self, pid: u32, thread: i64, argv: &[Units]) -> String {
        let mut out = format!("{{\"pid\":{pid},\"thread\":{thread},\"argv\":[");
        for (i, arg) in argv.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            write_string(&mut out, arg);
        }
        out.push_str("],\"dialects\":");
        write_object(&mut out, &self.dialects, |out, t| {
            out.push_str(&format!("{{\"judged\":{},\"declined\":", t.judged));
            t.declined.write(out);
            out.push('}');
        });
        out.push_str(",\"javascript\":");
        self.javascript.write(&mut out);
        out.push_str(",\"host\":");
        self.host.write(&mut out);
        out.push_str(",\"reported\":");
        self.reported.write(&mut out);
        out.push_str("}\n");
        out
    }
}

/// `JSON.stringify(Object.fromEntries(entries))`: the keys that are array indices first, ascending,
/// then the others in their order.
fn write_object<V>(out: &mut String, entries: &[(Units, V)], value: impl Fn(&mut String, &V)) {
    let mut order: Vec<&(Units, V)> = entries.iter().collect();
    order.sort_by_key(|(k, _)| array_index(k).map_or((1, 0), |i| (0, i)));
    out.push('{');
    for (i, (key, v)) in order.into_iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        write_string(out, key);
        out.push(':');
        value(out, v);
    }
    out.push('}');
}

/// The array index `key` is, if it is one: the canonical text of a whole number below 2^32 - 1.
fn array_index(key: &[u16]) -> Option<u32> {
    let text = String::from_utf16(key).ok()?;
    let n: u32 = text.parse().ok()?;
    (n != u32::MAX && n.to_string() == text).then_some(n)
}

/// `JSON.stringify` of a string: its quotes, its escapes, and a half of a surrogate pair as `\udxxx`.
fn write_string(out: &mut String, units: &[u16]) {
    out.push('"');
    for c in char::decode_utf16(units.iter().copied()) {
        match c {
            Ok('"') => out.push_str("\\\""),
            Ok('\\') => out.push_str("\\\\"),
            Ok('\u{8}') => out.push_str("\\b"),
            Ok('\u{c}') => out.push_str("\\f"),
            Ok('\n') => out.push_str("\\n"),
            Ok('\r') => out.push_str("\\r"),
            Ok('\t') => out.push_str("\\t"),
            Ok(c) if u32::from(c) < 0x20 => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            Ok(c) => out.push(c),
            Err(half) => out.push_str(&format!("\\u{:04x}", half.unpaired_surrogate())),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(text: &str) -> Units {
        text.encode_utf16().collect()
    }

    #[test]
    fn nothing_counted_is_written_with_empty_tables() {
        assert_eq!(
            Counts::default().written(7, 0, &[u("/a/b.js"), u("check")]),
            "{\"pid\":7,\"thread\":0,\"argv\":[\"/a/b.js\",\"check\"],\"dialects\":{},\
             \"javascript\":{},\"host\":{},\"reported\":{}}\n"
        );
    }

    #[test]
    fn counts_are_written_in_the_order_first_counted() {
        let mut c = Counts::default();
        c.count(Kind::Reported, &u("eess run eess-ts"));
        c.count(Kind::Judged, &u("eess-ts"));
        c.declined(&u("eess-md"), &u("rule-kind-not-ported"), &u("why\nmore"));
        c.count(Kind::Judged, &u("eess-ts"));
        c.declined(&u("eess-md"), &u("rule-kind-not-ported"), &u("why"));
        c.count(Kind::Reported, &u("eess report"));
        c.count(Kind::Reported, &u("eess run eess-ts"));
        c.count(Kind::Javascript, &u("Rule.select()"));
        c.count(Kind::Host, &u("the mermaid package: a parser made"));
        assert_eq!(
            c.written(1, 2, &[]),
            "{\"pid\":1,\"thread\":2,\"argv\":[],\"dialects\":{\"eess-ts\":{\"judged\":2,\
             \"declined\":{}},\"eess-md\":{\"judged\":0,\"declined\":{\"rule-kind-not-ported: \
             why\":2}}},\"javascript\":{\"Rule.select()\":1},\"host\":{\"the mermaid package: \
             a parser made\":1},\"reported\":{\"eess run eess-ts\":2,\"eess report\":1}}\n"
        );
    }

    #[test]
    fn a_decline_s_detail_is_its_first_line_cut_at_120_units() {
        let mut c = Counts::default();
        let long = "x".repeat(119) + "\u{1F600}tail";
        c.declined(&u("d"), &u("r"), &u(&long));
        // The 120th unit is the first half of the pair: written as JSON.stringify writes it.
        let written = c.written(0, 0, &[]);
        assert!(
            written.contains(&format!("\"r: {}\\ud83d\":1", "x".repeat(119))),
            "{written}"
        );
    }

    #[test]
    fn array_index_keys_come_first_ascending_as_an_object_holds_them() {
        let mut c = Counts::default();
        for key in ["b", "10", "a", "2", "02", "4294967295", "4294967294"] {
            c.count(Kind::Host, &u(key));
        }
        let written = c.written(0, 0, &[]);
        assert!(
            written.contains(
                "\"host\":{\"2\":1,\"10\":1,\"4294967294\":1,\"b\":1,\"a\":1,\"02\":1,\
                 \"4294967295\":1}"
            ),
            "{written}"
        );
    }

    #[test]
    fn texts_are_escaped_as_json_stringify_escapes_them() {
        let mut out = String::new();
        write_string(&mut out, &u("\"\\\u{8}\u{c}\n\r\t\u{1}\u{7f}é\u{1F600}"));
        assert_eq!(out, "\"\\\"\\\\\\b\\f\\n\\r\\t\\u0001\u{7f}é\u{1F600}\"");
        let mut lone = String::new();
        write_string(&mut lone, &[0xdc00, u16::from(b'a')]);
        assert_eq!(lone, "\"\\udc00a\"");
    }

    #[test]
    fn a_kind_is_known_by_its_name() {
        assert_eq!(Kind::named("judged"), Some(Kind::Judged));
        assert_eq!(Kind::named("javascript"), Some(Kind::Javascript));
        assert_eq!(Kind::named("host"), Some(Kind::Host));
        assert_eq!(Kind::named("reported"), Some(Kind::Reported));
        assert_eq!(Kind::named("declined"), None);
    }
}

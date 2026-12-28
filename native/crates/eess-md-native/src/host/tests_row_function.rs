//! `haveTableRowsSatisfying({ columns, row })` with the caller's own `row` (bugs 1111 and 1112): every
//! row of a reading is asked of the host in one call, however many rows the documents hold, and an
//! answer that is no list of texts refuses the rule by name and never passes the row.
use std::cell::RefCell;

use serde_json::{Value, json};

use super::Host;
use super::tests_reads::{link_of, rule};

/// A note with a table of `rows` rows under "Grades": the row at 1 holds the grade 9, every other
/// a grade from 1 to 5.
fn note(number: usize, rows: usize) -> String {
    let body: String = (0..rows)
        .map(|at| {
            let grade = if at == 1 { 9 } else { 1 + at % 5 };
            format!("| item {number}.{at} | {grade} |\n")
        })
        .collect();
    format!("# Note {number}\n\n## Grades\n\n| Item | Grade |\n| --- | --- |\n{body}")
}

/// `docs(c).should().satisfy(haveTableRowsSatisfying({ section: 'Grades', columns, row }))`.
fn the_rule() -> Value {
    let options = json!({ "section": "Grades",
        "columns": { "item": { "regex": "^Item$", "flags": "" }, "grade": { "regex": "^Grade$", "flags": "" } },
        "row": { "host": 0, "as": "function", "description": "", "source": "row" } });
    rule(json!([
        { "name": "docs", "args": [{ "corpus": "t1" }] },
        { "name": "should", "args": [] },
        { "name": "satisfy", "args": [{ "chain": [{ "name": "haveTableRowsSatisfying", "args": [options] }] }] },
    ]))
}

/// The rule judged over `notes` notes of `rows` rows each, `row` answering `answer(view)` for each
/// row: the engine's answer, and how many rows each call of the host asked of.
fn judged(
    notes: usize,
    rows: usize,
    answer: &dyn Fn(&Value) -> Value,
    tagged: bool,
) -> (Value, Vec<usize>) {
    let texts: Vec<(String, String)> = (1..=notes)
        .map(|n| (format!("notes/{n:03}.md"), note(n, rows)))
        .collect();
    let borrowed: Vec<(&str, &str)> = texts
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let mut link = link_of(&borrowed);
    let calls = RefCell::new(Vec::new());
    let mut host = |text: &str| -> Result<String, String> {
        let call: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
        assert_eq!(call["call"], "apply", "{call}");
        let args = call["args"].as_array().cloned().unwrap_or_default();
        calls.borrow_mut().push(args.len());
        let values: Vec<Value> = args.iter().map(|a| answer(&a[0])).collect();
        Ok(if tagged {
            json!({ "values": values, "tagged": true })
        } else {
            json!({ "values": values })
        }
        .to_string())
    };
    let host = Host::new(&mut host);
    let said = link.answer_with(&the_rule(), Some(&host));
    (said, calls.into_inner())
}

/// What a `row` written as documented answers: a text for a grade that is none of 1 to 5.
fn faults(row: &Value) -> Value {
    let grade = row["get"]["$byRole"]["grade"].as_str().unwrap_or("");
    if "12345".contains(grade) {
        json!([])
    } else {
        json!([format!("grade {grade}")])
    }
}

/// Bug 1111: a reading asks of every row whose answer it lacks, so the host is called once and
/// the rule is read twice, whatever the number of rows and however they are spread over the
/// documents. Before, each reading asked of one row more, and the seventeenth refused the rule
/// ("did not settle in 16 rounds").
#[test]
fn every_row_is_asked_of_in_one_call_however_many_there_are() {
    for (notes, rows, found) in [
        (16, 1, 0),
        (17, 1, 0),
        (1, 17, 1),
        (9, 2, 9),
        (40, 10, 40),
        (1, 400, 1),
    ] {
        let (said, calls) = judged(notes, rows, &faults, true);
        assert_eq!(said["judged"], true, "{notes} notes of {rows} rows: {said}");
        assert_eq!(said["examined"], notes, "{said}");
        let findings = said["findings"].as_array().cloned().unwrap_or_default();
        assert_eq!(findings.len(), found, "{notes} notes of {rows} rows");
        assert!(
            findings.iter().all(|f| f["message"] == "grade 9"),
            "{findings:?}"
        );
        // One call that asks of every row: the rounds do not grow with the rows.
        assert_eq!(calls, [notes * rows], "{notes} notes of {rows} rows");
    }
}

/// A finding is at its row: the element names the row, the line is the table's.
#[test]
fn a_row_s_finding_names_its_row_past_the_sixteenth() {
    let (said, _) = judged(
        1,
        20,
        &|row| {
            if row["rowIndex"] == 18 {
                json!(["the nineteenth", "twice"])
            } else {
                json!([])
            }
        },
        true,
    );
    let findings = said["findings"].as_array().cloned().unwrap_or_default();
    let read: Vec<(&str, &str)> = findings
        .iter()
        .map(|f| {
            (
                f["element"].as_str().unwrap_or(""),
                f["message"].as_str().unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("notes/001.md (Grades row 19)", "the nineteenth"),
            ("notes/001.md (Grades row 19)", "twice")
        ],
        "{said}"
    );
}

/// Bug 1112: an answer that is no list of texts refuses the rule by `value-not-data`, saying what
/// the function answered, of which row, and what it answers. Before, each of these was read as
/// "no fault", and two faulty rows passed with `examined 2`.
#[test]
fn an_answer_that_is_no_list_of_texts_refuses_the_rule() {
    let takes = "It answers a list of texts, one for each fault of the row, and an empty list for a row that is as it should be. An answer of another kind is not read as no fault, since the row would pass without having been judged: correct the function.";
    for (answer, tagged, shown) in [
        (json!(false), true, "`false`"),
        (json!(true), true, "`true`"),
        (json!(null), true, "`null`"),
        (json!(null), false, "`null`"),
        (json!({ "$undefined": true }), true, "nothing (`undefined`)"),
        (
            json!("the grade is wrong"),
            true,
            "the text \"the grade is wrong\"",
        ),
        (json!(""), true, "the text \"\""),
        (json!({ "grade": "wrong" }), true, "an object"),
        (json!(1), true, "the number 1"),
        (
            json!({ "$number": "NaN" }),
            true,
            "a number JSON cannot hold",
        ),
        (
            json!({ "$opaque": "function" }),
            true,
            "a function or a symbol",
        ),
        (json!([1]), true, "a list that holds the number 1"),
        (json!([null]), true, "a list that holds `null`"),
        (json!(["a fault", null]), true, "a list that holds `null`"),
        (
            json!([{ "$undefined": true }]),
            true,
            "a list that holds nothing (`undefined`)",
        ),
        (json!([["a fault"]]), true, "a list that holds a list"),
        (json!([{}]), true, "a list that holds an object"),
    ] {
        let (said, calls) = judged(2, 2, &|_| answer.clone(), tagged);
        assert_eq!(said["judged"], false, "{answer}: {said}");
        assert_eq!(
            said["reason"],
            format!(
                "value-not-data: haveTableRowsSatisfying()'s `row` answered {shown} for row 1 of the table in notes/001.md. {takes}"
            ),
            "{answer}"
        );
        assert!(said.get("findings").is_none(), "{said}");
        assert_eq!(calls, [4], "{answer}");
    }
}

/// The refusal names the first row, in the documents' order, whose answer is of another kind: the
/// rows before it were answered as documented.
#[test]
fn the_refusal_names_the_row_that_was_answered_so() {
    let (said, _) = judged(
        3,
        3,
        &|row| {
            if row["doc"]["$document"] == "notes/002.md" && row["rowIndex"] == 2 {
                json!(false)
            } else {
                faults(row)
            }
        },
        true,
    );
    assert_eq!(said["judged"], false, "{said}");
    let reason = said["reason"].as_str().unwrap_or("");
    assert!(
        reason.starts_with("value-not-data: haveTableRowsSatisfying()'s `row` answered `false` for row 3 of the table in notes/002.md. "),
        "{reason}"
    );
}

/// What stays: an empty list is a row that is as it should be, and a list of texts is its faults,
/// from a host that tags its values and from one that does not.
#[test]
fn a_list_of_texts_is_read_as_it_was() {
    for tagged in [true, false] {
        let (said, _) = judged(2, 2, &|_| json!([]), tagged);
        assert_eq!(said["judged"], true, "{said}");
        assert_eq!(said["examined"], 2, "{said}");
        assert_eq!(said["findings"], json!([]), "{said}");
        let (said, _) = judged(2, 2, &faults, tagged);
        assert_eq!(said["judged"], true, "{said}");
        assert_eq!(said["findings"].as_array().map(Vec::len), Some(2), "{said}");
    }
}

/// A value is shown in the words of the language its function is written in: Python's `None`,
/// `True` and `False`, and a dict; a long text by how it opens.
#[test]
fn an_answer_is_shown_in_the_words_of_its_language() {
    use eess_kernel::words::Language::{Python, TypeScript};
    let long = "x".repeat(80);
    for (value, typescript, python) in [
        (json!(null), "`null`", "`None`"),
        (json!({ "$untagged": null }), "`null`", "`None`"),
        (
            json!({ "$undefined": true }),
            "nothing (`undefined`)",
            "`None`",
        ),
        (json!(true), "`true`", "`True`"),
        (json!(false), "`false`", "`False`"),
        (json!("no"), "the text \"no\"", "the text \"no\""),
        (json!(1.5), "the number 1.5", "the number 1.5"),
        (json!(["a"]), "a list", "a list"),
        (json!({ "grade": "wrong" }), "an object", "a dict"),
        (json!({ "$bigint": "1" }), "a bigint", "a bigint"),
        (
            json!(long),
            "a text that opens \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\"",
            "a text that opens \"xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\"",
        ),
    ] {
        assert_eq!(super::shown(&value, TypeScript), typescript, "{value}");
        assert_eq!(super::shown(&value, Python), python, "{value}");
    }
}

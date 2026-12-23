---
'@nielspeter/eess': none
'@nielspeter/eess-binding': none
'eess-py': none
---

What an eess-py verdict rests on, said beside it (plan 0686, task 42). A run request may carry `notes`, each a
text and whether it warns, and the kernel says each once at the run's end: on the terminal after the summary, in
JSON in the document's `notes`, on GitHub as a line of the log, or an annotation where it warns. eess-py says which
folder it read and what it left out, which environment it judged in and which of the imported modules that does not
hold, which rule looked at least (in JSON, how much each did: `rules`), and what a rule asks for that no source
says. A source that loaded no Python file says what the walk left out, and a rule that examined nothing which of its
filters kept nothing (bug 0858). `.expect_missing()` of a module that is there has expired (bug 0857). A decorated
function's finding shows its `def`, and a waiver above the `def` waives it (bug 0859). A waiver that waives nothing says
why, and the notice of what comments waived gives the lines. No other dialect gives a note, a line or a reason of its own,
so what eess's Node packages ask of the library and what they print is what it was, and nothing is published.

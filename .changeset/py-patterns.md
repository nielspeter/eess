---
'@nielspeter/eess-binding': patch
'eess-py': none
---

A pattern the engine cannot read is refused by its text and by the step it was given to, in every
dialect (bugs 0865 and 0866): `haveNameMatching(): pattern /(?P<x>Foo)/ is not read by the native engine:
Invalid group modifier`, where eess-ts said only the last three words and eess-md that the pattern was
"neither text nor a pattern". A flag ECMAScript lacks, one written twice, and `u` with `v` are refused as
JavaScript's own `RegExp` refuses them, where they were passed over; a rule written in TypeScript cannot
hold one, so no rule's verdict changes. eess-py's `.excluding()` takes `pattern(text, flags)` (plan 0686,
task 112).

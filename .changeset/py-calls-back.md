---
'@nielspeter/eess-binding': none
'eess-py': none
---

`eess_binding.Engine` judges a rule that has functions of its caller's: `judge_with`, `judge_texts` and
`judge_texts_with`, as Node's binding has them. A request made while such a function runs, by it or by
any other thread, is judged on another handle, where it would have waited for itself; past 16 deep on
one thread it is declined by name. Of the library Node loads, only the source moved: its requests are
judged where they were. Nothing is published from this branch.

---
'@nielspeter/eess-binding': none
'eess-py': none
---

`eess_binding.Engine` judges a rule that has functions of its caller's: `judge_with`, `judge_texts` and
`judge_texts_with`, as Node's binding has them. A request made while such a function runs, by it or by
any other thread, is judged on a second handle, where it would have waited for itself. Nothing is
published from this branch.

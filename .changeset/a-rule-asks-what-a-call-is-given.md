---
'@nielspeter/eess-binding': minor
'eess-py': minor
---

**A rule of eess-py's can ask what a call is given.** `satisfy()` takes a predicate or a condition of yours on `calls` too. Your function is handed a `Call`, whose `arguments` are what the file writes, in its order: each has a `name` (its keyword), a `kind` (`positional`, `keyword`, `var-positional`, `var-keyword`) and a `value`, the text of the expression.

```python
def says_check(call: Call) -> bool:
    return any(argument.name == "check" for argument in call.arguments)

calls(p).that().call("subprocess.run").should().satisfy(define_condition("say `check=`", each(says_check, "does not say `check=`")))
```

Which function a call is of stays `.call()`'s to say, for it follows the file's imports: `Call` has no name to compare. A value is text, and what a name holds is not looked up. Where a `**` hides what you ask for, raise `CannotJudge("why")`, and the rule fails there.

Nothing that was judged before is judged otherwise. The page shows two such rules, run: [What a call is given](https://github.com/NielsPeter/eess/blob/main/docs/python.md#what-a-call-is-given).

---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

**A function of your own that looks for comments is told of each one, where TypeScript has it.** From 1.0.0 to 1.1.0 a comment could be missing, or stand in the wrong node, with nothing said:

- **A line comment that ends in a space or a tab was no comment of the node after it** (bug 1151). `getLeadingCommentRanges()` of that node answered none, and the comment could be missing from `getDescendants()`. A rule that forbids a comment passed over it. Code that no formatter runs over is likeliest to hold one.
- A doc comment on the line before a function's body, `() =>` and then the comment and the block, was in no node (bug 1153).
- A doc comment before a directive (`'use client'`) stood beside its statement and not in it (bug 1150). One before a parenthesis, `/** @type {Element} */ (node)`, was the whole statement's as well as the parenthesis's (bug 1152). One before an object literal or `default:`, or before the parameter of `x => 1`, was in that node, where TypeScript has it in none, or in the function alone (bug 1153).

**A check that was green can turn red.** Who is affected: a rule with a predicate, a condition or a matcher of your own that reads comments, their nodes, or `getFullText()`, `getPos()` and `getChildren()` of the nodes around them. What it reports was there before.

**An accepted finding can be reported once more**: one of `comment()` on a line comment that ends in a space or a tab, in a baseline written by 1.0.0 to 1.1.0, also through `agentGuardrails(p, { noStubs: true })` and `noStubComments()`. A baseline from 0.16.0 matches. Look at what is reported, then write the baseline again (`eess-ts baseline`).

The findings of eess's own rules are the same, on the same lines, and so are your `eess-exclude` comments.

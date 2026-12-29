---
'@nielspeter/eess-binding': patch
'@nielspeter/eess-ts': patch
---

**`comment()` finds a line comment that ends in a space or a tab, wherever it stands** (bug 1151). From 1.0.0 to 1.1.0 it passed over one before the value of a class's property or of a constant, and the rule was green:

```ts
export class Cache {
  size =
    // TODO the real size, and a space after this word
    1
}
```

Code that no formatter runs over is likeliest to hold one. A function of your own was told less still: `getLeadingCommentRanges()` of the node after such a comment answered none, and the comment could be missing from `getDescendants()`.

**`functions()` finds a comment that follows another one on its line** (bug 1154), before the function, `/** The size. */ // TODO count the keys`, or after it. From 1.0.0 to 1.1.0 `functions(p).should().notContain(comment(/TODO/))` and `noStubComments()` passed over the second one; `modules()` and `classes()` found it.

**A function of your own that looks for doc comments is told of each one, where TypeScript has it.** One could be missing, or stand in the wrong node, with nothing said:

- A doc comment on the line before a function's body, `() =>` and then the comment and the block, was in no node (bug 1153).
- A doc comment before a directive (`'use client'`) stood beside its statement and not in it (bug 1150). One before a parenthesis, `/** @type {Element} */ (node)`, was the whole statement's as well as the parenthesis's (bug 1152). One before an object literal or `default:`, or before the parameter of `x => 1`, was in that node, where TypeScript has it in none, or in the function alone (bug 1153).

**A check that was green can turn red.** Who is affected: a rule built of `comment()`, `agentGuardrails(p, { noStubs: true })` and `noStubComments()` among them, over code with a line comment that ends in a space, or with two comments on one line; and a rule with a predicate, a condition or a matcher of your own that reads comments, their nodes, or `getFullText()`, `getPos()` and `getChildren()` of the nodes around them. What it reports was there before.

**An accepted finding can be reported once more**, against a baseline written by 1.0.0 to 1.1.0. Who is affected: a baseline that holds a finding of `comment()`, or of the two rules above,

- on a line comment that ends in a space or a tab, or that follows one that does;
- in a function or a class where one of the comments above is found for the first time.

A baseline from 0.16.0 matches.

**The line it names may not be the new one.** A baseline knows the comments of one function or member by their order, so a comment that is found for the first time and stands above an accepted one takes its place, and the accepted one is reported:

```ts
/** What it does. */ // TODO nobody has seen this one
export function load() {
  // TODO accepted long ago
}
```

The run reports line 3 and says nothing of line 1. Write the baseline again (`eess-ts baseline`) and line 1 is accepted, unseen. So before you write it again, read every such comment of the function or class that is reported, and not only the line named. The same holds for a TODO before a property's value with an accepted one inside that value.

No other finding of eess's own rules changes by this, no finding moves to another line, and your `eess-exclude` comments hold as before.

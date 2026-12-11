---
'@nielspeter/eess-md': major
---

**Breaking (@nielspeter/eess-md):** documents are parsed, and rules judged, by eess's native engine,
which `@nielspeter/eess` loads from `@nielspeter/eess-binding`; eess-md's remark and micromark
parser is deleted. Verdicts, findings and reports are the same as before, and a document's `root` is
the same mdast tree.

- On a platform the release ships no library for, every rule fails with
  `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found and the
  platforms the release ships.
- How often, and in what order, your own functions (predicates, `satisfy()`) are called is not
  promised: the engine may ask one function over every element before the next. A pure function
  sees no difference; one that logs or counts its calls does.
- Nine dependencies are dropped: `decode-named-character-reference`, `github-slugger`,
  `mdast-util-from-markdown`, `mdast-util-frontmatter`, `mdast-util-gfm`,
  `micromark-extension-frontmatter`, `micromark-extension-gfm`, `picomatch` and `yaml`. If your own
  code imports one of them without declaring it, add it to your own `dependencies`. `@types/mdast`
  is now a dependency, for the mdast types eess-md's declarations name.

---
'@nielspeter/eess-ts': major
---

**Breaking:** `smells.duplicateBodies()` orders the varying axes its message lists, and `smells.inconsistentSiblings().groupByFolder()` orders its folders, by UTF-16 code unit (`<`), the comparator eess already requires wherever a sort reaches a message or a baseline identity (`byCodepoint`). Both sorted with `localeCompare` under the machine's default locale and ICU build, so the same project gave a different message on another machine (`LANG`, `LC_ALL`), or under another Node. Where two axes vary as often, an upper-case text now comes before a lower-case one and a letter with an accent after the plain letters. A baseline entry keyed on such a message (`element::message`) can stop matching: run `eess-ts baseline` again to record the new message.

---
'@nielspeter/eess-md': major
---

`honestyAtClose` reports `ledger/state-outside-header` for a document whose header (its preamble and first section, where the state is read) holds no `State:` line while a later line does (bug 0120). Such a record read no state, so its state/folder check never ran, and nothing said so. The finding names the line. Move it into the header, above the second `##` heading; if it is not the record's state (an option's or an example's), add the record's own `State:` line to the header; list a document that is not a record in `boardFiles`.

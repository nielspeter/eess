---
'@nielspeter/eess-binding': minor
'eess-py': none
---

eess-binding gains eess-py's whole engine: the native Python dialect (plan 0686), which judges the
rules eess-py's builders write: `facts`, `resolve` and `rule` under the `eess-py` dialect, and the
kernel's new `derived` operation, which judges whether what a host derived from the disk itself still
holds from the stamps the host took, by the kernel's rule for a read (bugs 0797 and 0832). The
binding's earlier changesets on this branch declared none; this minor carries the binding's release
for all of it. eess-py pins the binding's version exactly, so it needs a binding that reads these. Its
roots, runs and interpreter environment are held to the disk as the engine's own read is, each by its
own paths (bug 0831), and derived again where one changed.

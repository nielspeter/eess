---
'@nielspeter/eess': patch
'@nielspeter/eess-ts': none
---

`isCI()` and `detectFormat()` hand the engine only the environment variables it reads, as every request
already does, not the whole environment (bug 0704): about 13 µs a call where they took about 70. They
still read the environment as each call is made.

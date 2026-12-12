---
'@nielspeter/eess-binding': none
---

eess-py's engine crate stays alive on deeply nested Python (plan 0686, task 4): a depth guard of 100
levels in the vendored parser (patch 3; spike 0687) that counts the chains the parser builds in a
loop too (patch 4; bug 0688), CPython's three tokenizer limits (200 open brackets, 100
levels of indentation, 150 nested f-strings) with CPython's messages, and the decline
`nested-too-deeply`. No library links the crate yet (the seam takes it in task 23), so the library
each platform package ships, and its third-party notices, are unchanged.

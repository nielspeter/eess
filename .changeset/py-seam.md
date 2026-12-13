---
'@nielspeter/eess-binding': minor
'@nielspeter/eess': none
---

The native library carries eess-py, the Python dialect's engine (plan 0686, tasks 22 and 23): two
requests over the seam, `facts` (each file's facts, read as the environment's Python reads it) and
`resolve` (each import resolved as importlib's finders would, over the environment and roots the
host hands over, running nothing). The library grows by Ruff's parser, vendored: on linux-x64, built as published, from
18,488,264 to 20,164,680 bytes (+9.1 %; compressed, 7.7 MB to 8.5 MB). eess's own test of
the binding judges both.

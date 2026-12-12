---
'@nielspeter/eess': major
'@nielspeter/eess-ts': major
'@nielspeter/eess-md': major
'@nielspeter/eess-mermaid': major
'@nielspeter/eess-gherkin': major
'@nielspeter/eess-crossvalidate': major
---

**Breaking (@nielspeter/eess):** every rule of every dialect is judged by eess's native engine, a
compiled library the kernel loads from its new dependency `@nielspeter/eess-binding` (0.1.0). No
JavaScript engine is left to judge in its place. Verdicts, findings and reports are the same as
before.

- `@nielspeter/eess-binding` installs the library for your platform through its optional
  dependencies. This release ships it for Linux on x64 and arm64 with glibc, and for macOS on arm64.
  An install that leaves optional dependencies out (`npm ci --omit=optional`, `--no-optional`)
  leaves the library out too.
- Where no library loads (another platform, such as Windows, macOS on Intel or Linux with musl, or
  an install without optional dependencies), every rule fails with an `ArchConfigError`,
  `eess-native found no native library it can use (no-binary-for-this-platform)`, naming the platform found, the
  platforms the release ships and what to do. No rule passes without being judged.
- The library is loaded at the first rule a process runs, not when eess is imported.

To migrate: run eess, locally and in CI, on one of those platforms with optional dependencies
installed; in CI, a glibc image (`node:24`, `node:24-slim`) in place of an Alpine one. Getting
Started's "The native library" says how to check an install.

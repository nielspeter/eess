# @nielspeter/eess-binding

eess's native engine as a Node library. Every eess package judges its rules through it: the kernel,
[`@nielspeter/eess`](https://www.npmjs.com/package/@nielspeter/eess), loads it, and each dialect
hands its rules to the kernel. Part of the [eess](https://github.com/nielspeter/eess) family.

## You do not install it

Install the eess package you use (`@nielspeter/eess-ts`, `-md`, `-mermaid`, `-gherkin`,
`-crossvalidate`). `@nielspeter/eess` depends on this package, and this package names one platform
package per platform as an optional dependency; npm and pnpm install the one that matches the
machine and skip the others. Your code never imports it either: no eess API takes it or hands it
back.

| platform                       | platform package                           |
| ------------------------------ | ------------------------------------------ |
| Linux on x64, glibc            | `@nielspeter/eess-binding-linux-x64-gnu`   |
| Linux on arm64, glibc          | `@nielspeter/eess-binding-linux-arm64-gnu` |
| macOS on arm64 (Apple silicon) | `@nielspeter/eess-binding-darwin-arm64`    |

Keep optional dependencies in the install: `npm ci --omit=optional`, `npm install --no-optional`
and their equivalents in other package managers leave the library out.

## On another platform

Windows, macOS on Intel, and Linux with musl (Alpine) get no library. eess installs there, but no
JavaScript engine judges a rule in the library's place, so every rule fails and none passes
unjudged. On Alpine on x64, `eess-ts check` exits 1 with:

```text
Error: eess-native found no native library it can use (no-binary-for-this-platform): linux-x64-musl: the release ships no library for this platform, only for darwin-arm64, linux-arm64-gnu, linux-x64-gnu
eess judges rules only with its native library, and no library it can use loaded here.
@nielspeter/eess-binding installs it, as an optional dependency, for Linux on x64 and arm64 (glibc) and macOS on arm64.
Install on one of those platforms with optional dependencies (not --omit=optional or --no-optional).
See "The native library" in Getting Started: https://nielspeter.github.io/eess/getting-started#the-native-library
```

The first line names the platform it found, with its libc on Linux. On a platform the release does
ship, where the platform package is missing or did not load, it says so instead:
`linux-x64-gnu: the library's package @nielspeter/eess-binding-linux-x64-gnu is not installed or
did not load (…)`. In CI, use a glibc image (`node:24`, `node:24-slim`) in place of an Alpine one.
[The native library](https://github.com/nielspeter/eess/blob/main/docs/getting-started.md#the-native-library)
in Getting Started shows how to check an install.

## License

MIT ([LICENSE](./LICENSE)). The library is compiled from eess's own Rust crates and the third-party
crates listed, with their licences and notices, in
[THIRD-PARTY-NOTICES.md](./THIRD-PARTY-NOTICES.md); each platform package ships both files beside
the library.

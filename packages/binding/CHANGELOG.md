# @nielspeter/eess-binding

## 1.0.0

### Major Changes

- 91b9d29: The native engine's Node library is published as `@nielspeter/eess-binding`, with one library package
  per platform it claims (`@nielspeter/eess-binding-linux-x64-gnu`, `-linux-arm64-gnu` and
  `-darwin-arm64`), each installed only where it runs. `@nielspeter/eess` depends on it at the same
  version, so an adopter installs nothing more. It starts at 1.0.0 with the rest of the family. The
  library's `version()` names the package's version, and its third-party notices ship in
  `THIRD-PARTY-NOTICES.md`.

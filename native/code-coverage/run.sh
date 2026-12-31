#!/usr/bin/env bash
# Coverage of the native code by its tests (and, beside it, by eess's own host replays).
#   code-coverage/run.sh tests     every Rust test (lib, bins, tests; not examples), instrumented
#   code-coverage/run.sh replays   the Node replays of stock's recorded answers (ts and md host cases,
#                                  the md ones again with counts on, eess-mermaid's command-line tests,
#                                  the rule-file replay) through the library built instrumented, in
#                                  this repository's own built packages (npm ci and npm run build first)
#   code-coverage/run.sh report    per-crate summary of each view collected: tests, replays, merged
#   code-coverage/run.sh check     the ratchet: the last report's tests view against baseline.json
#                                  (taken in eess from the tests view; the lab's comparison harness,
#                                  whose view the lab's baseline merged in, stayed in the lab)
#   code-coverage/run.sh clean     forget the profiles and the instrumented build
# CI divides `tests` over machines, and one more reads the ratchet's view from all of them (parts.mjs names
# the parts and proves that together they ran every target once):
#   code-coverage/run.sh part <part>      one part's tests, instrumented; what it hands over is in
#                                  native/target/coverage/parts: its record, its counts (the profiles
#                                  merged into one) and the instrumented executables
#   code-coverage/run.sh merge <folder>   the proof, then the tests view over what every part handed over,
#                                  into a target folder that holds no build; then `check`
# One build: `cargo llvm-cov show-env`, profile `quick` (release without the whole-program pass).
# The replays load the library eess-seam-node, built instrumented in the profile binding-quick and named
# by EESS_BINDING_PATH. The report finds objects in the profile `quick` only, so the library is
# hard-linked there.
#
# Shipped code only (finding 5995), as the lint ratchet counts: vendored code, tests/ and examples/ folders
# are left out of the report (IGNORE), and the code of the #[cfg(test)] modules under src/ is taken out of
# its lcov (code-coverage/shipped.mjs: an inline module's lines and the functions that start in it, found
# from the source; an out-of-line one's files). A line counts once; a function by the line it starts on.
#
# Needs: rustup component llvm-tools, and cargo-llvm-cov (cargo install cargo-llvm-cov --locked), and the
# stock tree the tests read (native/eess-stock, EESS_ROOT).
# Output: native/target/coverage/{tests,replays,merged,parts}/ (all.lcov, shipped.lcov, test-code.txt,
# summary.txt, summary.per-crate.json, top-uncovered.txt; merged/html, which shows all code).
# Build and profiles: COVERAGE_TARGET, else CARGO_TARGET_DIR, else native/target.
# One run at a time for each user of a machine, and outside CI within a ceiling (below).
set -euo pipefail
H="$(cd "$(dirname "$0")/.." && pwd)"
REPO="$(cd "$H/.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
# Coverage inside coverage never ends (bug 1230): where the variables of `cargo llvm-cov show-env` are set
# already, a second show-env names cargo-llvm-cov as the wrapper that cargo-llvm-cov calls, and each call of
# rustc then starts one more of itself until the machine has no memory left.
if [ -n "${__CARGO_LLVM_COV_RUSTC_WRAPPER:-}${CARGO_LLVM_COV_SHOW_ENV:-}" ] || [[ "${RUSTC_WRAPPER:-}" == *cargo-llvm-cov* ]]; then
  echo "run.sh: this shell is instrumented already (cargo llvm-cov show-env); coverage inside coverage never ends. Run it from a fresh shell." >&2
  exit 2
fi
case "${1:-}" in
  tests | part | merge | report | replays | clean)
    # Outside CI: four jobs, and a ceiling that ends this run and not the machine.
    if [ -z "${CI:-}" ] && [ -z "${EESS_COVERAGE_CEILING:-}" ]; then
      export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" RUST_TEST_THREADS="${RUST_TEST_THREADS:-4}" EESS_COVERAGE_CEILING=set
      ceiling=(systemd-run --user --scope --quiet -p TasksMax=1000 -p MemoryMax=12G -p MemorySwapMax=0)
      if "${ceiling[@]}" true 2> /dev/null; then exec "${ceiling[@]}" "$H/code-coverage/run.sh" "$@"; fi
      echo "run.sh: no ceiling on processes and memory can be set here (systemd-run --user)" >&2
    fi
    # Held until the last process of this run ends: they inherit it.
    if command -v flock > /dev/null; then
      mkdir -p "${XDG_CACHE_HOME:-$HOME/.cache}"
      exec 9> "${XDG_CACHE_HOME:-$HOME/.cache}/eess-native-coverage.lock"
      flock -n 9 || { echo "run.sh: another coverage run of yours is going on this machine; waiting for it" >&2; flock 9; }
    else
      echo "run.sh: nothing here keeps two coverage runs apart (flock)" >&2
    fi
    ;;
esac
export CARGO_TARGET_DIR="${COVERAGE_TARGET:-${CARGO_TARGET_DIR:-$H/target}}"
OUT="${COVERAGE_OUT:-$H/target/coverage}"
PROFILE=quick
# The host binding crates (eess-seam-node, eess-seam-python) are left out: they are glue that forwards
# strings, tested from Node and Python by the seam's smoke and identity checks, and `--lib` would build
# their library tests anyway (Python's needs libpython to link, which a machine need not have).
LEFT_OUT="eess-seam-node eess-seam-python"
WORKSPACE="--workspace$(printf -- ' --exclude %s' $LEFT_OUT)"
TARGETS="--lib --bins --tests"
PROF="$CARGO_TARGET_DIR/profiles"
IGNORE='(vendor/|/tests/|/examples/|\.cargo/registry)'
mkdir -p "$OUT" "$PROF/tests"
cd "$H"
elapsed() { echo "$1: $(( $(date +%s) - $2 )) s, load $(cut -d' ' -f1-3 /proc/loadavg)"; }
LIB=$CARGO_TARGET_DIR/binding-quick/libeess_seam_node.so
# The instrumented environment, in a subshell only.
instrumented() { ( eval "$(cargo llvm-cov show-env --export-prefix 2>/dev/null)"; "$@" ); }
# view <name> <profile sets...>: one report over the profiles of the named sets, through cargo llvm-cov
# (which merges every *.profraw at the top of the target directory and finds the objects itself).
view() {
  local name=$1; shift; local dir="$OUT/$name" n=0
  find "$CARGO_TARGET_DIR" -maxdepth 1 -name '*.profraw' -delete
  for set in "$@"; do
    for f in "$PROF/$set"/*.profraw; do [ -e "$f" ] && ln "$f" "$CARGO_TARGET_DIR/$set-$(basename "$f")" && n=$((n+1)); done
  done
  if [ $n = 0 ]; then echo "$name: no profiles collected (run: code-coverage/run.sh ${1:-tests})"; return; fi
  mkdir -p "$dir"
  instrumented cargo llvm-cov report --offline --profile $PROFILE --ignore-filename-regex "$IGNORE" --lcov --output-path "$dir/all.lcov"
  [ "$name" = merged ] && instrumented cargo llvm-cov report --offline --profile $PROFILE --ignore-filename-regex "$IGNORE" --html --output-dir "$dir/html"
  find "$CARGO_TARGET_DIR" -maxdepth 1 -name '*.profraw' -delete
  node "$H/code-coverage/shipped.mjs" "$dir/all.lcov" "$dir/shipped.lcov" 2> "$dir/test-code.txt" || { cat "$dir/test-code.txt"; exit 1; }
  node "$H/code-coverage/summary.mjs" "$dir/shipped.lcov" > "$dir/summary.txt"
  node "$H/code-coverage/summary.mjs" "$dir/shipped.lcov" --json > "$dir/summary.per-crate.json"
  node "$H/code-coverage/summary.mjs" "$dir/shipped.lcov" --top 5 > "$dir/top-uncovered.txt"
  echo "== $name ($n profiles: $*)"; cat "$dir/summary.txt"
}
tests() {
  local s=$(date +%s)
  rm -f "$PROF/tests"/*.profraw
  instrumented env LLVM_PROFILE_FILE="$PROF/tests/tests-%p-%m.profraw" cargo test --offline --profile $PROFILE $WORKSPACE $TARGETS
  elapsed "coverage tests" $s
}
# Cargo's own list of the workspace's targets, for parts.mjs.
cargo_targets() { cargo metadata --offline --no-deps --format-version 1; }
# One part of `tests`, and what the merge needs of it, in $OUT/parts. The units are those of an undivided
# run (the whole workspace is selected, and only its targets are filtered), so the counts of one part fit
# the executables of another.
part() {
  local name=$1 dir="$OUT/parts" lists="$OUT/part-lists" counts="$PROF/tests/tests-%p-%m.profraw" flags s built ran
  flags=$(cargo_targets | node "$H/code-coverage/parts.mjs" filter "$name" $LEFT_OUT)
  rm -rf "$dir" "$lists" "$PROF/tests"; mkdir -p "$dir" "$lists" "$PROF/tests"
  s=$(date +%s)
  instrumented env LLVM_PROFILE_FILE="$counts" cargo test --offline --profile $PROFILE $WORKSPACE $flags --no-run
  built=$(( $(date +%s) - s )); elapsed "coverage build of $name" $s
  s=$(date +%s)
  instrumented env LLVM_PROFILE_FILE="$counts" cargo test --offline --profile $PROFILE $WORKSPACE $flags 2>&1 | tee "$lists/tests.log"
  ran=$(( $(date +%s) - s )); elapsed "coverage tests of $name" $s
  s=$(date +%s)
  find "$PROF/tests" -name '*.profraw' > "$lists/profiles"
  # Merged as `cargo llvm-cov report` merges them, which reads this one file as it reads the many: it is
  # named .profraw for that, and llvm-profdata knows a file by its content.
  "$(rustc --print target-libdir)/../bin/llvm-profdata" merge -sparse -f "$lists/profiles" -o "$dir/$name.profraw"
  instrumented cargo test --offline --profile $PROFILE $WORKSPACE $flags --no-run --message-format=json > "$lists/built.json"
  node "$H/code-coverage/stale.mjs" "$CARGO_TARGET_DIR/$PROFILE" "$lists/objects" < "$lists/built.json"
  tar -C "$CARGO_TARGET_DIR/$PROFILE" --zstd -cf "$dir/$name.tar.zst" --files-from="$lists/objects"
  node "$H/code-coverage/parts.mjs" ran "$name" "$(wc -l < "$lists/profiles")" $built $ran < "$lists/tests.log" > "$dir/$name.json"
  elapsed "coverage part $name packed ($(du -ch "$dir"/* | tail -n 1 | cut -f1))" $s
}
# The ratchet's view over what the parts handed over. Another build's executables in the target folder
# would be read with theirs, so there must be none.
merge() {
  local from=$1 s=$(date +%s) f
  if [ -e "$CARGO_TARGET_DIR/$PROFILE" ]; then
    echo "merge: $CARGO_TARGET_DIR/$PROFILE holds a build: name another folder (COVERAGE_TARGET)" >&2; exit 2
  fi
  cargo_targets | node "$H/code-coverage/parts.mjs" check "$from" $LEFT_OUT
  rm -rf "$PROF/tests"; mkdir -p "$PROF/tests" "$CARGO_TARGET_DIR/$PROFILE"
  for f in "$from"/*.tar.zst; do tar -C "$CARGO_TARGET_DIR/$PROFILE" --zstd -xf "$f"; done
  cp "$from"/*.profraw "$PROF/tests/"
  view tests tests
  elapsed "coverage merge" $s
}
# replays: the library instrumented, then each replay with its profiles in the set `replays`; a replay that
# fails (a difference, a decline) is reported by its exit, and its profiles are kept.
replays() {
  local s=$(date +%s) status=0 tree=$REPO set=replays
  instrumented cargo build --offline --profile binding-quick -p eess-seam-node
  ln -f "$LIB" "$CARGO_TARGET_DIR/$PROFILE/libeess_seam_node.so"
  ln -f "$LIB" "$CARGO_TARGET_DIR/binding-quick/eess-binding.node"
  elapsed "instrumented library (binding-quick)" $s
  rm -rf "$PROF/$set" "$OUT/replays-out"; mkdir -p "$PROF/$set" "$OUT/replays-out"
  local C=$H/conformance O=$OUT/replays-out E
  # The eess clone the answers were recorded from, by its real path: through a link ts-morph reads
  # each file twice and a rule file's relative path leads elsewhere.
  E=$(cd "${EESS_ROOT:-$H/eess-stock}" && pwd -P)
  # %4m: the processes merge their counts into a pool of four files, not one file each (the rule-file
  # replay starts a process per case).
  export EESS_BINDING_PATH="$CARGO_TARGET_DIR/binding-quick/eess-binding.node" LLVM_PROFILE_FILE="$PROF/$set/$set-%4m.profraw"
  one() {
    local name=$1 t=$(date +%s) e=0; shift
    "$@" > "$O/$name.out" 2> "$O/$name.err" || e=$?
    [ $e = 0 ] || status=1
    echo "$name: exit $e, $(( $(date +%s) - t )) s; $(tail -n 1 "$O/$name.out" | cut -c1-200)"
  }
  one ts-host node "$C/replay/ts-host-cases.mjs" "$tree/packages/ts" "$E"
  one md-host bash -c "node '$C/replay/md-host-cases.mjs' '$tree/packages/md' '$E' < /dev/null | cat; exit \${PIPESTATUS[0]}"
  # The md host replay again with the library's counts on (EESS_NATIVE_COUNTS=1, eess-seam-node's
  # counts.rs), from a folder of its own, where its count file lands: every answer the same with
  # counting on, and the file written, as JSON.
  rm -rf "$O/counted"; mkdir -p "$O/counted"
  one md-host-counted bash -c "cd '$O/counted' && EESS_NATIVE_COUNTS=1 node '$C/replay/md-host-cases.mjs' '$tree/packages/md' '$E' < /dev/null &&
    node -e 'const fs = require(\"fs\"), d = \"node_modules/.eess-native\", f = fs.readdirSync(d); if (!f.length) process.exit(1); for (const n of f) JSON.parse(fs.readFileSync(d + \"/\" + n, \"utf8\")).dialects; console.log(f.length + \" count files\")'"
  # The recorded membership, partition and `kleene` cases through the JavaScript the kernel writes for
  # them, run in Node (finding 6164).
  one kernel-predicates node "$C/replay/kernel-predicates.mjs" "$tree/packages/core"
  # eess-mermaid's command-line tests through the host's `check` and `explain` (its run's end).
  one mermaid-cli node "$C/replay/mermaid-cli-tests.mjs" "$tree" "$O/mermaid-cli-work"
  one rule-files env WORK="$O/rule-files-work" DIFF_OUT="$O/rule-files.diff.jsonl" CASE_TIMEOUT_MS=300000 \
    node "$C/replay/ts-rule-files.mjs" "$tree" "$E"
  unset EESS_BINDING_PATH LLVM_PROFILE_FILE
  rm -rf "$O/rule-files-work" "$O/mermaid-cli-work"
  elapsed "coverage $set ($(ls "$PROF/$set" | grep -c profraw) profiles, $(du -sh "$PROF/$set" | cut -f1))" $s
  return $status
}
# Only this build's objects in the reports: the executables Cargo lists for the two builds (both fresh) are
# kept, every other instrumented executable of the workspace's crates is removed (code-coverage/stale.mjs).
prune() {
  { instrumented cargo test --offline --profile $PROFILE $WORKSPACE $TARGETS --no-run --message-format=json
    instrumented cargo build --offline --profile $PROFILE $WORKSPACE --bins --message-format=json
    # The library the replays ran, only when they ran (its link in $PROFILE is kept by its inode).
    if compgen -G "$PROF/replays/*.profraw" > /dev/null; then
      instrumented cargo build --offline --profile binding-quick -p eess-seam-node --message-format=json
    fi
  } >"$CARGO_TARGET_DIR/prune.json" 2>"$CARGO_TARGET_DIR/prune.log"
  node "$H/code-coverage/stale.mjs" "$CARGO_TARGET_DIR/$PROFILE" < "$CARGO_TARGET_DIR/prune.json"
}
report() {
  local s=$(date +%s)
  prune || { tail -n 20 "$CARGO_TARGET_DIR/prune.log"; exit 1; }
  view tests tests
  view replays replays
  view merged tests replays
  [ -f "$OUT/merged/html/html/index.html" ] && echo "HTML: $OUT/merged/html/html/index.html"
  elapsed "coverage report" $s
}
case "${1:-}" in
  tests) tests ;;
  part) part "${2:?a part of parts.mjs}" ;;
  # The folder may be none: nothing is downloaded once what the parts handed over has expired.
  merge) mkdir -p "${2:?the folder the parts were downloaded to}"; merge "$(cd "$2" && pwd)" ;;
  report) report ;;
  replays) replays ;;
  check) node "$H/code-coverage/check.mjs" "$OUT/tests/summary.per-crate.json" "$H/code-coverage/baseline.json" ;;
  clean)
    # Not `cargo llvm-cov clean --workspace`: it cleans the debug and release profiles only, and Cargo
    # refuses to clean this folder at all (it has no CACHEDIR.TAG); both failures were warnings.
    rm -rf "$PROF" "$CARGO_TARGET_DIR/$PROFILE" "$CARGO_TARGET_DIR"/*.profraw "$CARGO_TARGET_DIR"/*.profdata
    ;;
  *)
    sed -n '2,35p' "$H/code-coverage/run.sh"
    exit 2
    ;;
esac

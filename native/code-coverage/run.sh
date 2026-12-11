#!/usr/bin/env bash
# Coverage of the native code: every Rust test, and the comparison harness on instrumented binaries.
#   code-coverage/run.sh tests            every Rust test (lib, bins, tests; not examples), instrumented (2 min)
#   code-coverage/run.sh harness [parts]  harness/run-all.sh [parts] on the instrumented binaries
#                                         (default parts: about 11 minutes; `slow`, the mutation runs: 40)
#   code-coverage/run.sh replays          the Node replays of stock's recorded answers (ts and md host cases,
#                                         the md ones again with counts on, eess-mermaid's command-line
#                                         tests, the rule-file replay) through the library built
#                                         instrumented (8 min)
#   code-coverage/run.sh report           per-crate summary of each view collected: tests, harness, replays,
#                                         merged (tests + default parts + replays; the view the check reads),
#                                         and with other parts run (slow): harness-every, merged-every
#   code-coverage/run.sh all [parts]      tests, harness, replays, report
#   code-coverage/run.sh check            the ratchet: the last report's merged view against baseline.json
#                                         (run `all` first: tests and harness from one build)
#   code-coverage/run.sh clean            forget the profiles and the instrumented build
# One build serves both: `cargo llvm-cov show-env`, profile `quick` (release without the whole-program
# pass), so the harness runs optimised binaries and the tests and the harness share every object file.
# The harness takes its binaries from EESS_NATIVE_BIN_DIR. Its outputs ($X/out) are moved to
# $OUT/<set>-out (harness-out, harness-slow-out) and the outputs of the last ordinary run are put back.
# The replays (finding 5945) load the library eess-seam-node, built instrumented in the profile
# binding-quick (quick, unwinding: the loader refuses a library that aborts on a panic) and named by
# EESS_BINDING_PATH, in a tree proto/host-glue/assemble.sh makes ($OUT/assembled/eess; COVERAGE_TREE names
# another). The report finds objects in the profile `quick` only, so the library is hard-linked there.
#
# Shipped code only (finding 5995), as the lint ratchet counts: vendored code, tests/ and examples/ folders
# are left out of the report (IGNORE), and the code of the #[cfg(test)] modules under src/ is taken out of
# its lcov (code-coverage/shipped.mjs: an inline module's lines and the functions that start in it, found
# from the source; an out-of-line one's files). A line counts once; a function by the line it starts on.
#
# Needs: rustup component llvm-tools, and cargo-llvm-cov (cargo install cargo-llvm-cov --locked).
# Output: .harness-data/coverage/{tests,harness,replays,merged}/ (all.lcov, shipped.lcov, test-code.txt,
# summary.txt, summary.per-crate.json, top-uncovered.txt; merged/html, which shows all code).
# Build and profiles: .harness-data/coverage-target.
set -euo pipefail
H="$(cd "$(dirname "$0")/.." && pwd)"
REPO="$(cd "$H/../.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="${COVERAGE_TARGET:-$REPO/.harness-data/coverage-target}"
OUT="${COVERAGE_OUT:-$REPO/.harness-data/coverage}"
X=${EESS_NATIVE_SCRATCH:-$REPO/.harness-data/eess-native}
PROFILE=quick
# The host binding crates (eess-seam-node, eess-seam-python) are left out: they are glue that forwards
# strings, tested from Node and Python by the seam's smoke and identity checks, and `--lib` would build
# their library tests anyway (Python's needs libpython to link, which a machine need not have).
WORKSPACE="--workspace --exclude eess-seam-node --exclude eess-seam-python"
PROF="$CARGO_TARGET_DIR/profiles"
IGNORE='(vendor/|/tests/|/examples/|\.cargo/registry)'
mkdir -p "$OUT" "$PROF/tests" "$PROF/harness"
cd "$H"
elapsed() { echo "$1: $(( $(date +%s) - $2 )) s, load $(cut -d' ' -f1-3 /proc/loadavg)"; }
LIB=$CARGO_TARGET_DIR/binding-quick/libeess_seam_node.so
# The instrumented environment, in a subshell only: the harness itself must not build with it.
instrumented() { ( eval "$(cargo llvm-cov show-env --export-prefix 2>/dev/null)"; "$@" ); }
build() {
  local s=$(date +%s)
  instrumented cargo build --offline --profile $PROFILE $WORKSPACE --bins
  elapsed "instrumented build ($PROFILE)" $s
}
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
  instrumented env LLVM_PROFILE_FILE="$PROF/tests/tests-%p-%m.profraw" cargo test --offline --profile $PROFILE $WORKSPACE --lib --bins --tests
  elapsed "coverage tests" $s
}
# harness [parts]: profiles go to the set `harness` (the default parts) or `harness-<parts>`.
harness() {
  build
  local s=$(date +%s) status=0 set=harness
  [ $# -gt 0 ] && set="harness-$(echo "$*" | tr ' ' '-')"
  rm -rf "$PROF/$set"; mkdir -p "$PROF/$set"
  rm -rf "$OUT/harness-out.saved"; [ -d "$X/out" ] && cp -a "$X/out" "$OUT/harness-out.saved"
  # CARGO_TARGET_DIR is dropped so the harness's own `cargo test` (part kernel) builds where it always does.
  env -u CARGO_TARGET_DIR EESS_NATIVE_BIN_DIR="$CARGO_TARGET_DIR/$PROFILE" LLVM_PROFILE_FILE="$PROF/$set/$set-%p-%m.profraw" \
    "$H/harness/run-all.sh" "$@" | tee "$PROF/$set/run-all.txt" || status=$?
  rm -rf "$OUT/$set-out"; mv "$X/out" "$OUT/$set-out"
  [ -d "$OUT/harness-out.saved" ] && mv "$OUT/harness-out.saved" "$X/out"
  elapsed "coverage $set ($(ls "$PROF/$set" | grep -c profraw) profiles, $(du -sh "$PROF/$set" | cut -f1))" $s
  return $status
}
# replays: the library instrumented, then each replay with its profiles in the set `replays`; a replay that
# fails (a difference, a decline) is reported by its exit, and its profiles are kept.
replays() {
  local s=$(date +%s) status=0 tree=${COVERAGE_TREE:-$OUT/assembled/eess} set=replays
  instrumented cargo build --offline --profile binding-quick -p eess-seam-node
  ln -f "$LIB" "$CARGO_TARGET_DIR/$PROFILE/libeess_seam_node.so"
  ln -f "$LIB" "$CARGO_TARGET_DIR/binding-quick/eess-binding.node"
  elapsed "instrumented library (binding-quick)" $s
  if [ -z "${COVERAGE_TREE:-}" ]; then
    ASSEMBLED_TARGET="$CARGO_TARGET_DIR/assembled" "$REPO/proto/host-glue/assemble.sh" "$tree" > "$OUT/assemble.log" 2>&1 ||
      { tail -n 20 "$OUT/assemble.log"; exit 1; }
    elapsed "assembled tree $tree" $s
  fi
  rm -rf "$PROF/$set" "$OUT/replays-out"; mkdir -p "$PROF/$set" "$OUT/replays-out"
  local C=$REPO/proto/conformance O=$OUT/replays-out E
  # The eess clone the answers were recorded from, by its real path: through a link (a worktree's
  # eess-main/) ts-morph reads each file twice and a rule file's relative path leads elsewhere.
  E=$(cd "${EESS_ROOT:-$REPO/eess-main}" && pwd -P)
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
  { instrumented cargo test --offline --profile $PROFILE $WORKSPACE --lib --bins --tests --no-run --message-format=json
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
  view harness harness
  view replays replays
  view merged tests harness replays
  # Other parts (`slow`): reported beside, never read by the check, which needs what `all` reproduces.
  local more=$(cd "$PROF" && ls -d harness-* 2>/dev/null | tr '\n' ' ')
  if [ -n "$more" ]; then view harness-every harness $more; view merged-every tests harness replays $more; fi
  [ -f "$OUT/merged/html/html/index.html" ] && echo "HTML: $OUT/merged/html/html/index.html"
  elapsed "coverage report" $s
}
case "${1:-}" in
  tests) tests ;;
  harness) shift; harness "$@" ;;
  report) report ;;
  replays) replays ;;
  all) shift; tests; harness "$@"; replays; report ;;
  check) node "$H/code-coverage/check.mjs" "$OUT/merged/summary.per-crate.json" "$H/code-coverage/baseline.json" ;;
  clean)
    # Not `cargo llvm-cov clean --workspace`: it cleans the debug and release profiles only, and Cargo
    # refuses to clean this folder at all (it has no CACHEDIR.TAG); both failures were warnings.
    rm -rf "$PROF" "$CARGO_TARGET_DIR/$PROFILE" "$CARGO_TARGET_DIR"/*.profraw "$CARGO_TARGET_DIR"/*.profdata
    ;;
  *)
    sed -n '2,34p' "$H/code-coverage/run.sh"
    exit 2
    ;;
esac

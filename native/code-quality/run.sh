#!/usr/bin/env bash
# Code quality beyond the gate: curated clippy lints and duplication, each counted per crate and held by
# a ratchet against baseline.json; the dependency audit; mutation testing.
#   code-quality/run.sh lints        the curated lints (below) per crate, shipped code (lib, bins; not
#                                    tests), vendored code not counted (cold 2 min, warm 20 s)
#   code-quality/run.sh dup          jscpd over crates/*/src, duplicated lines per crate (2 s)
#   code-quality/run.sh report       lints, then dup
#   code-quality/run.sh check        the ratchet: the last report against baseline.json; fails when a
#                                    count grows and names it (run `report` first)
#   code-quality/run.sh deny         cargo-deny, offline: licenses (allow-list) and bans (duplicate
#                                    versions reported, not failed); the gate (deny.toml) (1 s)
#   code-quality/run.sh advisories   cargo-deny advisories: fetches the RustSec database (needs network)
#   code-quality/run.sh mutants [cargo-mutants args]
#                                    cargo-mutants on a snapshot of HEAD (.cargo/mutants.toml), in place
#                                    in that snapshot, never in this tree; e.g. `mutants -p eess-gherkin-native`
#                                    (6 min); an overnight run: see CLAUDE.md. Refuses to start below
#                                    15 GB free; when it ends, deletes its snapshot and build folder
#                                    (1 to 5.5 GB) and keeps mutants/<rev>-<shard>/mutants.out
#
# The curated lints are passed on the command line, not set in [workspace.lints]: the gate's
# `-D warnings` stays as it is, and this counts what it would otherwise fail on. Thresholds: clippy.toml.
# Needs: cargo-deny and cargo-mutants (cargo install --locked cargo-deny cargo-mutants), and jscpd in
# .harness-data/tools (npm install --prefix .harness-data/tools --ignore-scripts jscpd@5.4.3).
# Output: .harness-data/code-quality/ (lints.json, lints.txt, duplication.json, duplication.txt, jscpd/,
# mutants/). Build: .harness-data/quality-target.
set -euo pipefail
H="$(cd "$(dirname "$0")/.." && pwd)"
REPO="$(cd "$H/../.." && pwd)"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="${QUALITY_TARGET:-$REPO/.harness-data/quality-target}"
OUT="${QUALITY_OUT:-$REPO/.harness-data/code-quality}"
JSCPD="${JSCPD:-$REPO/.harness-data/tools/node_modules/.bin/jscpd}"
LINTS=(
  too_many_lines cognitive_complexity
  cast_possible_truncation cast_sign_loss cast_possible_wrap cast_lossless
  needless_pass_by_value redundant_closure_for_method_calls implicit_clone inefficient_to_string
  manual_string_new
)
mkdir -p "$OUT"
cd "$H"
elapsed() { echo "$1: $(( $(date +%s) - $2 )) s, load $(cut -d' ' -f1-3 /proc/loadavg)"; }
lints() {
  local s=$(date +%s) flags=() status=0
  for l in "${LINTS[@]}"; do flags+=(-W "clippy::$l"); done
  cargo clippy --offline --workspace --lib --bins --message-format=json -- "${flags[@]}" \
    >"$OUT/clippy.json" 2>"$OUT/clippy.log" || status=$?
  if [ $status != 0 ]; then tail -n 30 "$OUT/clippy.log"; echo "lints: clippy failed (exit $status)"; exit 1; fi
  node "$H/code-quality/lints.mjs" "$(IFS=,; echo "${LINTS[*]}")" "$OUT/lints.json" <"$OUT/clippy.json" | tee "$OUT/lints.txt"
  elapsed "lints" $s
}
dup() {
  local s=$(date +%s)
  [ -x "$JSCPD" ] || { echo "dup: no jscpd at $JSCPD (npm install --prefix $REPO/.harness-data/tools --ignore-scripts jscpd@5.4.3)"; exit 1; }
  rm -rf "$OUT/jscpd"
  # jscpd's defaults, stated: a clone is at least 50 tokens and 5 lines, of the same text.
  "$JSCPD" --format rust --min-tokens 50 --min-lines 5 --ignore '**/vendor/**,**/target/**' --absolute \
    --reporters json --output "$OUT/jscpd" --no-tips crates/*/src >"$OUT/jscpd.log" 2>&1 \
    || { tail -n 20 "$OUT/jscpd.log"; echo "dup: jscpd failed"; exit 1; }
  node "$H/code-quality/duplication.mjs" "$OUT/jscpd/jscpd-report.json" "$H/crates" "$OUT/duplication.json" | tee "$OUT/duplication.txt"
  elapsed "dup" $s
}
# mutants [cargo-mutants args]: cargo-mutants edits the files it mutates, and the tests read
# proto/conformance, eess-main and the repository root by relative paths, so it runs in place in a
# snapshot of HEAD laid out like the repository (never in this tree, never in cargo-mutants' copy of the
# workspace alone). Uncommitted changes are not in the snapshot, unless MUTANTS_FROM=worktree: then
# the files git does not ignore, as they are in this tree (named <rev>-worktree). A `--shard i/n` run gets a snapshot of
# its own, so shards run side by side; so does a run given MUTANTS_NAME (its folder's name). The sources are extracted afresh on every run, dated now (a
# mutated file restored with an older date could be taken as built). A build folder is 1 to 5.5 GB and
# eight of them filled the disk (finding 4803): a run refuses to start below MUTANTS_MIN_FREE_GB (15)
# free, and when it ends, however it ends, it deletes its snapshot and build folder and keeps only
# mutants.out.
mutants() {
  local rev tag=all snap status=0 s=$(date +%s) a free min=${MUTANTS_MIN_FREE_GB:-15}
  rev=$(git -C "$REPO" rev-parse --short HEAD)
  for a in "$@"; do case "$a" in --shard=*) tag=shard-${a#--shard=} ;; esac; done
  for ((i = 1; i < $#; i++)); do [ "${!i}" = --shard ] && { j=$((i + 1)); tag=shard-${!j}; }; done
  [ "${MUTANTS_FROM:-HEAD}" = worktree ] && rev="$rev-worktree"
  [ -n "${MUTANTS_NAME:-}" ] && tag="$MUTANTS_NAME"
  snap="$OUT/mutants/$rev-${tag//\//-of-}"
  mkdir -p "$OUT/mutants"
  free=$(df --output=avail -BG "$OUT/mutants" | tail -n 1 | tr -dc 0-9)
  if [ "$free" -lt "$min" ]; then
    echo "mutants: $free GB free under $OUT/mutants, below $min GB: not started (a build folder is 1 to 5.5 GB)"
    return 1
  fi
  mkdir -p "$snap"
  # Expanded now: at exit the function's locals are gone.
  trap "rm -rf '$snap/target' '$snap/proto' '$snap/tools' '$snap/eess-main' '$snap/.harness-data'" EXIT
  trap 'exit 130' INT TERM HUP
  rm -rf "$snap/proto" "$snap/tools"
  if [ "${MUTANTS_FROM:-HEAD}" = worktree ]; then
    (cd "$REPO" && git ls-files -z --cached --others --exclude-standard native proto/conformance tools \
      | tar --null --ignore-failed-read -T - -c) | tar -x -m -C "$snap"
  else
    git -C "$REPO" archive HEAD native proto/conformance tools | tar -x -m -C "$snap"
  fi
  ln -sfn "$REPO/eess-main" "$snap/eess-main"
  (cd "$snap/native" && CARGO_TARGET_DIR="$snap/target" cargo mutants --config "$H/.cargo/mutants.toml" --in-place --output "$snap" "$@") || status=$?
  echo "mutants: $snap/mutants.out (missed.txt, caught.txt, timeout.txt, unviable.txt); the snapshot and build folder are deleted on exit"
  elapsed "mutants ($rev, $tag)" $s
  return $status
}
case "${1:-}" in
  lints) lints ;;
  dup) dup ;;
  report) lints; dup ;;
  check) node "$H/code-quality/check.mjs" "$OUT/lints.json" "$OUT/duplication.json" "$H/code-quality/baseline.json" ;;
  deny) cargo deny --offline check licenses bans ;;
  advisories) cargo deny check advisories ;;
  mutants) shift; mutants "$@" ;;
  *)
    sed -n '2,25p' "$H/code-quality/run.sh"
    exit 2
    ;;
esac

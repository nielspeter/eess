# scripts/bench: the speed rows over zod, hono and ky

The rows "245 rules over zod / hono / ky" in the root [README](../../README.md#native-in-10) and the
[Performance](../../packages/ts/README.md#performance) table of eess-ts come from this folder. It is
a benchmark, not a gate: no CI job runs it.

## What it measures

`run.mjs` times `eess-ts check <rule file> --format json`, the command a user runs, over three
open-source projects at the commits the README names: [zod](https://github.com/colinhacks/zod)
4.6.7 (`d40c329`), [hono](https://github.com/honojs/hono) v4.13.23 (`717dc17`) and
[ky](https://github.com/sindresorhus/ky) v2.2.0 (`3541888`). Six cases, two rule files on each
project:

| rule file            | rules | what it covers                                                               |
| -------------------- | ----: | ---------------------------------------------------------------------------- |
| `rest.rules.ts`      |   245 | modules, classes, slices, types, JSX, function bodies and tsconfig           |
| `functions.rules.ts` |   110 | `functions()`: its predicates and conditions, and the function-level presets |

Each rule is written to find something, so every run exits 1 with thousands of findings. A rule file
reads the project from `EESS_BENCH_TSCONFIG`: zod's `tsconfig.json`, ky's `tsconfig.json`, and for
hono `tsconfig.build.json` (rest) and `tsconfig.spec.json` (functions). The projects' own
dependencies are not installed, as when the README's numbers were taken.

For each eess it is given, it copies the rule files beside a `node_modules` link to that eess, so
the rule file imports the eess whose command line runs it, and runs every case in a warm-up round
and then 5 measured rounds. In each round the eess sides run one case back to back, which goes first
turning by round and by case. It records wall time and the peak resident memory of the largest
process, from GNU time (`/usr/bin/time -f '%e %M'`) where there is one, otherwise from the clock and
each Node process's own `process.resourceUsage().maxRSS`. It prints a Markdown table of medians and
ranges, with each run's exit code and finding count, and writes every run to
`results-<time>.json` in its cache folder.

## Running it

It needs git, the network (git fetches each project at its commit, npm installs a published eess)
and Node 24. From a built checkout (`npm ci && npm run build`):

```bash
# this checkout only
node scripts/bench/run.mjs

# 0.22 against this checkout, as the README compares them (0.22 published eess-ts 0.16.0)
node scripts/bench/run.mjs --eess 0.22=npm:0.16.0 --eess 1.0=.

# a second built checkout instead of a published version, and only the ky cases
node scripts/bench/run.mjs --eess old=../eess-old --eess new=. --cases rest-ky,functions-ky
```

`--eess <label>=<where>` names an eess to time, as a built checkout or as `npm:<version>` of
`@nielspeter/eess-ts`, installed into the cache. `--rounds` sets the measured rounds (5), `--cases`
picks cases, and `--cache` the folder for the projects, the staged rule files, each run's output and
the results (default `$XDG_CACHE_HOME/eess-bench`, or `~/.cache/eess-bench`; outside the checkout,
whose `check:corpus` indexes every file in it). The JSON output of a zod run is over 100 MB.

The full run of 0.22 against 1.0 takes about 50 minutes, nearly all of it 0.22 over zod and hono.

## Reading the numbers

The numbers depend on the machine: its CPU, its memory, Node's version, and whatever else is running.
The README's were taken on a 12-thread Linux machine (Intel i5-12500T, 30 GB, Node 24) at low load;
on another machine expect other seconds and megabytes, and compare the two sides' ratio, not the
README's absolute figures. Run it on a quiet machine: a busy one slows each side by a different
amount. The finding counts of 0.22 and 1.0 differ a little on some cases, where 1.0 fixes a finding
on purpose ([Migrating to 1.0](../../docs/migrating-to-1.0.md)).

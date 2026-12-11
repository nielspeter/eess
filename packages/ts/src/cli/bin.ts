#!/usr/bin/env node
import { exitOnRefusal } from '@nielspeter/eess/internal'
import { run } from './index.js'

// A command line is a run alone over a whole project: the handles it makes judge on the machine's
// cores, where a library inside a test runner keeps its few (finding 4300). Asked only when a
// command is named, so `--help` and `--version` load nothing of the kernel.
if (process.argv.slice(2).some((a) => !a.startsWith('-'))) {
  await import('../native-glue.js')
  ;(await import('@nielspeter/eess/internal')).nativeJudgeOnCores()
} // the native host glue first (finding 5161)
// A refusal of the native engine ends the run as a configuration error, not a crash (finding 6111).
run(process.argv.slice(2)).catch(exitOnRefusal)

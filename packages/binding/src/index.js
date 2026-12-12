// The library of eess's native engines for this platform, as napi's generated loader picks it: the
// file `npm run build:native` writes into this package (`eess-binding.<platform>.node`), else the
// platform package npm installed from `optionalDependencies` (`@nielspeter/eess-binding-<platform>`,
// written into package.json by the publish job). Throws when neither loads, each attempt's error the
// cause of the next, so `load.cjs` can say why (finding 6109).
'use strict'

/** This platform as the platform packages name it: `linux-x64-gnu`, `darwin-arm64`, `win32-x64-msvc`. */
function platform() {
  const at = `${process.platform}-${process.arch}`
  if (process.platform === 'linux') {
    const glibc = process.report?.getReport?.()?.header?.glibcVersionRuntime
    return `${at}-${glibc ? 'gnu' : 'musl'}`
  }
  return process.platform === 'win32' ? `${at}-msvc` : at
}

const here = platform()
let library
let beside
try {
  library = require(`../eess-binding.${here}.node`)
} catch (error) {
  beside = error
}
if (library === undefined) {
  try {
    library = require(`@nielspeter/eess-binding-${here}`)
  } catch (error) {
    error.cause ??= beside
    throw new Error(`no library of eess's native engines loaded for ${here}`, { cause: error })
  }
}
module.exports = library
module.exports.__napiBindingTarget = 'native'

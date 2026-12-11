//! Where the runners stage what they run: outside the repository (finding 6132), on a disk.
//!
//! eess's corpus gate (`check:corpus`) indexes every file under the repository but a few folders
//! (`node_modules`, `.git`, `dist`, `coverage` and three more), so copies of eess's tree staged
//! inside it made its code pointers ambiguous after a local `cargo test`. The runners stage in the
//! user's cache folder instead, in a folder of the checkout's own, so two checkouts on one machine
//! stage apart. Where the stage sits changes no answer: a path glob reads no folder above the
//! project (finding 6138), so a stage under a folder whose name starts with a dot or not, on a disk
//! or a `tmpfs`, gives the same comparisons (finding 6137's four stages).

use std::path::{Path, PathBuf};

/// The runners' scratch folder for the checkout at `repo`: `EESS_NATIVE_SCRATCH` when set, else
/// `eess-native/<hash of repo's real path>` in `XDG_CACHE_HOME`, or `~/.cache`, or (with neither)
/// the system's temporary folder; made, and named by its real path.
pub fn scratch(repo: &Path) -> PathBuf {
    let dir = std::env::var_os("EESS_NATIVE_SCRATCH").map_or_else(
        || {
            // FNV-1a, 64 bits, of the checkout's real path: the same checkout always stages in the
            // same folder (`eess-root.mjs`' `scratch()` is the same folder).
            let repo = std::fs::canonicalize(repo).unwrap_or_else(|_| repo.to_path_buf());
            let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
            for byte in repo.as_os_str().as_encoded_bytes() {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
            let absolute =
                |v: std::ffi::OsString| Some(PathBuf::from(v)).filter(|p| p.is_absolute());
            let cache = std::env::var_os("XDG_CACHE_HOME")
                .and_then(absolute)
                .or_else(|| {
                    std::env::var_os("HOME")
                        .and_then(absolute)
                        .map(|home| home.join(".cache"))
                })
                .unwrap_or_else(std::env::temp_dir);
            cache.join("eess-native").join(format!("{hash:016x}"))
        },
        PathBuf::from,
    );
    let _ = std::fs::create_dir_all(&dir);
    std::fs::canonicalize(&dir).unwrap_or(dir)
}

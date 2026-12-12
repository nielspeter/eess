//! `diff-aware.ts`: report only the findings in files changed since a base branch.
use std::collections::HashSet;

use crate::paths;
use crate::session::Session;
use crate::violation::Violation;

/// `DiffFilter`. `changed: None` is git having failed: every violation is reported.
pub struct DiffFilter {
    changed: Option<HashSet<String>>,
    pub base_branch: String,
}

impl DiffFilter {
    pub fn new(changed: Option<HashSet<String>>, base_branch: &str) -> Self {
        Self {
            changed,
            base_branch: base_branch.to_string(),
        }
    }

    /// `filterToChanged`: a configuration finding is kept wherever it is. A `file` the host holds
    /// is never one of the changed files (`files.has(v.file)` reads no member of it, finding 5873).
    /// Whether [`DiffFilter::filter_to_changed`] keeps the finding, read where it lies (finding
    /// 6184).
    pub fn keeps(&self, v: crate::rows::Shown<'_>) -> bool {
        let Some(files) = &self.changed else {
            return true;
        };
        v.bypass_filters()
            || (v.held("file").is_none() && files.contains(v.file()))
            || v.related_files()
                .is_some_and(|r| r.iter().any(|f| files.contains(f)))
    }

    pub fn filter_to_changed(&self, violations: Vec<Violation>) -> Vec<Violation> {
        let Some(files) = &self.changed else {
            return violations;
        };
        violations
            .into_iter()
            .filter(|v| {
                v.bypass_filters
                    || (v.held("file").is_none() && files.contains(&v.file))
                    || v.related_files
                        .as_ref()
                        .is_some_and(|r| r.iter().any(|f| files.contains(f)))
            })
            .collect()
    }

    /// A `DiffFilter` a host made (`diffAware(base)`), as it hands it over:
    /// `{"changed": [<absolute path>…] | null, "baseBranch": "<branch>"}`.
    /// Either given whole or held (`{"$held": <id>}`, [`crate::held`]).
    pub fn from_host(given: &serde_json::Value) -> Result<Self, String> {
        crate::held::reading(given, Self::from_data)?
    }

    fn from_data(given: &serde_json::Value) -> Result<Self, String> {
        let changed = match &given["changed"] {
            serde_json::Value::Null => None,
            serde_json::Value::Array(files) => Some(
                files
                    .iter()
                    .map(|f| f.as_str().map(str::to_string))
                    .collect::<Option<HashSet<String>>>()
                    .ok_or("a diff whose changed files are not all text")?,
            ),
            _ => return Err("a diff with no changed list".to_string()),
        };
        let base = given["baseBranch"]
            .as_str()
            .ok_or("a diff with no baseBranch")?;
        Ok(Self::new(changed, base))
    }

    /// What the filter holds, as a host keeps it between calls ([`DiffFilter::from_host`] reads it
    /// back): `{"changed": [<absolute path>…] | null, "baseBranch"}`, the files in their order.
    pub fn to_host(&self) -> serde_json::Value {
        let changed = self.changed.as_ref().map(|c| {
            let mut files: Vec<&String> = c.iter().collect();
            files.sort();
            files
        });
        serde_json::json!({ "changed": changed, "baseBranch": self.base_branch })
    }

    /// `size`: how many files changed, `-1` when git could not say.
    pub fn size(&self) -> i64 {
        self.changed
            .as_ref()
            .map_or(-1, |c| i64::try_from(c.len()).unwrap_or(i64::MAX))
    }
}

/// `diffAware(baseBranch)`: `git diff --name-only <base>...HEAD` in the working directory.
pub fn diff_aware(session: &mut Session, base_branch: &str) -> DiffFilter {
    let range = format!("{base_branch}...HEAD");
    let ran = std::process::Command::new("git")
        .args(["diff", "--name-only", &range])
        .current_dir(&session.cwd)
        .stdin(std::process::Stdio::piped())
        .output();
    let ran = match ran {
        // The first line of Node's error message for each way the command fails: one that could
        // not start is named by libuv's code (`spawnSync git ENOENT`, `ENOTDIR`, …).
        Err(error) => {
            let code = error
                .raw_os_error()
                .and_then(crate::js::uv)
                .map_or("UNKNOWN", |(code, _)| code);
            Err(format!("spawnSync git {code}"))
        }
        Ok(output) if !output.status.success() => {
            Err(format!("Command failed: git diff --name-only {range}"))
        }
        Ok(output) => Ok(output),
    };
    let ran = match ran {
        Ok(output) => output,
        Err(failure) => {
            session.write_stderr(&format!("[eess] Could not run git diff against '{base_branch}' ({failure}). All violations will be reported."));
            return DiffFilter::new(None, base_branch);
        }
    };
    let output = String::from_utf8_lossy(&ran.stdout).into_owned();
    let output = crate::js::trim(&output);
    if output.is_empty() {
        return DiffFilter::new(Some(HashSet::new()), base_branch);
    }
    DiffFilter::new(
        Some(
            output
                .split('\n')
                .map(|relative| paths::resolve(&session.cwd, relative))
                .collect(),
        ),
        base_branch,
    )
}

#[cfg(test)]
mod tests {
    use super::DiffFilter;
    use serde_json::json;

    /// A filter a host hands over: no changed list (git could not say), a list, or neither of
    /// those, refused.
    #[test]
    fn a_host_s_filter_is_read_or_refused() {
        let read = |v| DiffFilter::from_host(&v).map(|f| f.size());
        assert_eq!(
            read(json!({ "changed": null, "baseBranch": "main" })),
            Ok(-1)
        );
        assert_eq!(
            read(json!({ "changed": ["/a", "/b"], "baseBranch": "main" })),
            Ok(2)
        );
        assert!(read(json!({ "changed": [1], "baseBranch": "main" })).is_err());
        assert!(read(json!({ "changed": "x", "baseBranch": "main" })).is_err());
        assert!(read(json!({ "changed": [] })).is_err());
    }
}

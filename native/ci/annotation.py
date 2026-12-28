"""An annotation of a run in a subfolder of its repository lands on the file it is about (bug 1091).

    python native/ci/annotation.py

GitHub's page of workflow commands says an annotation "can associate the message with a particular file in your repository"
and does not say what its `file` is read from; its page of variables says `GITHUB_WORKSPACE` is "the default location of your
repository when using the" checkout action. So that `file` is read from the repository's folder is inferred, and this shows it
where it can be seen: `eess check --format github` is run in `native/ci/annotated`, a project two folders down, whose one
finding is at `lending/loans.py`, line 3. In a GitHub Actions run the annotation must name the file from the workspace
(`native/ci/annotated/lending/loans.py`), and this fails where it does not. The annotation itself is not written to the job's
log: the pull request that added this step wrote it once, as a notice, and what GitHub attached it to is in bug 1091's record.

Outside such a run (`GITHUB_WORKSPACE` not set) the file is named from the working folder, as it always was, and that is held
too. Run by the Python of an environment that holds eess-py. Standard library only."""

from __future__ import annotations

import os
import pathlib
import subprocess
import sys

PROJECT = pathlib.Path(__file__).resolve().parent / "annotated"
FILE = "lending/loans.py"


def main() -> int:
    workspace = os.environ.get("GITHUB_WORKSPACE")
    ran = subprocess.run([sys.executable, "-m", "eess", "check", "rules.py", "--format", "github"], cwd=PROJECT, capture_output=True, text=True)
    lines = [line for line in ran.stdout.splitlines() if line.startswith("::")]
    if ran.returncode != 1 or len(lines) != 1:
        print(f"annotation: `eess check` was to find one thing and exit 1; it exited {ran.returncode}:\n{ran.stdout}{ran.stderr}", file=sys.stderr)
        return 1
    held = workspace is not None and PROJECT.is_relative_to(pathlib.Path(workspace).resolve())
    file = (PROJECT / FILE).relative_to(pathlib.Path(workspace).resolve()).as_posix() if workspace is not None and held else FILE
    expected = f"::error file={file},line=3,"
    if not lines[0].startswith(expected):
        print(f"annotation: the annotation was to begin `{expected}`, and is:\n{lines[0]}", file=sys.stderr)
        return 1
    where = f"the workspace {workspace}" if held else "the working folder (no workspace holds it)"
    print(f"✓ annotation: 1 annotation of 1 finding, its file named from {where}: {file}, line 3")
    return 0


if __name__ == "__main__":
    sys.exit(main())

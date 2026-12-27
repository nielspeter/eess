"""Writes the inputs of the parser corpus (cases/py-parse/ruff/inputs/): the Python sources Ruff's own parser
is tested on, valid and not, as they are at the commit the vendored crates are from, with Ruff's licence
beside them (plan 0686, task 9).

    python3 -I ruff_inputs.py <a clone of Ruff that holds that commit>

`wide.py clone` makes one, `<its cache>/ruff`. Then `parse.py` records CPython's answer for each.
"""

import io
import pathlib
import re
import shutil
import subprocess
import sys
import tarfile

NATIVE = pathlib.Path(__file__).resolve().parents[3]
SET = NATIVE / "conformance" / "cases" / "py-parse" / "ruff"
CRATE = NATIVE / "crates" / "eess-py-native"
RESOURCES = "crates/ruff_python_parser/resources"


def main() -> None:
    # The commit the crate's manifest says its vendored crates are from.
    commit = re.findall(r"\b[0-9a-f]{40}\b", (CRATE / "Cargo.toml").read_text(encoding="utf-8"))[0]
    archive = subprocess.run(
        ["git", "-C", sys.argv[1], "archive", "--format=tar", commit, RESOURCES], check=True, capture_output=True
    ).stdout
    inputs = SET / "inputs"
    shutil.rmtree(inputs, ignore_errors=True)
    count = 0
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        for member in tar:
            if member.isfile() and member.name.endswith(".py"):
                to = inputs / pathlib.PurePosixPath(member.name).relative_to(RESOURCES)
                to.parent.mkdir(parents=True, exist_ok=True)
                to.write_bytes(tar.extractfile(member).read())
                count += 1
    shutil.copyfile(CRATE / "vendor" / "ruff" / "ruff_python_parser" / "LICENSE", SET / "LICENSE")
    print(f"{count} sources of Ruff at {commit}")


if __name__ == "__main__":
    main()

import json
import sys


def put(name: str) -> None:
    # Only beside another finder, for the recorder runs each import without one, and there eess-py passes this import: bug 0974.
    if any("_EditableFinder" in str(finder) for finder in sys.meta_path):
        sys.modules[name + ".sub"] = json

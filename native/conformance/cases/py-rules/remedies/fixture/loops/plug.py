import importlib
import sys

NAME = sys.argv[1] if len(sys.argv) > 1 else "shared"
PLUGIN = importlib.import_module(NAME)

import sys
from importlib import import_module

(run := import_module)(sys.argv[1])

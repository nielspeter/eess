import os

from gated.gate import run as other
from lib_gone.format import run

if os.name:
    held = run.cache
else:
    held = other
held("A")

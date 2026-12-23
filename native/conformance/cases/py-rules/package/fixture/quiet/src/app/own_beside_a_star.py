import importlib

from lib.names import *

importlib.import_module("lib")
globals()["__pack" + "age__"] = "other"

from .util import WHO

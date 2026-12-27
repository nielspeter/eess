"""The one text a call is given, and what is none."""
import importlib
from importlib import import_module

importlib.import_module("a.b")
import_module('a' ".b")
import_module(r"a\b")
import_module("""a
b""")
import_module(("a.b"))
import_module(".b", "a")
import_module(".b", package="a")
import_module(name="a.b")
import_module("a." + name)
import_module(f"a.{name}")
import_module(b"a.b")
import_module(*["a.b"])
import_module()
import_module(None)
__import__("a.b")
(import_module)("a.b")
"a.b".join("c")
getattr(importlib, "import_module")("a.b")
import_module("\ud800")
import_module("�")
import_module("\N{BULLET}")

import importlib
from importlib import __import__ as load

importlib.__import__("app." "db", {})
load(f"app.{__name__}")

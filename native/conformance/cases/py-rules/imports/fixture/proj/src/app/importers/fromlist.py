held = __import__("app", fromlist=["db"])
both = __import__("app", globals(), locals(), ("db", "schemas"), 0)
NAMES = ["db"]
some = __import__("app", fromlist=NAMES)
near = __import__("", globals(), locals(), ["dyn"], 1)
none = __import__("app", fromlist=[])
star = __import__("app", fromlist=["*"])

import os

[os.getenv][0]("A")
(lambda: os.getenv)()("A")
getattr(os, "getenv")("A")

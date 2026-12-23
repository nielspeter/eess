class R:
    def __init__(self, **k):
        for n, v in k.items(): setattr(self, n, v)
R(**{"__pack" + "age__": "other"})
from .util import WHO

class R:
    def clone(self):
        new = R()
        for k, v in vars(self).items(): setattr(new, k, v)
        return new
r = R(); r.a = 1; r.clone()
from .util import WHO

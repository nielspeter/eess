import sys
import helpers


class Held:
    frame = sys._getframe()


helpers.on_frame(Held.frame, "__pack" + "age__", "other")

from .util import WHO

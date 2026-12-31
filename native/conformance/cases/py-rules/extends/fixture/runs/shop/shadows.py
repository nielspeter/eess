"""A class of its own by a builtin's name, only where a condition holds."""

import sys

if sys.flags.optimize:

    class Exception:
        pass

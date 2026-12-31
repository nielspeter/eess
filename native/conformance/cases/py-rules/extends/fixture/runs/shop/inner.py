"""A class's own name beside the module's."""

import sys


class Base:
    pass


class Holds:
    if sys.flags.optimize:

        class Base:
            pass

    class Of(Base):
        pass


class Own:
    class Base:
        pass

    class Of(Base):
        """Of the class's own, which is not the module's."""

"""A name that one of two packages gives."""

try:
    from absent.orm import Model as Root
except ImportError:
    from elsewhere import Model as Root


class OfRoot(Root):
    pass

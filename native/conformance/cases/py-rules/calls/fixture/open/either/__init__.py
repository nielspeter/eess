try:
    from .legacy import old
except ImportError:
    from .new import old

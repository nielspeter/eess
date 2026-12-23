import sys


def frames():
    frame = sys._getframe(1)
    while frame:
        yield frame.f_globals["__name__"]
        frame = frame.f_back


def caller():
    """The module of `app` that is being imported."""
    return sys.modules[next(name for name in frames() if name.startswith("app."))]


def on_frame(frame, k, v):
    frame.f_globals[k] = v


def call(f, k, v):
    f(caller(), k, v)

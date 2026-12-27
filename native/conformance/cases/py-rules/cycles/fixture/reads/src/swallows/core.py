import contextlib
import swallows.sub

with contextlib.suppress(ImportError):
    raise ImportError
    import swallows.late
kept = swallows.late.X

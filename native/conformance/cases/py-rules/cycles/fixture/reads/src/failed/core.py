import failed.sub

try:
    raise ImportError
    import failed.late
except ImportError:
    kept = failed.late.X
else:
    kept = None

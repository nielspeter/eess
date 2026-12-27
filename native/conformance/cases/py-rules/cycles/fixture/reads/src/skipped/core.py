import skipped.sub

try:
    if not skipped:
        import skipped.late
except ImportError:
    kept = None
else:
    kept = skipped.late.X

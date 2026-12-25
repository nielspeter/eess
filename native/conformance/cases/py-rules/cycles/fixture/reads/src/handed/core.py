try:
    import no_such_module as late
except ImportError:
    from handed import late
kept = late.X

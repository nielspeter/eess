try:
    from myapp.infrastructure import db
except ImportError:
    db = None

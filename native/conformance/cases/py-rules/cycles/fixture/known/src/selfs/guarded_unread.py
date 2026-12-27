def kind():
    return ImportError
if not __name__:
    X = 1
try:
    from .guarded_unread import X
except kind():
    X = 2

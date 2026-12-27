try:
    from extra.errors import Failed
except ImportError:
    Failed = Exception

try:
    from extra.errors import Several
except ImportError:
    Several = (ValueError, OSError)

try:
    from extra.errors import Third
except ImportError:
    Third = None


def once():
    try:
        work()
    except Failed:
        pass


def twice():
    try:
        work()
    except Several:
        pass


def thrice():
    try:
        work()
    except Third:
        pass

from errors import ONE, RETRYABLE


def retries(go):
    try:
        go()
    except RETRYABLE:
        pass


def one(go):
    try:
        go()
    except ONE:
        pass

from errors import RETRYABLE


def retries(go):
    try:
        go()
    except RETRYABLE:
        pass

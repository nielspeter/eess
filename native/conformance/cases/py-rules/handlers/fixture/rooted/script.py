import sys

if sys.version_info >= (3, 12):

    class Err(ValueError):
        pass

else:
    Err = Exception


def swallows(go):
    try:
        go()
    except Err:
        pass

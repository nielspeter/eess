from errors import ANY


def swallows(go):
    try:
        go()
    except ANY:
        pass

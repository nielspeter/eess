COUNT = 0


def bump():
    global COUNT, NEW
    COUNT += 1
    NEW = COUNT


def outer():
    value = 0

    def middle():
        def inner():
            nonlocal value
            value += 1
        return inner

    class Holder:
        global COUNT
        COUNT = 2

    return middle, Holder

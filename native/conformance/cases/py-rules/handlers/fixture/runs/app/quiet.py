import logging
import sys

log = logging.getLogger(__name__)
failed = 0


def passes(go, flag):
    try:
        go()
    except Exception:
        pass


def says_why(go, flag):
    try:
        go()
    except Exception:
        """A docstring is no answer."""
        ...  # nor is a comment


def returns_a_constant(go, flag):
    try:
        go()
    except Exception:
        return -1


def returns_a_name(go, flag):
    try:
        go()
    except Exception:
        return flag


def assigns(go, flag):
    value = 1
    try:
        go()
    except Exception as error:
        value = None
    return value


def counts(go, flag):
    global failed
    try:
        go()
    except Exception:
        failed += 1


def breaks(go, flag):
    while True:
        try:
            go()
        except Exception:
            break


def continues(go, flag):
    for _ in (1, 2):
        try:
            go()
        except Exception:
            continue


def imports_another(go, flag):
    try:
        go()
    except Exception:
        import json


def chooses(go, flag):
    try:
        go()
    except Exception:
        if flag:
            value = 1
        else:
            value = 2


def defines_one_that_raises(go, flag):
    try:
        go()
    except Exception as error:
        def later():
            log.error(error)
            raise error


def defines_a_class(go, flag):
    try:
        go()
    except Exception:
        class Empty:
            def read(self):
                return log.error("no")


def names_it_again(go, flag):
    try:
        go()
    except Exception as error:
        error = None


def is_a_lambda(go, flag):
    try:
        go()
    except Exception:
        return lambda: log.error("later")


def tries_again(go, flag):
    try:
        go()
    except Exception:
        try:
            flag.missing
        except AttributeError:
            pass

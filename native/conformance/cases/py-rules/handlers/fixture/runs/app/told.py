import logging
import sys

log = logging.getLogger(__name__)
log.addHandler(logging.NullHandler())
log.propagate = False


def register(function):
    return function


def logs(go, flag):
    try:
        go()
    except Exception:
        log.exception("no")


def raises_again(go, flag):
    try:
        go()
    except Exception:
        raise


def raises_another(go, flag):
    try:
        go()
    except Exception as error:
        raise RuntimeError("no") from error


def raises_on_one_path(go, flag):
    try:
        go()
    except Exception:
        if flag:
            raise
        return None


def asserts(go, flag):
    try:
        go()
    except Exception:
        assert flag, "no"


def returns_it(go, flag):
    try:
        go()
    except Exception as error:
        return error


def writes_it(go, flag):
    try:
        go()
    except Exception as error:
        return f"{error}"


def keeps_it(go, flag):
    kept = {}
    try:
        go()
    except Exception as error:
        kept["last"] = error


def reads_of_it(go, flag):
    try:
        go()
    except Exception as error:
        return error.args


def calls_anything(go, flag):
    try:
        go()
    except Exception:
        return dict()


def defines_a_registered_one(go, flag):
    try:
        go()
    except Exception:
        @register
        def later():
            pass


def defines_one_with_it(go, flag):
    try:
        go()
    except Exception as error:
        def later(of=error):
            pass


def defines_a_class_of_it(go, flag):
    try:
        go()
    except Exception as error:
        class Failed:
            last = error


def gathers_it(go, flag):
    try:
        go()
    except Exception as error:
        return [error for _ in (1,)]

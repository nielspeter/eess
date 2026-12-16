def peel(func):
    while func:
        func = func.__func__
        func = func.func
        func = func.fget
        func = func.fset
        func = func.fdel
        func = func.__wrapped__
    return func()

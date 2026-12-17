class Loader:
    def load(self):
        try:
            self.read()
        except OSError as error:
            self.last = error
        except ValueError as error:
            del error
        except KeyError:
            assert self.ready
        except TypeError as error:
            def later():
                return error

            self.later = later
        except LookupError as error:
            def kept(given=error):
                return given
        except EOFError:
            @cached
            def again():
                pass
        except BufferError:
            def counted(*, start=count()):
                pass
        except MemoryError as error:
            class Held:
                value = error
        except NameError:
            class Made(make()):
                pass
        except SystemError:
            class Plain:
                def inside(self):
                    raise RuntimeError(call())
        except RuntimeError as error:
            error = None
        except ImportError:
            @registered
            class Registered:
                pass
        except ArithmeticError as error:
            return f"{error}"
        except AttributeError as error:
            return lambda: error

    try:
        size = measure()
    except Exception:
        size = 0


def outer():
    def inner():
        try:
            pass
        except Exception as error:
            return [error for _ in "a"]

    return inner


try:
    import fast
except Exception as fast:
    print(fast)

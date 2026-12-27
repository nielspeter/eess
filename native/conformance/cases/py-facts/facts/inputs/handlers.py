def work(items):
    for item in items:
        try:
            item.run()
        except Exception:
            continue
        except (ValueError, BaseException) as error:
            log(error)
        except errors.Exception:
            break
        except:
            raise

    try:
        risky()
    except KeyError:
        "a reason the error is fine"
        pass
    except LookupError:
        ...
    except (TypeError, AttributeError) as e:
        return None
    except OSError:
        return -1
    except ArithmeticError:
        def later():
            raise RuntimeError()
        handler = lambda: notify()
    except RuntimeError:
        raise ValueError("wrapped") from None

    try:
        try:
            inner()
        except ImportError:
            pass
    except* ExceptionGroup as group:
        b"bytes is no reason"
    except* OSError:
        report()


try:
    import optional
except ModuleNotFoundError:
    optional = None


def more():
    try:
        risky()
    except Exception:
        f"an f-string is no reason {code}"
    except ValueError:
        class Local:
            raise RuntimeError(call())
    except KeyError:
        return 0
    except TypeError:
        return
    except LookupError:
        return (None, None)
    except errors[0]:
        pass
    except NameError:
        return fallback

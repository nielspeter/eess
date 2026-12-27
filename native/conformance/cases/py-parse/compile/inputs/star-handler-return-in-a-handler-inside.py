def f():
    try: pass
    except* B:
        try: pass
        except C: return

try:
    import a
except* ImportError:
    import b

try:
    import c
except (ValueError, errors.ModuleNotFoundError) as e:
    import d
else:
    import e
finally:
    import f

try:
    import g
except:
    import h

try:
    try:
        import i
    except KeyError:
        import j
except ImportError:
    import k

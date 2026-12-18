def loads(text: str) -> None: ...


try:
    from _accel import loads
except ImportError:
    pass

loads("A")

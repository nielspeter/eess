"""What each call is given, in the order written."""
import functools

nothing()
f(a, *rest, key=1, **more)
f(key=1, *rest)
f(*rest, a, key=1, *others, other=2, **more, last=3)
f(a, b,)
f( a , key = b )
f((a), (b, c), key=(d))
f(
    a,  # the first
    key={
        "one": 1,
        "two": [2,
                3],
    },
)
f("""a
b""", key="c" "d")
f(g(h(1), key=2), key=g(3))(4)
f("a" "b", "a"
  "b", key='c')
f(x for x in y)
f( x for x in y )
f(
    x  # each
    for x in y
)
f((x for x in y), z)
f(lambda x, *y: g(x), key=lambda: None)
f(a := 1, not b, a if b else c, -1, True, None, ...)
f(f"{g(a, key=1)!r}", key=b"x")
f("æ", ø, key="å", ﬁn=ﬁn)
f(await_ + 1, *[1, 2], **{"a": 1})
f(a)[0](b, key=c).d(e)


@functools.cache
@app.route("/", methods=["GET"])
@functools.lru_cache()
@plain
@made(1)(2)
def decorated(): ...


@register
@register(name="x")
class Decorated(Base, metaclass=Meta(1)): ...


async def waits():
    return await g(await h(1), key=[z async for z in y])

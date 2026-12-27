"""The order in which CPython's table meets the scopes of one statement, which is not always the text's."""


def named(name):
    return lambda value: value


table = {(lambda key_1: key_1): (lambda value_1: value_1), (lambda key_2: key_2): [value_2 for value_2 in table]}
pairs = {(lambda key: key): (lambda value: value) for element in table}
table[(lambda index: index)] = (lambda assigned: assigned)
table[(lambda first: first)] = table[(lambda second: second)] = [third for third in table]
table[(lambda added_to: added_to)] += (lambda added: added)
for table[(lambda target: target)] in (lambda gone_through: gone_through)():
    (lambda body: body)
with (lambda context: context)() as table[(lambda entered: entered)]:
    pass
(given := (lambda inside: inside))
named((lambda positional: positional), *(lambda unpacked: unpacked)(), key=(lambda keyword: keyword))
(lambda chosen: chosen) if (lambda asked: asked) else (lambda other: other)
[*(lambda in_a_list: in_a_list)(), (lambda after: after)]


@named(lambda decorator: decorator)
def function(
    a: (lambda of_a: of_a) = (lambda default: default),
    *args: (lambda of_args: of_args),
    b: (lambda of_b: of_b) = (lambda keyword_default: keyword_default),
    **kwargs: (lambda of_kwargs: of_kwargs),
) -> (lambda returned: returned):
    return a


@named(lambda class_decorator: class_decorator)
class Class(named(lambda base: base), metaclass=(lambda meta: meta)):
    attribute: (lambda annotation: annotation) = (lambda attribute_value: attribute_value)


def body():
    try:
        (lambda tried: tried)
    except (lambda caught: caught)():
        (lambda handled: handled)
    else:
        (lambda otherwise: otherwise)
    finally:
        (lambda at_last: at_last)
    match table:
        case [first] if (lambda guard: guard):
            (lambda matched: matched)

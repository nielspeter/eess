try:
    input = raw_input
except NameError:
    pass


def use(input) -> None:
    input("A")

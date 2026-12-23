"""What runs on a schedule."""


def task(function):
    return function


def tasks() -> None: ...


@task
def send(): ...

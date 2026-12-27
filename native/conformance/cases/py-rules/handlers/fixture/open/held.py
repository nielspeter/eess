import importlib

alone = importlib.import_module("json")
name = "json"
partly = importlib.import_module("json")
partly = importlib.import_module(name)


def of_the_module(go):
    try:
        go()
    except alone:
        pass


def of_one_call_of_two(go):
    try:
        go()
    except partly:
        pass

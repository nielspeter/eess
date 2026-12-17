from gone import Exception, Other
from gone import *


def by_name():
    try:
        work()
    except Exception:
        pass


def by_another():
    try:
        work()
    except Other:
        return None


def told():
    try:
        work()
    except Exception as error:
        print(error)

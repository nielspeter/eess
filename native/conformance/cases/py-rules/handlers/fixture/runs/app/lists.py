from app import errors

A_LIST = [ValueError, Exception]
A_SET = {ValueError, Exception}
A_DICT = {ValueError: 1, Exception: 2}
MADE = [each for each in A_LIST]
TAKEN = (*A_LIST,)
GROWN = (ValueError,)
GROWN += (*A_LIST,)
TEXT = "unread"


def a_list(go, flag):
    try:
        go()
    except (*A_LIST,):
        pass


def a_set(go, flag):
    try:
        go()
    except (*A_SET,):
        pass


def a_dict(go, flag):
    try:
        go()
    except (*A_DICT,):
        pass


def a_made_one(go, flag):
    try:
        go()
    except (*MADE,):
        pass


def a_tuple_of_one(go, flag):
    try:
        go()
    except TAKEN:
        pass


def a_tuple_grown_by_one(go, flag):
    try:
        go()
    except GROWN:
        pass


def one_of_another_module(go, flag):
    try:
        go()
    except (*errors.LISTED,):
        pass

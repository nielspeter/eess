import json
import socket
from json import JSONDecodeError as Exceptional

from app import AppError, errors

Alias = ValueError


def one(go, flag):
    try:
        go()
    except ValueError:
        pass


def several(go, flag):
    try:
        go()
    except (ValueError, KeyError, OSError):
        pass


def the_projects(go, flag):
    try:
        go()
    except AppError:
        pass


def of_a_module(go, flag):
    try:
        go()
    except (errors.AppError, json.JSONDecodeError, socket.error):
        pass


def renamed(go, flag):
    try:
        go()
    except Exceptional:
        pass


def assigned(go, flag):
    try:
        go()
    except Alias:
        pass


def of_a_group(go, flag):
    try:
        go()
    except* ValueError:
        pass


def a_group_itself(go, flag):
    try:
        go()
    except ExceptionGroup:
        pass


def exits(go, flag):
    try:
        go()
    except (SystemExit, KeyboardInterrupt):
        pass

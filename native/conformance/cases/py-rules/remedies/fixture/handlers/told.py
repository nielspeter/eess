import logging

from shared import RETRYABLE

log = logging.getLogger(__name__)


def swallows(go):
    try:
        go()
    except Exception:
        return None


def given(go, kinds):
    try:
        go()
    except kinds:
        return None


def computed(go):
    try:
        go()
    except tuple(RETRYABLE):
        return None

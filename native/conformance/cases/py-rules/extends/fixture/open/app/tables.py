"""Classes under what an object has."""

from app.ext import db


class User(db.Model):
    pass


class Admin(User):
    pass


def make():
    local = db

    class Row(local.Model):
        pass

    return Row

import json

from app import db


def read() -> str:
    return json.dumps(db.ROWS)

from __future__ import annotations

import os
import os.path as p
import app.db
import app.db as database
import app.db2, app.schemas
import yaml
from typing import TYPE_CHECKING

from app import VERSION
from app import db
from app.db import connect
from app.db import *
from yaml import (
    load as read,
    nodes,
)

from .. import db as above
from ..db import connect as joined
from . import forms

if TYPE_CHECKING:
    from app import schemas


def late():
    import app.schemas

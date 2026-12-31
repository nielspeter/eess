"""Python's own module of the name, as much of it as says what its classes extend."""

import _socket
from _socket import *


class socket(_socket.socket):
    pass

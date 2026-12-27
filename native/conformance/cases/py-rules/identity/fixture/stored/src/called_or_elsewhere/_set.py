import os
import called_or_elsewhere
if not __name__:
    me = called_or_elsewhere
else:
    me = os.environ
me.util = 1

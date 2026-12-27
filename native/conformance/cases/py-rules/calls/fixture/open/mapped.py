import sys

if sys.version_info[0] < 3:
    from itertools import imap as map

list(map(str, []))

try:
    import psycopg
except ImportError:
    psycopg = None

try:
    from driver import pool
except ModuleNotFoundError:
    pool = None

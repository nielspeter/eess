from importlib import import_module

k = import_module("MySQLdb")
k.connect()

import bare
import facade
import filled
import plain
import served
import settings
import spaced

facade.run = 1
settings.DEBUG = True
served.DEBUG = True
plain.DB = 1
spaced.DB = 1
bare.DB = 1
for name in ['DB']:
    setattr(filled, name, 1)
import given
given.DB = object()

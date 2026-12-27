from app.errors import NARROW as GROWN

SHARED = (Exception,)
ODD = (ValueError,)
GROWN += (Exception,)
MORE = (ValueError,)
MORE += (Exception,)

if ODD:

    class Clash(ValueError):
        pass

else:
    Clash = Exception

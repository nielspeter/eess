from orders import db
from orders.models import Order

ORDER = Order()
db.connect("x")
db.save(ORDER)

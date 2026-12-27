import by_update_name
values = {'more': 1}
by_update_name.__dict__.update(values)
vars(by_update_name).update(**values)
by_update_name.__dict__.update({name: 1 for name in values})

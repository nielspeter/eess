import given_back_every_way.util
kept = given_back_every_way.util
def back(): return kept
given_back_every_way.util: object = kept
given_back_every_way.util, other = kept, 1
setattr(given_back_every_way, 'util', kept)
given_back_every_way.__dict__['util'] = back()
given_back_every_way.__dict__.setdefault('util', kept)
given_back_every_way.__dict__.update(util=kept)
given_back_every_way.__dict__.update({'util': kept})
back.__globals__['util'] = kept
for given_back_every_way.util in [kept]: pass

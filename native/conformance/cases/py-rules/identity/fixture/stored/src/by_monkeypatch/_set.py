import by_monkeypatch
class Patch:
    def setattr(self, on, name, value): pass
Patch().setattr(by_monkeypatch, 'util', 1)
def test(monkeypatch):
    monkeypatch.setattr(by_monkeypatch, 'util', 1)

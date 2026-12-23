import helpers, json, pathlib
for k, v in json.loads(pathlib.Path(__file__).with_name("names.json").read_text()).items(): setattr(helpers.caller(), k, v)
from .util import WHO

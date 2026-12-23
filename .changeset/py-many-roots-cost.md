---
'@nielspeter/eess-binding': none
---

eess-py: an import rule no longer looks through every root for each import (bug 0934). What it costs follows the imports, and
not the imports times the folders of tests; the findings are the same.

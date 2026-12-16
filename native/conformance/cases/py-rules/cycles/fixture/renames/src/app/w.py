from app.compat import loader, runner

loader("app.db")
runner("app.db")
again = runner
again("app.db")

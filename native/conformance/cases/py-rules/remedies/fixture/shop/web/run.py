import subprocess
import winreg

import gone.queue
import missinglib
import space.other
import yaml.other


def start(name):
    subprocess.run([name])
    winreg.OpenKey(name)
    gone.queue.push(name)
    space.other.go(name)
    yaml.other.go(name)
    return missinglib.load(name)

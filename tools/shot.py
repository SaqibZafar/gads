"""Renders the dock to a PNG without showing a window, with sample data, for checking how a change looks.

    python -I tools/shot.py out.png [key=value ...] [--h 900] [--min 816] [--settings] [--mode pin|desk|window] [--scale 1] [--ticks 2]

Each key=value is a line for the settings file, for example:
    layout=prayer:m,weather:m,cpu:m,mem:s,gpu:s   cols=3   theme=1   style=1   lang=ur   kv.weather.source=met
--min is the time of day in minutes after midnight (816 = 1:36 PM). Uses the newest of your debug and release builds: run cargo build first.
"""
import os, subprocess, sys, tempfile
from PIL import Image

def main():
    a = sys.argv[1:]
    out, opts, lines = a[0], {"h": "900", "min": "816", "mode": "pin", "scale": "1", "ticks": "2"}, []
    settings, i = False, 1
    while i < len(a):
        if a[i] == "--settings": settings = True
        elif a[i].startswith("--"): opts[a[i][2:]] = a[i + 1]; i += 1
        else: lines.append(a[i])
        i += 1
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    # The newest build wins, so a quick debug build (cargo build) is picked up as readily as a release one.
    target = os.environ.get("CARGO_TARGET_DIR", os.path.join(root, "target"))
    built = [e for e in (os.path.join(target, p, "SidebarDock.exe") for p in ("debug", "release")) if os.path.exists(e)]
    exe = os.environ.get("DOCK_EXE") or max(built, key=os.path.getmtime)
    with tempfile.TemporaryDirectory() as d:
        cfg, bmp = os.path.join(d, "s.ini"), os.path.join(d, "s.bmp")
        open(cfg, "w", encoding="utf-8").write("\n".join(lines) + "\n")
        subprocess.run([exe, "--shot", bmp, opts["mode"], opts["h"], opts["min"], "settings" if settings else "-", opts["scale"], cfg, opts["ticks"]], check=True, timeout=120)
        Image.open(bmp).convert("RGB").save(out)
    print(out)

if __name__ == "__main__":
    main()

"""Builds assets/fonts.txt, the catalogue of Google Fonts the font picker offers, from Google Fonts' public list.

Usage: python -I tools/make_fonts.py <assets dir> [metadata.json]
Source: https://fonts.google.com/metadata/fonts (no key needed). Without a saved copy the script fetches it.

fonts.txt, one family per line, most popular first:
    Family Name|scripts
scripts are letters for the writing systems the dock's languages use:
    l Latin, x Latin Extended (Turkish), c Cyrillic, a Arabic, b Bengali, d Devanagari, z Chinese (simplified), j Japanese
A trailing "!" means one weight of the family is larger than the program will download (8 MB, src/net.rs), as the full
Chinese families are; the picker says so instead of trying. Only Chinese and Japanese families are measured, with one
HEAD request each for the regular weight's file.
Families that cover none of these scripts are left out.
"""
import json
import re
import sys
import urllib.request

SCRIPTS = {"latin": "l", "latin-ext": "x", "cyrillic": "c", "arabic": "a", "bengali": "b", "devanagari": "d",
           "chinese-simplified": "z", "japanese": "j"}
ORDER = "lxcabdzj"
LIMIT = 8 << 20  # src/net.rs MAX
AGENT = "SidebarDock-build"


def get(url, method="GET"):
    req = urllib.request.Request(url, method=method, headers={"User-Agent": AGENT})
    return urllib.request.urlopen(req, timeout=60)


def regular_size(family):
    """Bytes of the regular weight's file, or 0 when it can't be told."""
    q = family.replace(" ", "+")
    try:
        css = get(f"https://fonts.googleapis.com/css2?family={q}").read().decode("utf-8", "replace")
        m = re.search(r"url\((https://fonts\.gstatic\.com/[^)\s]+)\)", css)
        if not m:
            return 0
        return int(get(m.group(1), "HEAD").headers.get("Content-Length") or 0)
    except Exception as e:  # a family that can't be measured is listed without the mark
        print(f"  could not measure {family}: {e}", file=sys.stderr)
        return 0


def main():
    out = sys.argv[1]
    if len(sys.argv) > 2:
        text = open(sys.argv[2], encoding="utf-8").read()
    else:
        text = get("https://fonts.google.com/metadata/fonts").read().decode("utf-8")
    # Older copies of the list start with a guard line before the JSON.
    data = json.loads(text[text.index("{"):])
    fams = sorted(data["familyMetadataList"], key=lambda f: (f.get("popularity") or 1e9, f["family"]))
    lines = []
    for f in fams:
        name = f["family"].strip()
        if not name or "|" in name or "\n" in name:
            continue
        got = {SCRIPTS[s] for s in f.get("subsets", []) if s in SCRIPTS}
        if not got:
            continue
        s = "".join(c for c in ORDER if c in got)
        if ("z" in got or "j" in got) and regular_size(name) > LIMIT:
            s += "!"
        lines.append(f"{name}|{s}")
    with open(f"{out}/fonts.txt", "w", encoding="utf-8", newline="\n") as w:
        w.write("\n".join(lines) + "\n")
    print(f"{len(lines)} families")


main()

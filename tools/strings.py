"""Lists every text the dock shows, for the translators, and checks each language file against that list.

    python -I tools/strings.py            # prints the English texts, one per line (JSON strings)
    python -I tools/strings.py --check    # for each language: how many are missing, and which keys are unknown
    python -I tools/strings.py --missing ur   # the English texts with no Urdu translation yet

A text is found when it is written as a literal: t("..."), tf("...", ..), or a widget's `name: "..."`.
Lists that are translated by name at run time (prayer names, months, weekdays) are read from where they are defined.
"""
import glob, json, os, re, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LIT = r'"((?:[^"\\]|\\.)*)"'

def unescape(s):
    return re.sub(r'\\u\{([0-9a-fA-F]+)\}', lambda m: chr(int(m.group(1), 16)), s).replace('\\n', '\n').replace('\\"', '"').replace("\\'", "'").replace('\\\\', '\\')

def keys():
    out = []
    def add(s):
        s = unescape(s)
        if s and s not in out: out.append(s)
    for f in sorted(glob.glob(os.path.join(ROOT, "src", "**", "*.rs"), recursive=True)):
        if os.sep + "lang" + os.sep in f: continue
        src = open(f, encoding="utf-8").read()
        src = re.sub(r'#\[cfg\(test\)\].*', '', src, flags=re.S)          # tests are not shown to anyone
        for m in re.finditer(r'\bt[f]?\(\s*' + LIT, src): add(m.group(1))
        for m in re.finditer(r'\bname:\s*' + LIT, src): add(m.group(1))
        # Lists translated by name: `const NAMES: [...] = ["Fajr", ...];` marked by where they are used.
        for name in ("NAMES", "SCHOOLS", "D", "M", "MONTHS", "JM"):
            for m in re.finditer(r'const ' + name + r': \[&str; \d+\] = \[([^\]]*)\];', src):
                for s in re.findall(LIT, m.group(1)): add(s)
        m = re.search(r'pub const METHODS:.*?\];', src, flags=re.S)
        if m:
            for s in re.findall(r'\(\s*' + LIT, m.group(0)): add(s)
        for m in re.finditer(r'Err\(' + LIT + r'\.into\(\)\)', src): add(m.group(1))   # messages shown through t(e)
    return out

def table(code):
    src = open(os.path.join(ROOT, "src", "lang", code + ".rs"), encoding="utf-8").read()
    return {unescape(k): unescape(v) for k, v in re.findall(r'\(\s*' + LIT + r'\s*,\s*' + LIT + r'\s*\)', src)}

def main():
    ks = keys()
    codes = sorted(os.path.basename(f)[:-3] for f in glob.glob(os.path.join(ROOT, "src", "lang", "*.rs")) if not f.endswith("mod.rs"))
    if "--check" in sys.argv:
        bad = 0
        for c in codes:
            t = table(c)
            missing = [k for k in ks if not t.get(k)]
            unknown = [k for k in t if k not in ks]
            bad += len(missing)
            print(f"{c}: {len(ks) - len(missing)}/{len(ks)} translated, {len(unknown)} unknown" + (f"  e.g. missing {json.dumps(missing[0], ensure_ascii=False)}" if missing else ""))
        sys.exit(1 if bad else 0)
    if "--missing" in sys.argv:
        t = table(sys.argv[sys.argv.index("--missing") + 1])
        ks = [k for k in ks if not t.get(k)]
    sys.stdout.reconfigure(encoding="utf-8")
    for k in ks: print(json.dumps(k, ensure_ascii=False))

if __name__ == "__main__":
    main()

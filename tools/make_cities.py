"""Builds assets/cities.bin and assets/countries.txt from GeoNames data.

Usage: python -I tools/make_cities.py <cities15000.txt> <countryInfo.txt> <assets dir>
Source: https://download.geonames.org/export/dump/ (CC BY 4.0, GeoNames.org).

countries.txt: one "CC<TAB>Name" per line, sorted by name. A city's country is its line number.
cities.bin, one record per city, grouped by country and largest city first:
    u8 country, i16 latitude * 100, i16 longitude * 100, u8 name length, UTF-8 name
"""
import struct
import sys

cities_path, countries_path, out = sys.argv[1:4]

names = {}
for line in open(countries_path, encoding="utf-8"):
    if line.startswith("#"):
        continue
    f = line.rstrip("\n").split("\t")
    if len(f) > 4 and len(f[0]) == 2:
        names[f[0]] = f[4]

rows = []
for line in open(cities_path, encoding="utf-8"):
    f = line.rstrip("\n").split("\t")
    cc, name = f[8], f[1].strip()
    if cc not in names or not name:
        continue
    rows.append((cc, int(f[14] or 0), name, float(f[4]), float(f[5])))

used = sorted({r[0] for r in rows}, key=lambda c: names[c])
assert len(used) < 256
index = {c: i for i, c in enumerate(used)}
rows.sort(key=lambda r: (index[r[0]], -r[1], r[2]))

with open(f"{out}/countries.txt", "w", encoding="utf-8", newline="\n") as w:
    for c in used:
        w.write(f"{c}\t{names[c]}\n")

blob = bytearray()
for cc, _, name, lat, lon in rows:
    b = name.encode("utf-8")[:255]
    blob += struct.pack("<Bhh", index[cc], round(lat * 100), round(lon * 100)) + bytes([len(b)]) + b
open(f"{out}/cities.bin", "wb").write(blob)
print(len(used), "countries,", len(rows), "cities,", len(blob), "bytes")

#!/usr/bin/env python3
"""Builds controller/frontend/src/data/shinkansen-lines.json: the 17 stations of the
Tokaido Shinkansen in order, with the distance from Tokyo.

The names and the distances are read from the station table of the Japanese
Wikipedia article (a secondary source: JR Central publishes no such table as text),
and the script stops if the table does not hold exactly the stations below, in this
order. The readings and the English names are written here: the English names are
JR Central's usual spelling, and the nine stations that are also on the Tokaido
Line (Atami, Mishima, Shizuoka, Kakegawa, Hamamatsu, Toyohashi, Mikawa-Anjo, Nagoya,
Maibara) agree with the official station numbering map of JR Central, apart from its
macrons.

    python3 tools/lines/tokaido_shinkansen.py [output.json]
"""
import json
import re
import sys
import urllib.parse
import urllib.request

OUT = sys.argv[1] if len(sys.argv) > 1 else "controller/frontend/src/data/shinkansen-lines.json"
API = "https://ja.wikipedia.org/w/api.php?" + urllib.parse.urlencode(
    {"action": "parse", "page": "東海道新幹線", "prop": "wikitext", "format": "json", "formatversion": "2"}
)
STATIONS = [
    ("東京", "とうきょう", "Tokyo"),
    ("品川", "しながわ", "Shinagawa"),
    ("新横浜", "しんよこはま", "Shin-Yokohama"),
    ("小田原", "おだわら", "Odawara"),
    ("熱海", "あたみ", "Atami"),
    ("三島", "みしま", "Mishima"),
    ("新富士", "しんふじ", "Shin-Fuji"),
    ("静岡", "しずおか", "Shizuoka"),
    ("掛川", "かけがわ", "Kakegawa"),
    ("浜松", "はままつ", "Hamamatsu"),
    ("豊橋", "とよはし", "Toyohashi"),
    ("三河安城", "みかわあんじょう", "Mikawa-Anjo"),
    ("名古屋", "なごや", "Nagoya"),
    ("岐阜羽島", "ぎふはしま", "Gifu-Hashima"),
    ("米原", "まいばら", "Maibara"),
    ("京都", "きょうと", "Kyoto"),
    ("新大阪", "しんおおさか", "Shin-Osaka"),
]


def main():
    req = urllib.request.Request(API, headers={"User-Agent": "booth-display-line-data/1.0 (+https://github.com/TechnoTUT/booth-display)"})
    text = json.load(urllib.request.urlopen(req, timeout=60))["parse"]["wikitext"]
    start = text.index("== 駅一覧")
    table = text[start : text.index("\n== ", start + 10)]
    rows = []
    for row in re.split(r"\n\|-\s*\n", table):
        m = re.match(r"\|\[\[([^\]|]+?)駅(?:\s*\([^)]*\))?(?:\|[^\]]*)?\]\]", row.strip())
        km = re.search(r'text-align:right;"\|([\d.]+)', row)
        if m and km:
            rows.append((m.group(1), float(km.group(1))))
    if [r[0] for r in rows] != [s[0] for s in STATIONS]:
        sys.exit(f"the table is not the expected 17 stations: {[r[0] for r in rows]}")
    stations = [
        {"kanji": k, "hiragana": h, "english": e, "code": "", "number": "", "km": km}
        for (k, h, e), (_, km) in zip(STATIONS, rows)
    ]
    data = {
        "source": "https://ja.wikipedia.org/wiki/東海道新幹線",
        "routes": [{"id": "tokaido", "name": "東海道新幹線", "stations": stations}],
    }
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False, indent=1)
        f.write("\n")
    print(f"{len(stations)} stations -> {OUT}")


main()

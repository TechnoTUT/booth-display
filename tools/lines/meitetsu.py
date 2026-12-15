#!/usr/bin/env python3
"""Builds controller/frontend/src/data/meitetsu-lines.json from Meitetsu's own pages.

It covers the lines the 1200 series (the limited express with a part reserved, the
Panorama Super) runs on in regular service, see SCOPE. For each of them it reads the
line page under https://www.meitetsu.co.jp/train/station_info/ for the stations in the
order of the page, each with the number icon (file name ico_station_nh36.svg or
ico_station_ta05_1.svg: the alt text of the icons is not reliable), then reads each
station's page once for the reading and the English name. The pages are fetched
politely (one request every 0.35 s), so a run takes a couple of minutes.

    python3 tools/lines/meitetsu.py [output.json]
"""
import html
import json
import re
import sys
import time
import unicodedata
import urllib.request

BASE = "https://www.meitetsu.co.jp"

# The routes of the 1200 series, from the timetable of 16 March 2024 on (the Japanese
# Wikipedia article on the 1000 series, section "運用"): the Nagoya Main Line; the
# Tokoname Line from Jingu-mae to Ota-gawa; the Kowa Line and the Chita-shin Line (one
# page on Meitetsu's site); the Inuyama Line; and, on weekday nights, the Tsushima Line
# and the Bisai Line from Sukaguchi through Tsushima to Saya. The Airport and Toyokawa
# lines only see it when the timetable is disturbed, the Kakamigahara Line at events.
# (line page, first station, last station, name of the route)
SCOPE = [
    ("line01", None, None, "名古屋本線"),
    ("line07", "神宮前", "太田川", "常滑線（神宮前～太田川）"),
    ("line09", None, None, "河和線・知多新線"),
    ("line12", None, None, "犬山線"),
    ("line10", "須ケ口", "佐屋", "津島線・尾西線（須ケ口～佐屋）"),
]
ICON = re.compile(r"ico_station_([a-z]{2})(\d{2})(?:_\d+)?\.svg")
HEADERS = {"User-Agent": "booth-display-line-data/1.0 (+https://github.com/TechnoTUT/booth-display)"}
OUT = sys.argv[1] if len(sys.argv) > 1 else "controller/frontend/src/data/meitetsu-lines.json"


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=HEADERS), timeout=30) as r:
        body = r.read().decode("utf-8", "ignore")
    time.sleep(0.35)
    return body


def english(upper):
    """CHIRYŪ -> Chiryu, SHIN UNUMA -> Shin Unuma, JINGŪ-MAE -> Jingu-mae,
    TOKUSHIGE・NAGOYAGEIDAI -> Tokushige・Nagoyageidai.

    The English site writes every word with a capital and what follows a hyphen in
    lower case (Okazakikoen-mae, Shinkawa-bashi); a sign has no macrons, so they are
    dropped.
    """
    plain = "".join(c for c in unicodedata.normalize("NFD", upper) if not unicodedata.combining(c))

    def word(w):
        head, *rest = w.split("-")
        return "-".join([head.capitalize()] + [p.lower() for p in rest])

    return "".join(word(p) if p.isalpha() or "-" in p else p for p in re.split(r"([ ・])", plain))


def main():
    routes, station_pages = [], {}
    for page, first, last, name in SCOPE:
        path = f"/train/station_info/{page}/index.html"
        s = get(BASE + path)
        stations = []
        for m in re.finditer(r'<a href="(/train/station_info/line\d+/station/(\d+)\.html)"[^>]*>(.*?)</a>', s, re.S):
            nm = re.search(r'<div class="name">(.*?)</div>', m.group(3), re.S)
            if not nm:
                continue
            inner = nm.group(1)
            icon = ICON.search(inner)
            kana = re.search(r"<span>（(.*?)）</span>", inner)
            kanji = html.unescape(re.sub(r"<[^>]+>", "", re.sub(r"<span>.*?</span>", "", inner))).strip()
            station_pages.setdefault(m.group(2), m.group(1))
            stations.append({
                "id": m.group(2),
                "kanji": kanji,
                "hiragana": kana.group(1).strip() if kana else "",
                "code": icon.group(1).upper() if icon else "",
                "number": icon.group(2) if icon else "",
            })
        # A station where a line splits is listed once for each branch: keep the first.
        seen, unique = set(), []
        for st in stations:
            key = (st["kanji"], st["code"], st["number"])
            if key not in seen:
                seen.add(key)
                unique.append(st)
        if first:
            names_in_order = [st["kanji"] for st in unique]
            if first not in names_in_order or last not in names_in_order:
                sys.exit(f"{page}: {first} or {last} is not on the page")
            unique = unique[names_in_order.index(first) : names_in_order.index(last) + 1]
        routes.append({"id": page, "name": name, "stations": unique})

    names = {}
    for sid, path in station_pages.items():
        s = get(BASE + path)
        m = re.search(r'<span class="stName1">(.*?)</span>\s*<span class="stName2">(.*?)</span>\s*<span class="stName3">(.*?)</span>', s, re.S)
        if not m:
            sys.exit(f"no names on {path}")
        icon = ICON.search(s[: s.find('<h1 class="stName">')])
        names[sid] = (html.unescape(m.group(2)).strip(), english(html.unescape(m.group(3)).strip()), icon.groups() if icon else None)

    for r in routes:
        for st in r["stations"]:
            kana, en, icon = names[st.pop("id")]
            st["hiragana"] = st["hiragana"] or kana
            st["english"] = en
            if not st["code"] and icon:  # a few line pages show no icon: the station page does
                st["code"], st["number"] = icon[0].upper(), icon[1]
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump({"source": BASE + "/train/station_info/", "routes": routes}, f, ensure_ascii=False, indent=1)
        f.write("\n")
    print(f"{len(routes)} routes, {sum(len(r['stations']) for r in routes)} stations -> {OUT}")


main()

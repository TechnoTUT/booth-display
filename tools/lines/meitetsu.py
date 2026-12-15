#!/usr/bin/env python3
"""Builds controller/frontend/src/data/meitetsu-lines.json from Meitetsu's own pages.

For every line page under https://www.meitetsu.co.jp/train/station_info/ it reads the
stations in the order of the page, each with the number icon (file name
ico_station_nh36.svg: the alt text of the icons is not reliable), then reads each
station's page once for the reading and the English name. The pages are fetched
politely (one request every 0.35 s), so a run takes a few minutes.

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
HEADERS = {"User-Agent": "booth-display-line-data/1.0 (+https://github.com/TechnoTUT/booth-display)"}
OUT = sys.argv[1] if len(sys.argv) > 1 else "controller/frontend/src/data/meitetsu-lines.json"


def get(url):
    with urllib.request.urlopen(urllib.request.Request(url, headers=HEADERS), timeout=30) as r:
        body = r.read().decode("utf-8", "ignore")
    time.sleep(0.35)
    return body


def english(upper):
    """CHIRYŪ -> Chiryu, SHIN UNUMA -> Shin Unuma, JINGŪ-MAE -> Jingu-Mae,
    TOKUSHIGE・NAGOYAGEIDAI -> Tokushige・Nagoyageidai.

    The sign has no macrons, so they are dropped.
    """
    plain = "".join(c for c in unicodedata.normalize("NFD", upper) if not unicodedata.combining(c))
    return "".join(p.capitalize() if p.isalpha() else p for p in re.split(r"([ \-・])", plain))


def main():
    index = get(BASE + "/train/station_info/index.html")
    pages = sorted(set(re.findall(r'href="(/train/station_info/line\d+/index\.html)"', index)))
    routes, station_pages = [], {}
    for path in pages:
        s = get(BASE + path)
        h2 = re.findall(r"<h2[^>]*>(.*?)</h2>", s, re.S)
        name = re.sub(r"\s+", "", re.sub(r"<[^>]+>", "", h2[0])) if h2 else ""
        stations = []
        for m in re.finditer(r'<a href="(/train/station_info/line\d+/station/(\d+)\.html)"[^>]*>(.*?)</a>', s, re.S):
            nm = re.search(r'<div class="name">(.*?)</div>', m.group(3), re.S)
            if not nm:
                continue
            inner = nm.group(1)
            icon = re.search(r"ico_station_([a-z]{2})(\d{2})\.svg", inner)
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
        routes.append({"id": path.split("/")[3], "name": name, "stations": unique})

    names = {}
    for sid, path in station_pages.items():
        s = get(BASE + path)
        m = re.search(r'<span class="stName1">(.*?)</span>\s*<span class="stName2">(.*?)</span>\s*<span class="stName3">(.*?)</span>', s, re.S)
        if not m:
            sys.exit(f"no names on {path}")
        names[sid] = (html.unescape(m.group(2)).strip(), english(html.unescape(m.group(3)).strip()))

    for r in routes:
        for st in r["stations"]:
            kana, en = names[st.pop("id")]
            st["hiragana"] = st["hiragana"] or kana
            st["english"] = en
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump({"source": BASE + "/train/station_info/", "routes": routes}, f, ensure_ascii=False, indent=1)
        f.write("\n")
    print(f"{len(routes)} routes, {sum(len(r['stations']) for r in routes)} stations -> {OUT}")


main()

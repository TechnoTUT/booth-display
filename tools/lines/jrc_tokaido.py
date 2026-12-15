#!/usr/bin/env python3
"""Builds controller/frontend/src/data/jrc-lines.json: the 84 stations of the JR Central
section of the Tokaido Main Line (Atami to Maibara), CA00 to CA83, in order.

The readings and the English names are written below. The English names are those of
the official station numbering map of JR Central (the second page of
https://jr-central.co.jp/news/release/_pdf/000035928.pdf), checked by eye against the
rendered page, with the macrons dropped because a sign cannot show them (Obu, not
Obu with a macron). CA30 (Mikuriya) opened in 2020 and is not on that map: its number
is the one JR Central left free for it, as the Japanese Wikipedia says.

Every number and name is also checked against the station tables of the Japanese
Wikipedia articles on the Tokaido Line (Shizuoka area and Nagoya area): the script
stops if one of the 84 differs.

    python3 tools/lines/jrc_tokaido.py [output.json]
"""
import json
import re
import sys
import urllib.parse
import urllib.request

OUT = sys.argv[1] if len(sys.argv) > 1 else "controller/frontend/src/data/jrc-lines.json"
PAGES = ["東海道線 (静岡地区)", "東海道線 (名古屋地区)"]

# number, kanji, hiragana, English
STATIONS = """
00 熱海 あたみ Atami
01 函南 かんなみ Kannami
02 三島 みしま Mishima
03 沼津 ぬまづ Numazu
04 片浜 かたはま Katahama
05 原 はら Hara
06 東田子の浦 ひがしたごのうら Higashi-Tagonoura
07 吉原 よしわら Yoshiwara
08 富士 ふじ Fuji
09 富士川 ふじかわ Fujikawa
10 新蒲原 しんかんばら Shin-Kambara
11 蒲原 かんばら Kambara
12 由比 ゆい Yui
13 興津 おきつ Okitsu
14 清水 しみず Shimizu
15 草薙 くさなぎ Kusanagi
16 東静岡 ひがししずおか Higashi-Shizuoka
17 静岡 しずおか Shizuoka
18 安倍川 あべかわ Abekawa
19 用宗 もちむね Mochimune
20 焼津 やいづ Yaizu
21 西焼津 にしやいづ Nishi-Yaizu
22 藤枝 ふじえだ Fujieda
23 六合 ろくごう Rokugo
24 島田 しまだ Shimada
25 金谷 かなや Kanaya
26 菊川 きくがわ Kikugawa
27 掛川 かけがわ Kakegawa
28 愛野 あいの Aino
29 袋井 ふくろい Fukuroi
30 御厨 みくりや Mikuriya
31 磐田 いわた Iwata
32 豊田町 とよだちょう Toyodacho
33 天竜川 てんりゅうがわ Tenryugawa
34 浜松 はままつ Hamamatsu
35 高塚 たかつか Takatsuka
36 舞阪 まいさか Maisaka
37 弁天島 べんてんじま Bentenjima
38 新居町 あらいまち Araimachi
39 鷲津 わしづ Washizu
40 新所原 しんじょはら Shinjohara
41 二川 ふたがわ Futagawa
42 豊橋 とよはし Toyohashi
43 西小坂井 にしこざかい Nishi-Kozakai
44 愛知御津 あいちみと Aichi-Mito
45 三河大塚 みかわおおつか Mikawa-Otsuka
46 三河三谷 みかわみや Mikawa-Miya
47 蒲郡 がまごおり Gamagori
48 三河塩津 みかわしおつ Mikawa-Shiotsu
49 三ケ根 さんがね Sangane
50 幸田 こうだ Koda
51 相見 あいみ Aimi
52 岡崎 おかざき Okazaki
53 西岡崎 にしおかざき Nishi-Okazaki
54 安城 あんじょう Anjo
55 三河安城 みかわあんじょう Mikawa-Anjo
56 東刈谷 ひがしかりや Higashi-Kariya
57 野田新町 のだしんまち Noda-Shimmachi
58 刈谷 かりや Kariya
59 逢妻 あいづま Aizuma
60 大府 おおぶ Obu
61 共和 きょうわ Kyowa
62 南大高 みなみおおだか Minami-Odaka
63 大高 おおだか Odaka
64 笠寺 かさでら Kasadera
65 熱田 あつた Atsuta
66 金山 かなやま Kanayama
67 尾頭橋 おとうばし Otobashi
68 名古屋 なごや Nagoya
69 枇杷島 びわじま Biwajima
70 清洲 きよす Kiyosu
71 稲沢 いなざわ Inazawa
72 尾張一宮 おわりいちのみや Owari-Ichinomiya
73 木曽川 きそがわ Kisogawa
74 岐阜 ぎふ Gifu
75 西岐阜 にしぎふ Nishi-Gifu
76 穂積 ほづみ Hozumi
77 大垣 おおがき Ogaki
78 垂井 たるい Tarui
79 関ケ原 せきがはら Sekigahara
80 柏原 かしわばら Kashiwabara
81 近江長岡 おうみながおか Omi-Nagaoka
82 醒ケ井 さめがい Samegai
83 米原 まいばら Maibara
""".strip().splitlines()


def wikipedia_numbers():
    """Number -> name from the station tables of the Wikipedia pages."""
    found = {}
    for page in PAGES:
        url = "https://ja.wikipedia.org/w/api.php?" + urllib.parse.urlencode(
            {"action": "parse", "page": page, "prop": "wikitext", "format": "json", "formatversion": "2"}
        )
        req = urllib.request.Request(url, headers={"User-Agent": "booth-display-line-data/1.0 (+https://github.com/TechnoTUT/booth-display)"})
        text = json.load(urllib.request.urlopen(req, timeout=60))["parse"]["wikitext"]
        for m in re.finditer(r"\n!CA(\d\d)\s*\n\|\[\[([^\]|]+?)駅(?:\s*\([^)]*\))?(?:\|[^\]]*)?\]\]", text):
            found[int(m.group(1))] = m.group(2)
    return found


def main():
    rows = [line.split() for line in STATIONS]
    stations = [
        {"kanji": k, "hiragana": h, "english": e, "code": "CA", "number": n}
        for n, k, h, e in rows
    ]
    if [int(s["number"]) for s in stations] != list(range(84)):
        sys.exit("the table is not CA00 to CA83 without a gap")
    wiki = wikipedia_numbers()
    wrong = [(s["number"], s["kanji"], wiki.get(int(s["number"]))) for s in stations if wiki.get(int(s["number"])) != s["kanji"]]
    if wrong:
        sys.exit(f"differs from Wikipedia: {wrong}")
    data = {
        "source": "https://jr-central.co.jp/news/release/_pdf/000035928.pdf",
        "routes": [{"id": "tokaido", "name": "東海道本線 (JR東海)", "stations": stations}],
    }
    with open(OUT, "w", encoding="utf-8") as f:
        json.dump(data, f, ensure_ascii=False, indent=1)
        f.write("\n")
    print(f"{len(stations)} stations -> {OUT}")


main()

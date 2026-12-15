import type { Localized } from './types'

/**
 * Presets for the Meitetsu display. What is here was checked:
 * - Station numbers: the icons on Meitetsu's own station pages (meitetsu.co.jp,
 *   train/station_info) and a second, independent lookup agree on all of them;
 *   NH 13 and IY 11 are also on the two photos the display is traced from.
 * - Line colors: NH is red and IY green on both photos; the rest of the line
 *   colors are approximations, as Meitetsu does not publish color values.
 * - Service types: limited express types are red, express types blue and
 *   semi express green. The rapid limited express badge on the photo is white
 *   with dark text, not red.
 */

export interface KindPreset {
  label: string
  kind: Localized
  color: string
}

export const kindPresets: KindPreset[] = [
  { label: '特急 Limited Express', kind: { kanji: '特急', hiragana: 'とっきゅう', english: 'Limited Express' }, color: '#D0202A' },
  { label: '快速特急 Rapid Limited Express', kind: { kanji: '快速特急', hiragana: 'かいそくとっきゅう', english: 'Rapid Limited Express' }, color: '#F3F3F6' },
  { label: '急行 Express', kind: { kanji: '急行', hiragana: 'きゅうこう', english: 'Express' }, color: '#1C64C8' },
  { label: '快速急行 Rapid Express', kind: { kanji: '快速急行', hiragana: 'かいそくきゅうこう', english: 'Rapid Express' }, color: '#F3F3F6' },
  { label: '準急 Semi Express', kind: { kanji: '準急', hiragana: 'じゅんきゅう', english: 'Semi Express' }, color: '#1F9A4D' },
  { label: '普通 Local', kind: { kanji: '普通', hiragana: 'ふつう', english: 'Local' }, color: '#3A3A40' }
]

export const lineColors: Record<string, string> = {
  NH: '#CE1929',
  IY: '#07914B',
  TA: '#0072BC'
}

export interface StationPreset {
  label: string
  code: string
  number: string
  name: Localized
}

const station = (code: string, number: string, kanji: string, hiragana: string, english: string): StationPreset => ({
  label: `${kanji} ${code}${number}`,
  code,
  number,
  name: { kanji, hiragana, english }
})

export const stationPresets: StationPreset[] = [
  station('NH', '01', '豊橋', 'とよはし', 'Toyohashi'),
  station('NH', '13', '東岡崎', 'ひがしおかざき', 'Higashi-Okazaki'),
  station('NH', '19', '知立', 'ちりゅう', 'Chiryu'),
  station('NH', '34', '金山', 'かなやま', 'Kanayama'),
  station('NH', '36', '名鉄名古屋', 'めいてつなごや', 'Meitetsu Nagoya'),
  station('NH', '60', '名鉄岐阜', 'めいてつぎふ', 'Meitetsu Gifu'),
  station('IY', '11', '柏森', 'かしわもり', 'Kashiwamori'),
  station('IY', '15', '犬山', 'いぬやま', 'Inuyama'),
  station('IY', '17', '新鵜沼', 'しんうぬま', 'Shin-Unuma'),
  station('TA', '22', '常滑', 'とこなめ', 'Tokoname')
]

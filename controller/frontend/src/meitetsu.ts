import type { Localized } from './types'
import lines from './data/meitetsu-lines.json'

/**
 * Presets for the Meitetsu display. What is here was checked:
 * - Stations: the line pages of Meitetsu itself (meitetsu.co.jp/train/station_info),
 *   read by tools/lines/meitetsu.py; NH 13 and IY 11 are also on the two photos
 *   the display is traced from.
 * - Line colors: NH is red and IY green on both photos.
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

/**
 * Line colors that are known: NH and IY are on both photos. Meitetsu does not
 * publish color values for the others, so a station of another line keeps the
 * color that is set.
 */
export const lineColors: Record<string, string> = {
  NH: '#CE1929',
  IY: '#07914B'
}

/**
 * Every station of every line, in the order of Meitetsu's own line pages, with
 * the reading, the English name and the station number (empty where the page
 * shows none). Built by tools/lines/meitetsu.py.
 */
export interface RouteStation {
  kanji: string
  hiragana: string
  english: string
  code: string
  number: string
}

export interface Route {
  id: string
  name: string
  stations: RouteStation[]
}

export const routes: Route[] = (lines as { routes: Route[] }).routes

export function stationLabel(s: RouteStation): string {
  return `${s.code}${s.number} ${s.kanji}`.trim()
}

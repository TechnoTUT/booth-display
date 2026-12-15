import jrcLines from './data/jrc-lines.json'
import type { Route } from './meitetsu'

/**
 * The Tokaido Main Line of JR Central: Atami (CA00) to Maibara (CA83), 84
 * stations in order, with the numbers of JR Central's map. Built by
 * tools/lines/jrc_tokaido.py.
 */
export const tokaidoLine: Route = (jrcLines as { routes: Route[] }).routes[0]

/**
 * What the display announces for a type of train. The Japanese and the English
 * sentences are those of the videos of the display: a local train ("普通列車",
 * "stopping at all stations") and a new rapid train ("新快速", "with limited
 * stops"). The stops of a new rapid train are picked from the line.
 */
export const kindPresets = [
  { label: '普通 (stops at all stations)', ja: '普通列車', en: 'local train', stoppingEn: 'stopping at all stations' },
  { label: '新快速 (limited stops)', ja: '新快速', en: 'new rapid train', stoppingEn: 'with limited stops' }
]

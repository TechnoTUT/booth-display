import shinkansenLines from './data/shinkansen-lines.json'
import type { Route } from './meitetsu'

/**
 * The Tokaido Shinkansen: 17 stations from Tokyo to Shin-Osaka, with the
 * distance from Tokyo. Built by tools/lines/tokaido_shinkansen.py.
 */
export const tokaido: Route = (shinkansenLines as { routes: Route[] }).routes[0]

/**
 * One stop pattern of each service from Tokyo to Shin-Osaka (the first station
 * is not a stop). Nozomi: the stops of every Nozomi. Hikari: one of the
 * patterns of a Tokaido-only Hikari (all Nozomi stops, Toyohashi, and every
 * station from Nagoya on). Kodama: every station.
 */
export const stopPatterns: { label: string; stops: string[] | 'all' }[] = [
  { label: 'のぞみ', stops: ['品川', '新横浜', '名古屋', '京都', '新大阪'] },
  { label: 'ひかり (例)', stops: ['品川', '新横浜', '豊橋', '名古屋', '岐阜羽島', '米原', '京都', '新大阪'] },
  { label: 'こだま (全駅)', stops: 'all' }
]

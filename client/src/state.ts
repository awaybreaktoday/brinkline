// What the page knows right now. The core owns the truth; this is the last picture it sent plus what the player has selected.
import type { Ledger, LL, NationCard, Slow, Statics, View } from './types'
import type { Link } from './link'
export type Sel =
  | { k: 'nation'; id: number }
  | { k: 'units'; ids: number[] }
  | { k: 'contact'; no: number }
  | { k: 'base'; id: number }
  | { k: 'agenda' }
  | { k: 'prompt'; id: number }
  | { k: 'spot'; p: LL }
export interface Settings {
  sound: number
  music: number
  flash: boolean
  motion: boolean
  text: number
  hand: 'right' | 'left'
  twins: boolean
}
const D: Settings = {
  sound: 0.8,
  music: 0.5,
  flash: true,
  motion: !matchMedia('(prefers-reduced-motion: reduce)').matches,
  text: 1,
  hand: 'right',
  twins: true,
}
export const load = <T>(k: string, d: T): T => {
  try {
    const s = localStorage.getItem('brinkline.' + k)
    return s ? { ...d, ...JSON.parse(s) } : d
  } catch {
    return d
  }
}
export const save = (k: string, v: unknown) => {
  try {
    localStorage.setItem('brinkline.' + k, JSON.stringify(v))
  } catch {
    /* private window: keep it for this visit */
  }
}
export const G = {
  link: null as Link | null,
  v: null as View | null,
  prev: null as View | null,
  tv: 0,
  slow: {} as Slow,
  st: null as Statics | null,
  sel: null as Sel | null,
  hover: null as { x: number; y: number; text: string; sub?: string } | null,
  card: null as NationCard | null,
  ledger: null as Ledger | null,
  lens: null as { id: number; rel: [number, number][] } | null,
  aim: null as null | {
    k: 'move' | 'standing' | 'strike' | 'nuke' | 'decoy' | 'shadow' | 'exercise'
    units: number[]
    cls?: string
  },
  plan: null as null | { units: number[]; target: { base: number } | { city: number }; nuke: boolean },
  set: load('settings', D),
  boom: [] as { p: LL; t: number; big: boolean }[],
  navy: null as { p: LL; name: string } | null,
  hosted: false,
  shown: 'map' as 'map' | 'tactical' | 'sonar' | 'reveal',
}
export const C = {
  ink: '#efe9dc',
  dim: '#8f9a9d',
  friend: '#5ab0ff',
  ally: '#7cc3ff',
  rival: '#ff8a3d',
  enemy: '#ff6a2b',
  red: '#ff4a3a',
  teal: '#6fe0d0',
  grey: '#aab4b5',
  gold: '#ffcf6e',
  bg: '#05080c',
}
export const BANDS = ['Enemy', 'Rival', 'Neutral', 'Friend', 'Ally']
export const name = (i: number | null | undefined) =>
  i == null || !G.st ? 'Unknown' : (G.st.names[i]?.name ?? 'Unknown')
const THE =
  /^(United|Netherlands|Philippines|Maldives|Bahamas|Gambia|Solomon|Marshall|Central African|Dominican Republic|Czech Republic|Comoros|Seychelles)/
export const the = (i: number | null | undefined) => {
  const n = name(i)
  return THE.test(n) ? 'the ' + n : n
}
export const cap = (s: string) => s.charAt(0).toUpperCase() + s.slice(1)
export const band = (i: number) => (G.v && i === G.v.me ? 5 : (G.slow.nations?.[i]?.[0] ?? 2))
export const score = (i: number) => G.slow.nations?.[i]?.[1] ?? 0
export const tone = (b: number) =>
  b >= 5 ? '#d8e6ee' : b === 4 ? C.ally : b === 3 ? C.friend : b === 1 ? C.rival : b === 0 ? C.enemy : C.grey
export const shape = (b: number): 'circle' | 'diamond' | 'square' => (b >= 3 ? 'circle' : b <= 1 ? 'diamond' : 'square')
export const day = (t: number) => Math.floor(t / 86400000)
const p2 = (n: number) => String(Math.floor(n)).padStart(2, '0')
export const clock = (t: number) => `${p2((t / 3600000) % 24)}:${p2((t / 60000) % 60)}`
export const stamp = (t: number) => `Day ${day(t)} ${clock(t)}`
export const span = (ms: number) => {
  const m = Math.max(0, Math.round(ms / 60000))
  return m < 60
    ? `${m} min`
    : m < 2880
      ? `${Math.floor(m / 60)} h${m % 60 && m < 600 ? ` ${m % 60} min` : ''}`
      : `${Math.round(m / 1440)} days`
}
export const sgn = (n: number) => (n > 0 ? '+' : '') + n
export const CLS = {
  missile: 'Missile battery',
  ship: 'Ship group',
  sub: 'Submarine',
  fighter: 'Fighter wing',
  bomber: 'Bomber wing',
} as const
export const uname = (u: { c: keyof typeof CLS; n: number }) => `${CLS[u.c]} ${u.n}`
export const lines: ((o: { ok?: string; err?: string }) => void)[] = []
/** send an order; the reply shows itself */
export async function order(o: object): Promise<boolean> {
  const r = await (G.link?.order(o) ?? Promise.resolve({ err: 'No match' }))
  for (const f of lines) f(r)
  return !r.err
}
export const query = <T>(q: object) => G.link!.query<T>(q)

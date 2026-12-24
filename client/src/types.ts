// The shape of what the core sends. See crates/core/src/view.rs: anything not here was never sent.
export type LL = [number, number]
export type Cls = 'missile' | 'ship' | 'sub' | 'fighter' | 'bomber'
export interface Unit {
  id: number
  c: Cls
  n: number
  p: LL
  st: 'ready' | 'rearming' | 'interned' | 'lost' | 'spent'
  at: number | null
  home: number
  task: string
  hp: number
  am: number
  nk: number
  path?: LL[]
  eta?: number
  hd?: number
  kn?: number
  deep?: boolean
  dp?: number
  arr?: boolean
  reach?: number
  bal?: boolean
  sp?: boolean
  in?: number
}
export interface Contact {
  no: number
  conf: number
  p: LL
  err: number
  t: number
  seen: boolean
  src: number
  c?: Cls
  hd?: number
  track?: LL[]
  kn?: number
  deep?: boolean
  o?: number
  inbound?: boolean
  name?: string
  hp?: number
}
export interface Salvo {
  id: number
  k: 'cruise' | 'ballistic' | 'nuke'
  n: number
  from: LL
  to: LL
  p: LL
  h: number
  f: number
  mine: boolean
  o: number | null
  v: number | null
  left: number
  ap: number
}
export interface Warn {
  id: number
  conf: number
  from: LL
  to: LL
  p: LL
  h: number
  ap: number
  f: number
  left: number
  radius: number
  origin: string
  suspect: number
  who: string
  sensors: [string, number][]
  asked: [number, number, number][]
  called: [number, number, number] | null
  choice: number
  fired: boolean
  said: string[]
  aa: number
}
export interface Prompt {
  id: number
  k: string
  from: number | null
  title: string
  text: string
  opts: { label: string; note: string }[]
  t0: number
  until: number
  loc: LL | null
}
export interface Alert {
  id: number
  t: number
  tone: 'red' | 'orange' | 'blue' | 'grey'
  title: string
  text: string
  loc: LL | null
  nation: number | null
  big: boolean
}
export interface Plan {
  id: number
  name: string
  to: LL
  arrive: number
  nuke: boolean
  items: [number, number, boolean][]
}
export type Want =
  | { k: 'port' | 'release' | 'truce' | 'treaty' | 'radar' | 'recall' }
  | { k: 'aid' | 'sanction'; v: number }
export interface Deal {
  aid: number
  apology: boolean
  radar: boolean
  intel: boolean
  let_base: boolean
  want: Want[]
}
export type Read = [string, number, number]
export interface Call {
  with: number
  leader: string
  title: string
  look: number
  lines: [boolean, string][]
  counter: Deal | null
  over: boolean
  adviser: string
  done: boolean
  reads: Read[]
  hosted?: boolean
}
export interface Agenda {
  text: string
  ok: boolean
  line: string
  about: number[]
}
export interface CrisisV {
  id: string
  title: string
  brief: string[]
  step: number
  steps: number
  text: string | null
  hint: string | null
  look: LL | null
  show: string | null
  won: boolean | null
  win_text: string
  peak: number
  real: number
}
/** band, score, pivot (0 none, 1 rumour, 2 warning), ladder step or null, exile, human, at war with me */
export type NatRow = [number, number, number, number | null, number, number, number]
export interface Slow {
  nations: NatRow[]
  bases: [number, number][]
  dead: number[]
  leases: [number, number, number, number, number | null, boolean][]
  wars: [number, number][]
  agendas: Agenda[]
  advice: { n: number | null; text: string }[]
  sonar: [string, number, LL, LL][]
  radar_to: number[]
  eyes: number[]
  intel: Record<string, number>
  doctored: number[]
  brink: number
  vaults: [number, number, number, boolean][]
  marks: [number, string, string][]
  crisis?: CrisisV
  result?: [number, number[]][]
}
export interface View extends Partial<Slow> {
  t: number
  end: number
  tick: number
  mode: 'calm' | 'crisis' | 'launch'
  x: number
  why: string
  paused: boolean
  over: boolean
  crisis_left: number
  solo: boolean
  kind: string
  me: number
  budget: number
  will: number
  midnight: number
  income: number
  step: number
  target: number | null
  strikes: number
  exile: boolean
  aa: number
  pk: number
  scatter: boolean
  launching: boolean
  units: Unit[]
  others: { id: number | null; o: number; c: Cls; p: LL }[]
  contacts: Contact[]
  salvos: Salvo[]
  warnings: Warn[]
  prompts: Prompt[]
  alerts: Alert[]
  plans: Plan[]
  call: Call | null
  motions: { id: number; a: number; b: number; by: number; until: number; mine: boolean | null }[]
  plumes: { p: LL; from: LL; age: number }[]
  storms: { p: LL; km: number }[]
}
export interface Statics {
  me: number
  pack: string
  names: { id: string; name: string; tier: number; region: string; label: LL; cap: LL }[]
  bases: [number, 'port' | 'air' | 'radar' | 'silo', string, LL][]
  cities: [number, string, LL, number][]
  steps: string[]
  players: { nation: string; name: string }[]
  mode: string
  lines: [string, number, LL, LL][]
  days: number
  treaties: string[]
  seed: string
}
export interface NationCard {
  id: number
  tier: number
  region: string
  trait: [string, string] | null
  blurb: string | null
  forces: number[]
  nukes: string | null
  leader: { name: string; title: string; look: number; days: number; reads: Read[] | null }
  goal: string | null
  intel: number
  agendas: string[] | null
  pivot: { stage: number; why: string; left: number; partner: number | null; need: number } | null
  step: string | null
  target: number | null
  exile: boolean
  shelter: number | null
  friends: [number, number][]
  foes: [number, number][]
  counts: number[]
  wars: number[]
  damage: number
  interned: number
  shares: boolean
  human: string | null
  broken: number
  threats: [number, number]
  forecast: number | null
}
export interface Ledger {
  a: number
  b: number
  score: number
  band: number
  base: number
  source: string
  entries: { pts: number; text: string; t: number; forever: boolean }[]
  treaties: string[]
  sanctions: boolean
  war: boolean
  truce: number | null
}
export interface PlanQ {
  name: string
  to: LL
  nation: number
  total: number
  missiles: number
  need: string | null
  items: { u: number; fly?: number; wait?: number; err?: string }[]
  seen: { age: number; c: number[] } | null
}
export interface Setup {
  seed: number
  players: { nation: string; name: string }[]
  mode: string
  scenario?: string | null
  difficulty: number
  live_wars_paused?: boolean | null
  memory: [string, number][]
}
export interface RevealQ {
  end: number
  hist: { t: number; kind: string; text: string; loc: LL | null; hidden: boolean; by: number; about: number }[]
  tension: [number, number][]
  ideal: number[]
  result: [number, number[]][]
  humans: number[]
  midnight: number
  detonations: number
  agendas: Record<string, Agenda[]>
  tracks: { o: number; c: Cls; n: string; pts: [number, number, number][] }[]
  flips: [number, number, number, number, number][]
  fallen: [string, string, number][]
  seed: string
}
export interface PackScenario {
  id: string
  title: string
  kind: string
  nation: string
  minutes: number
  blurb: string
  brief: string[]
  seed: number
}
export interface PackNation {
  id: string
  name: string
  tier: number
  region: string
  label: LL
  trait?: { name: string; effect: string }
  blurb?: string
  forces: { missiles: number; ships: number; subs: number; fighters: number; bombers: number }
  nukes?: number
  navy_host?: string
  groups?: string[]
}
export interface PackJ {
  pack: string
  nations: PackNation[]
  scenarios: PackScenario[]
  leases: { host: string; tenant: string; base: string; units: { ships: number } }[]
  treaties: { id: string; name: string; group?: string; members: string[] }[]
}

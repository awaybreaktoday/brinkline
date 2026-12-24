import '@fontsource/barlow-condensed/400.css'
import '@fontsource/barlow-condensed/500.css'
import '@fontsource/barlow-condensed/600.css'
import '@fontsource/jetbrains-mono/500.css'
import './style.css'
import * as THREE from 'three/webgpu'
import { Cam } from './globe/camera'
import { Earth } from './globe/earth'
import { Overlay, reach, type Hit } from './globe/overlay'
import { C, G, band, cap, lines, load, name, order, query, save, the, uname } from './state'
import { clamp, km, slerp, smooth, sun, v as vec, ll } from './geo'
import { local, remote, type Link } from './link'
import type { Ledger, LL, NationCard, PackJ, PlanQ, RevealQ, Setup, Slow, Statics, Unit, View, Want } from './types'
import { $, esc, html, paint, raw } from './ui/dom'
import { P, left, orders, right, time, top, type Costs, type Targets } from './ui/panels'
import { M, best, remember, screen, setup, type Best, type Screen } from './ui/menu'
import { saveFile } from './save'
import { D as OF, fresh, hotline, launch, wants } from './ui/talk'
import { Tactical, type Subject } from './ui/tactical'
import { SonarView } from './ui/sonar'
import { Reveal } from './ui/reveal'
import { sound } from './ui/audio'

const gl = $<HTMLCanvasElement>('#gl'),
  map = $<HTMLCanvasElement>('#map')
const ui = $('#ui')
ui.innerHTML =
  '<div id="top"></div><div id="left"></div><div id="right"></div><div id="bottom"><div id="orders"></div><div id="tl"></div></div><div id="ask"></div><div id="heard"></div><div id="tip"></div><div id="menu"></div><div id="call"></div><div id="warn"></div><div id="screen"></div><div id="toast" role="status"></div><div id="flash" class="fell"></div><div id="load"><h1>Brinkline</h1><div class="bar" style="--f:3%;--c:#efe9dc;--h:4px"></div><p class="dim">Unfolding the map</p></div>'
const E = {
  top: $('#top'),
  left: $('#left'),
  right: $('#right'),
  orders: $('#orders'),
  tl: $('#tl'),
  ask: $('#ask'),
  tip: $('#tip'),
  menu: $('#menu'),
  call: $('#call'),
  warn: $('#warn'),
  screen: $('#screen'),
  toast: $('#toast'),
}
const cam = new Cam(),
  earth = new Earth(),
  over = new Overlay(map, cam, earth),
  tac = new Tactical(),
  son = new SonarView(),
  rev = new Reveal(cam)
let gpu: THREE.WebGPURenderer,
  dpr = 1,
  packText = '',
  playing = false,
  start: number[] = [],
  preview: Link | null = null,
  lastTone = '',
  said = 0,
  topAlert = -1,
  plumes = 0,
  salvos = new Map<number, { to: LL; f: number; k: string; left: number }>(),
  calling = false,
  ended = false,
  speed = 1,
  room: (Link & { say(m: object): void }) | null = null
const read = new Set<number>()

// ---- small things ----
let tt = 0
function toast(s: string, bad = false) {
  if (!s) return
  E.toast.textContent = s
  E.toast.className = bad ? 'on bad' : 'on'
  clearTimeout(tt)
  tt = window.setTimeout(() => (E.toast.className = ''), bad ? 3600 : 2600)
  sound.cue(bad ? 'no' : 'yes')
}
lines.push((r) => {
  if (r.err) toast(r.err, true)
  else if (r.ok) toast(r.ok)
})
const free = () =>
  (G.sel?.k === 'units' ? G.sel.ids : []).filter((i) => {
    const u = unit(i)
    return u && u.st === 'ready'
  })
const unit = (i: number): Unit | undefined => G.v?.units.find((u) => u.id === i)
const fly = (p: LL | null | undefined, h?: number) => {
  if (p) cam.fly({ la: p[0], lo: p[1], h: h ?? clamp(cam.s.h, 1100, 5200) })
}
const solo = () => !!G.v?.solo

// ---- selecting ----
function pickNation(id: number) {
  G.sel = { k: 'nation', id }
  G.card = null
  G.ledger = null
  P.costs = null
  P.targets = null
  P.leakTo = -1
  P.flag = false
  if (id === G.v?.me) G.lens = null
  void detail()
  if (G.v?.kind === 'crisis') void G.link?.order({ do: 'look', at: id })
}
async function detail() {
  const s = G.sel
  if (!s || !G.link || !G.v || !playing) return
  if (s.k === 'nation') {
    const id = s.id,
      me = G.v.me
    const lens = cam.s.h > 2600
    const [c, l, r, k, t] = await Promise.all([
      query<NationCard>({ q: 'nation', id }),
      id !== me ? query<Ledger>({ q: 'ledger', a: id, b: me }) : null,
      id !== me && lens ? query<[number, number][]>({ q: 'rels', id }) : null,
      query<Costs>({ q: 'costs', at: id === me ? 255 : id }),
      P.tab === 'force' && id !== me ? query<Targets>({ q: 'targets', of: id }) : null,
    ])
    if (G.sel !== s) return
    if (c && 'leader' in c) G.card = c
    if (l && 'entries' in l) G.ledger = l
    G.lens = Array.isArray(r) ? { id, rel: r } : null
    if (k && 'steps' in k) P.costs = k
    if (t && 'bases' in t) P.targets = t
    tint()
    ui5()
  }
}
function select(units: number[]) {
  G.sel = units.length ? { k: 'units', ids: units } : null
  G.lens = null
  G.plan = null
  G.aim = null
  sound.cue('click')
  tint()
  ui5()
}
function clear() {
  G.sel = null
  G.lens = null
  G.card = null
  G.aim = null
  G.plan = null
  P.plan = null
  E.menu.replaceChildren()
  tint()
  ui5()
}

// ---- colour of the land ----
const rgb = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16))
function tint() {
  const T = earth.tint
  const n = G.st?.names.length ?? 0
  T.fill(0)
  const set = (i: number, h: string, a: number) => {
    const [r, g, b] = rgb(h)
    T.set([r, g, b, Math.round(a * 255)], i * 4)
  }
  const FR = ['#ff8534', '#e8762f', '', '#4f93cf', '#6ab4f5'],
    A = [0.92, 0.72, 0, 0.6, 0.85]
  const lens = G.lens
  for (let i = 0; i < n; i++) {
    const b = lens ? lens.rel[i][0] : band(i)
    if (lens && i === lens.id) set(i, playing ? '#dfeaf0' : '#ffd98a', playing ? 0.55 : 0.95)
    else if (!lens && !playing) continue
    else if (b === 5 || (playing && i === G.v?.me)) set(i, '#cfe4f4', 0.74)
    else if (b !== 2) set(i, FR[b], A[b])
    if (G.slow.nations?.[i]?.[4]) set(i, '#1b1b1d', 0.8)
  }
  earth.tinted()
}

// ---- pictures from the core ----
function onView(v: View) {
  G.prev = G.v
  G.v = v
  G.tv = performance.now()
  for (const k of [
    'nations',
    'bases',
    'dead',
    'leases',
    'wars',
    'agendas',
    'advice',
    'sonar',
    'radar_to',
    'eyes',
    'intel',
    'doctored',
    'brink',
    'vaults',
    'marks',
    'crisis',
    'result',
  ] as const)
    if (v[k] !== undefined) (G.slow as unknown as Record<string, unknown>)[k] = v[k]
  if (!playing) return
  if (v.nations) {
    if (!start.length) start = v.nations.map((x) => x[1])
    const key = v.nations.map((x) => x[0] + '' + x[4]).join('')
    if (key !== lastTone) {
      lastTone = key
      tint()
    }
    if (v.dead) dark(v.dead)
  }
  const na = v.alerts.filter((a) => a.id > topAlert)
  if (na.length) {
    if (topAlert >= 0) {
      const w = na.find((a) => a.tone === 'red') ?? na[na.length - 1]
      sound.cue(w.tone === 'red' ? 'red' : 'alert')
      $('#live').textContent = na.map((a) => `${a.title}. ${a.text}`).join('. ')
    }
    topAlert = Math.max(...na.map((a) => a.id))
  }
  const np = v.prompts.filter((p) => !G.prev?.prompts.some((q) => q.id === p.id))
  if (np.length && G.prev) {
    sound.cue('phone', np[0].title)
    $('#live').textContent = `${np[0].title}. ${np[0].text}`
  }
  for (const p of np)
    if (p.k === 'bombers' && G.shown === 'map' && !v.call) {
      G.sel = { k: 'prompt', id: p.id }
      G.lens = null
      tint()
      fly(p.loc, 1500)
    }
  // things that landed
  const cur = new Map(v.salvos.map((s) => [s.id, { to: s.to, f: s.f, k: s.k, left: s.left }]))
  for (const [id, s] of salvos)
    if (!cur.has(id) && s.f > 0.9 && s.k !== 'nuke') {
      G.boom.push({ p: s.to, t: performance.now(), big: false })
      if (km(s.to, [cam.s.la, cam.s.lo]) < 4000) sound.cue('hit')
    }
  salvos = cur
  if (v.plumes.length > plumes) {
    for (const p of v.plumes.slice(plumes)) {
      G.boom.push({ p: p.from, t: performance.now(), big: true })
      boom(p.from)
    }
  }
  plumes = v.plumes.length
  const ws = v.warnings.flatMap((w) => w.said).length
  if (ws > said) {
    const s = v.warnings.flatMap((w) => w.said).slice(-1)[0]
    sound.cue('ping', s)
    sound.speak(s)
  }
  said = ws
  if (v.warnings.length && !G.prev?.warnings.length) {
    const w = v.warnings[0]
    sound.cue('red')
    sound.speak('Launch detected')
    G.shown = 'map'
    tac.close()
    son.close()
    clear()
    M.at = ''
    aimLaunch(w.from, w.to)
  }
  if (!v.warnings.length && G.prev?.warnings.length && !v.over) {
    sound.hush()
    cam.home()
  }
  sound.set(v.paused ? 'off' : v.warnings.length ? 'launch' : v.mode === 'launch' ? 'crisis' : v.mode)
  if (v.call && !calling) {
    calling = true
    G.shown = 'map'
    tac.close()
    son.close()
    if (OF.to !== v.call.with) fresh(v.call.with)
    sound.cue('phone', 'The hotline is ringing')
    void query<NationCard>({ q: 'nation', id: v.call.with }).then((c) => {
      if ('leader' in c) G.card = c
    })
    void weigh()
  }
  if (!v.call) calling = false
  if (v.over && !ended) {
    ended = true
    finish()
  }
}
function dark(d: number[]) {
  const key = d.join()
  if (dark.k === key) return
  dark.k = key
  earth.lightsOut(d.map((i) => ({ p: G.st!.cities[i][2], km: 210 + Math.sqrt(G.st!.cities[i][3]) * 0.06 })))
}
dark.k = ''
function boom(p: LL) {
  sound.cue('boom', 'Detonation')
  if (km(p, [cam.s.la, cam.s.lo]) > 5000) fly(p, 7000)
  if (G.set.flash) {
    const f = $('#flash')
    f.animate([{ opacity: 0 }, { opacity: 0.55, offset: 0.06 }, { opacity: 0 }], { duration: 2200, easing: 'ease-out' })
  }
}
/** find a view that shows where it came from, the top of its arc and where it lands, clear of the panels */
function aimLaunch(a: LL, b: LL) {
  const w = innerWidth,
    h = innerHeight,
    keep = { ...cam.s },
    A0 = vec(a),
    B0 = vec(b),
    far = km(a, b),
    ap = clamp(far * 0.16, 300, 1300)
  const tall = w < h
  const box = tall ? [0.12, 0.88, 0.4, 0.68] : [0.17, 0.83, 0.3, 0.76]
  let top = { c: 1e18, s: keep }
  const pts3: [ReturnType<typeof vec>, number][] = [
    [A0, 0],
    [slerp(A0, B0, 0.5), ap],
    [B0, 0],
    [slerp(A0, B0, 0.25), ap * 0.75],
    [slerp(A0, B0, 0.75), ap * 0.75],
  ]
  for (const f of [0.45, 0.6, 0.75]) {
    const m = ll(slerp(A0, B0, f))
    for (const tilt of [16, 34, 50])
      for (const k of [0.55, 0.8, 1.1, 1.5])
        for (let hd = -80; hd <= 80; hd += 20) {
          const s = { la: m[0], lo: m[1], h: clamp(far * k, 1700, 13000), hd, tilt }
          cam.s = s
          cam.solve()
          let c = k * 0.5 + (3 - tilt / 17) * 0.12
          const q = pts3.map(([p, z]) => cam.at(p, z))
          if (q[2] && !tall) c += Math.max(0, 0.44 - q[2][0] / w) * 5
          for (const p of q)
            c += p
              ? Math.max(0, box[0] - p[0] / w, p[0] / w - box[1]) * 9 +
                Math.max(0, box[2] - p[1] / h, p[1] / h - box[3]) * 9
              : 5
          if (q[0] && q[2]) c -= Math.min(0.55, Math.hypot(q[0][0] - q[2][0], q[0][1] - q[2][1]) / w)
          if (c < top.c) top = { c, s }
        }
  }
  cam.s = keep
  cam.solve()
  cam.fly(top.s, 1100)
}

// ---- starting and ending ----
async function begin(s: Setup) {
  M.at = ''
  M.busy = ''
  stopAll()
  showLoad('Reading the room')
  G.link = local(packText, s, {
    view: onView,
    ready: () => void ready(),
    fail: (w) => {
      hideLoad()
      toast(w, true)
      toMenu()
    },
  })
}
async function ready() {
  G.v = null
  G.st = await query<Statics>({ q: 'static' })
  playing = true
  ended = false
  start = []
  topAlert = -1
  said = 0
  plumes = 0
  salvos.clear()
  lastTone = ''
  read.clear()
  dark.k = ''
  earth.lightsOut([])
  G.boom = []
  speed = 1
  M.at = ''
  hideLoad()
  const me = G.st.me
  M.sx = { a: me, b: G.st.names.findIndex((n, i) => i !== me && n.tier <= 2), find: '' }
  const c = G.st.names[me].cap
  document.body.classList.add('in')
  cam.back = []
  cam.s = { ...cam.s, h: 15000 }
  cam.fly({ la: c[0], lo: c[1], h: 8200 }, 1500, false)
  sound.set('calm')
}
function stopAll() {
  preview?.close()
  preview = null
  if (G.link && G.link !== room) G.link.close()
  G.link = null
  playing = false
  G.v = null
  G.prev = null
  G.slow = {} as Slow
  G.sel = null
  G.lens = null
  G.plan = null
  G.aim = null
  G.shown = 'map'
  tac.close()
  son.close()
  rev.close()
  E.call.replaceChildren()
  E.warn.replaceChildren()
  for (const e of [E.top, E.left, E.right, E.orders, E.tl]) paint(e, '')
}
async function toMenu(at: Screen = 'title') {
  room?.close()
  room = null
  M.lobby = null
  stopAll()
  sound.set('off')
  M.at = at
  document.body.classList.remove('in')
  earth.lightsOut([])
  dark.k = ''
  await look()
  tint()
  if (at === 'title') cam.fly({ la: 34, lo: 18, h: 15500 }, 900, false)
}
/** the globe behind the menus, with real starting friendships but no time passing */
function look(): Promise<void> {
  return new Promise((ok) => {
    const s: Setup = { seed: 1, players: [{ nation: 'ISL', name: '' }], mode: 'sandbox', difficulty: 1, memory: [] }
    preview = local(packText, s, {
      view: (v) => {
        if (!playing) {
          G.v = v
          G.tv = 0
        }
      },
      fail: (w) => {
        toast(w, true)
        ok()
      },
      ready: async () => {
        preview!.speed!(0)
        G.link = preview
        G.st = await preview!.query<Statics>({ q: 'static' })
        ok()
      },
    })
  })
}
function navy(i: number) {
  const p = M.pack!,
    id = p.nations[i].id,
    st = G.st
  if (!st) return null
  const l = p.leases.find((x) => x.tenant === id && x.units.ships > 0)
  const host = p.nations.findIndex((x) => x.id === p.nations[i].navy_host)
  const c = st.names[i].cap
  const b = l
    ? st.bases.find((x) => x[2] === l.base)
    : st.bases.filter((x) => x[0] === host && x[1] === 'port').sort((a, b) => km(a[3], c) - km(b[3], c))[0]
  return b ? { p: b[3], name: b[2] } : null
}
async function see(i: number) {
  M.id = i
  G.navy = navy(i)
  const n = M.pack!.nations[i]
  cam.fly({ la: n.label[0], lo: n.label[1], h: [0, 14500, 12000, 10500, 9000, 7600][n.tier], ...{} }, 900, false)
  ui5()
  if (preview) {
    const r = await preview.query<[number, number][]>({ q: 'rels', id: i })
    if (M.id === i && Array.isArray(r)) {
      G.lens = { id: i, rel: r }
      tint()
      ui5()
    }
  }
}
function finish() {
  sound.set('off')
  const cr = G.slow.crisis
  if (cr) {
    if (cr.won) {
      const b = best()
      const o: Best | undefined = b[cr.id]
      b[cr.id] = {
        fast: Math.min(o?.fast ?? 1e12, cr.real),
        calm: Math.min(o?.calm ?? 1e9, Math.round(cr.peak)),
        won: (o?.won ?? 0) + 1,
      }
      save('best', b)
    }
    M.at = 'done'
    ui5()
    return
  }
  if (G.v!.kind === 'flashpoint' && solo()) remember(start)
  void reveal()
}
async function reveal() {
  M.at = ''
  const r = await query<RevealQ & { err?: string }>({ q: 'reveal' })
  if (r.err) {
    toast(r.err, true)
    return
  }
  clear()
  G.shown = 'reveal'
  G.boom = []
  earth.lightsOut([])
  dark.k = ''
  rev.onevent = (e) => {
    if (e.kind === 'detonation' && e.loc) {
      G.boom.push({ p: e.loc, t: performance.now(), big: true })
      sound.cue('hit')
    } else sound.cue('click')
  }
  rev.open(r, sound.stream())
  if (G.slow.dead) setTimeout(() => dark(G.slow.dead!), 90000)
  for (const e of [E.top, E.left, E.right, E.orders, E.tl]) paint(e, '')
}
const showLoad = (s: string) => {
  const l = $('#load')
  l.classList.remove('gone')
  l.querySelector('p')!.textContent = s
}
const hideLoad = () => $('#load').classList.add('gone')

// ---- actions ----
let clip: Blob | null = null
const A: Record<string, (a: any, e: HTMLElement) => void | Promise<unknown>> = {
  me: () => pickNation(G.v!.me),
  close: clear,
  nation: (i) => {
    pickNation(i)
    fly(G.st!.names[i].label, clamp(cam.s.h, 3000, 9000))
  },
  tab: (k) => {
    P.tab = k
    void detail()
    ui5()
  },
  own: (k) => {
    P.own = k
    ui5()
  },
  order: (o) =>
    void order(o).then((ok) => {
      if (ok) void detail()
    }),
  vote: ([id, yes]) => void order({ do: 'vote', id, yes }),
  answer: async ([id, opt]) => {
    if (await order({ do: 'answer', id, opt })) {
      if (G.sel?.k === 'prompt') clear()
      if (G.shown === 'tactical' && tac.on?.prompt === id && opt !== 0) back()
    }
  },
  prompt: (id) => {
    G.sel = { k: 'prompt', id }
    G.lens = null
    const p = G.v!.prompts.find((q) => q.id === id)
    if (p?.loc) fly(p.loc, clamp(cam.s.h, 1500, 5200))
    else if (p?.from != null) fly(G.st!.names[p.from].label, 6000)
    tint()
    ui5()
  },
  alert: (id) => {
    const a = G.v!.alerts.find((q) => q.id === id)
    read.add(id)
    if (a?.loc) fly(a.loc, 2600)
    if (a?.nation != null) {
      if (a.loc) {
        G.sel = { k: 'nation', id: a.nation }
        G.lens = null
        void detail()
      } else A.nation(a.nation, E.top)
    }
    ui5()
  },
  advice: (n) => {
    if (n != null) A.nation(n, E.top)
    else A.all('ship', E.top)
  },
  show: () => {
    const c = G.slow.crisis!
    if (c.look) fly(c.look, 3600)
    const s = c.show ?? ''
    if (s.startsWith('nation:')) {
      const i = G.st!.names.findIndex((n) => n.id === s.slice(7))
      if (i >= 0) {
        P.tab = 'ledger'
        pickNation(i)
      }
    } else if (s === 'prompts' && G.v!.prompts.length) A.prompt(G.v!.prompts[G.v!.prompts.length - 1].id, E.top)
    else if (s === 'contacts' && G.v!.contacts.length) {
      const k = [...G.v!.contacts].sort((a, b) => b.conf - a.conf)[0]
      G.sel = { k: 'contact', no: k.no }
      fly(k.p, 2200)
    }
  },
  unit: (id) => {
    const u = unit(id)
    select([id])
    if (u) fly(u.p, Math.min(cam.s.h, 3200))
  },
  all: (k) => {
    const us = G.v!.units.filter((u) => u.c === k && u.st === 'ready')
    if (!us.length) {
      toast('None ready', true)
      return
    }
    select(us.map((u) => u.id))
  },
  clock: () => {
    if (!solo()) {
      M.at = 'pause'
      ui5()
      return
    }
    if (G.v!.paused) void order({ do: 'pause', on: false })
    else if (G.v!.mode === 'crisis') void order({ do: 'calm' })
    else void order({ do: 'pause', on: true })
  },
  pause: () => void order({ do: 'pause', on: !G.v!.paused }),
  aim: (k) => {
    const us = free().filter((i) => k !== 'nuke' || unit(i)!.nk)
    if (!us.length) {
      toast('Nothing here is ready', true)
      return
    }
    G.aim = G.aim?.k === k ? null : { k, units: us }
    ui5()
  },
  target: (t) => planTo(t, false),
  planunit: (u) => {
    const p = G.plan!
    p.units = p.units.includes(u) ? p.units.filter((x) => x !== u) : [...p.units, u]
    void replan()
  },
  unplan: () => {
    G.plan = null
    P.plan = null
    ui5()
  },
  strike: async () => {
    const p = G.plan!
    const ok = P.plan!.items.filter((i) => !i.err && p.units.includes(i.u)).map((i) => i.u)
    if (await order({ do: 'strike', units: ok, target: p.target, nuke: p.nuke })) {
      G.plan = null
      P.plan = null
      ui5()
    }
  },
  climb: ([to, at, nm, will]) => {
    if (to >= 4) {
      M.sure = {
        q: `${nm}${at != null ? ` against ${the(at)}` : ''}. ${will} Will, and everyone will see it.`,
        o: { do: 'step', to, at },
      }
      M.at = 'sure'
      ui5()
    } else void order({ do: 'step', to, at }).then(() => detail())
  },
  climbto: ([nm, at]) => {
    const i = G.st!.steps.indexOf(nm)
    A.climb([i, at, nm, P.costs?.steps[i - 1]?.will ?? '?'], E.top)
  },
  sure: (x) => {
    M.sure = x
    M.at = 'sure'
    ui5()
  },
  sureyes: () => {
    M.at = ''
    void order(M.sure!.o).then(() => {
      void detail()
      void replan()
    })
    ui5()
  },
  whisper: (k) => {
    if (k === 'leak') P.leakTo = P.leakTo === 1 ? -1 : 1
    else P.flag = !P.flag
    ui5()
  },
  leakto: ([about, to]) => {
    P.leakTo = -1
    void order({ do: 'leak', to, about }).then(() => detail())
  },
  flagon: ([victim, blame]) => {
    P.flag = false
    M.sure = {
      q: `Strike ${the(victim)} and leave ${the(blame)}'s fingerprints? If it comes out, it never fades.`,
      o: { do: 'false_flag', victim, blame },
    }
    M.at = 'sure'
    ui5()
  },
  follow: (no) => near(no, false),
  attack: (no) => near(no, true),
  pingit: (no) => {
    const k = G.v!.contacts.find((c) => c.no === no)
    const u =
      k &&
      G.v!.units.filter((q) => (q.c === 'ship' || q.c === 'sub') && q.at === null && q.st === 'ready').sort(
        (a, b) => km(a.p, k.p) - km(b.p, k.p),
      )[0]
    if (!u) {
      toast('No ship at sea to ping with', true)
      return
    }
    if (km(u.p, k!.p) > 60) {
      toast(`${uname(u)} is ${Math.round(km(u.p, k!.p))} km away. Shadow it first`, true)
      return
    }
    sound.cue('ping', 'Ping')
    void order({ do: 'ping', unit: u.id })
  },
  call: async (i) => {
    fresh(i)
    if (await order({ do: 'call', to: i })) sound.cue('phone')
  },
  offer: async (i) => {
    fresh(i)
    await order({ do: 'call', to: i })
  },
  threaten: (i) => {
    M.sure = {
      q: `Threaten ${the(i)}? If you do not follow through, the next one counts for less.`,
      o: { do: 'threaten', to: i },
    }
    M.at = 'sure'
    ui5()
  },
  deal: (k: string) => {
    const d = OF.deal
    if (k === 'apology' || (k === 'radar' && !wants('radar') && false)) d.apology = !d.apology
    else if (k === 'radar' || k === 'intel' || k === 'let_base') toggleDeal(k)
    else {
      const w = k as Want['k']
      d.want = wants(w) ? d.want.filter((x) => x.k !== w) : [...d.want, { k: w } as Want]
    }
    void weigh()
  },
  aid: (n) => {
    OF.deal.aid = clamp(OF.deal.aid + n, 0, 400)
    void weigh()
  },
  counter: () => {
    const c = G.v!.call?.counter
    if (c) {
      OF.deal = { ...c, want: [...c.want] }
      void weigh()
    }
  },
  send: async () => {
    await order({ do: 'offer', to: G.v!.call!.with, deal: OF.deal })
    void weigh()
  },
  hangup: () => void order({ do: 'hang_up' }),
  intent: (k) => {
    sound.cue('click')
    void order({ do: 'intent', intent: k, amt: 0 }).then(() => weigh())
  },
  launch: ([k, who]) => {
    sound.cue('click')
    if (k === 6 && !G.v!.warnings[0]?.fired) {
      if (!armed) {
        armed = true
        toast('Press again to fire back. It cannot be undone', true)
        setTimeout(() => (armed = false), 3500)
        return
      }
      armed = false
    }
    void order({ do: 'launch', choice: k, who })
  },
  sonar: (u) => {
    son.open(u)
    G.shown = 'sonar'
    sound.cue('sonar')
  },
  tactical: (p) => {
    tac.open({ prompt: p, units: [] })
    G.shown = 'tactical'
  },
  map: back,
  go: (s: Screen) => {
    if (s === 'settings' || s === 'help') M.from = M.at
    M.at = s
    if (s === '' && G.v?.paused && playing) void order({ do: 'pause', on: false })
    if (s === 'title') {
      G.lens = null
      M.id = -1
      tint()
      cam.fly({ la: 34, lo: 18, h: 15500 }, 900, false)
    }
    ui5()
  },
  choose: (m) => {
    M.mode = m
    M.at = 'pick'
    M.q = ''
    void see(M.id >= 0 ? M.id : M.pack!.nations.findIndex((n) => n.id === 'GBR'))
  },
  see: (i) => void see(i),
  hard: (n) => {
    M.hard = n
    ui5()
  },
  live: (b) => {
    M.live = b
    ui5()
  },
  camp: (b) => {
    M.camp = b
    ui5()
  },
  forget: () => {
    save('campaign', { n: 0, mem: {} })
    ui5()
  },
  play: (id) => {
    sound.wake()
    if (M.mode === 'lobby') {
      room?.say({ t: 'pick', nation: id })
      M.at = 'lobby'
      ui5()
    } else void begin(setup(id))
  },
  crisis: (id) => {
    sound.wake()
    const s = M.pack!.scenarios.find((x) => x.id === id)!
    void begin({
      seed: s.seed,
      players: [{ nation: s.nation, name: M.name || 'You' }],
      mode: 'crisis',
      scenario: s.id,
      difficulty: 1,
      memory: [],
    })
  },
  quit: () => void toMenu(),
  again: () => {
    const n = G.st!.names[G.v!.me].id
    void begin(setup(n))
  },
  reveal: () => void reveal(),
  revplay: () => {
    if (rev.r && rev.at >= rev.r.end) rev.seek(0)
    rev.playing = !rev.playing || rev.at === 0
  },
  clip: async () => {
    const b = await rev.save()
    if (!b || !b.size) {
      toast('This browser cannot record a clip', true)
      return
    }
    if (M.clip) URL.revokeObjectURL(M.clip)
    clip = b
    M.clip = URL.createObjectURL(b)
    M.at = 'clip'
    ui5()
  },
  replay: async () => {
    const r = (await G.link?.replay?.()) as { err?: string } | undefined
    if (!r || r.err) {
      M.verify = r?.err ?? 'No match is running'
      ui5()
      return
    }
    const s = JSON.stringify(r)
    const f = await saveFile(`brinkline-${G.st!.seed}.json`, new Blob([s], { type: 'application/json' }))
    M.verify = f.ok ? `${Math.ceil(s.length / 1024)} kB. Check it with: brinkline replay` : f.say
    ui5()
  },
  keepclip: async () => {
    if (!clip) return
    const f = await saveFile(`brinkline.${clip.type.includes('mp4') ? 'mp4' : 'webm'}`, clip)
    toast(f.say, !f.ok)
  },
  join: () => {
    sound.wake()
    M.busy = ''
    M.lobby = null
    M.at = 'lobby'
    save('me', { name: M.name })
    connect()
  },
  invite: async () => {
    const u = new URL(document.baseURI)
    u.search = `?code=${M.lobby?.code ?? ''}`
    u.hash = ''
    try {
      await navigator.clipboard.writeText(u.href)
      M.busy = 'copied'
    } catch {
      toast(u.href)
    }
    ui5()
  },
  leave: () => void toMenu(),
  begin: () => room?.say({ t: 'start', difficulty: M.hard }),
  voice: (on) => room?.say({ t: 'voice', on }),
  rejoin: () => {
    M.code = load('seat', { s: '', c: '', t: 0 }).c
    A.join(null, E.top)
  },
  sandbox: () => {
    M.at = 'sandbox'
    ui5()
  },
}
let armed = false
const toggleDeal = (k: 'radar' | 'intel' | 'let_base') => {
  OF.deal[k] = !OF.deal[k]
}
function back() {
  G.shown = 'map'
  tac.close()
  son.close()
  ui5()
}
async function weigh() {
  const i = OF.to
  if (i < 0) return
  ui5()
  const r = await query<{
    pct: number | null
    sure: number
    reasons: string[]
    blocker?: string | null
    short?: boolean
    err?: string
  }>({ q: 'offer', to: i, deal: OF.deal })
  if (r.err || OF.to !== i) return
  OF.pct = r.pct
  OF.reasons = r.reasons ?? []
  OF.short = !!r.short
  OF.blocker = r.blocker ?? null
  ui5()
}
/** the closest free unit that can go and look */
function near(no: number, hot: boolean) {
  const k = G.v!.contacts.find((c) => c.no === no)
  if (!k) return
  const mine = free().filter((i) => unit(i)!.c !== 'missile')
  const pool = mine.length
    ? mine.map((i) => unit(i)!)
    : G.v!.units.filter(
        (u) =>
          u.st === 'ready' &&
          u.c !== 'missile' &&
          u.c !== 'bomber' &&
          (k.c !== 'sub' || u.c === 'ship' || u.c === 'sub'),
      )
  const u = pool.sort((a, b) => km(a.p, k.p) / spd(a) - km(b.p, k.p) / spd(b))[0]
  if (!u) {
    toast('Nothing free to send', true)
    return
  }
  if (hot && k.o !== undefined && band(k.o) >= 2) {
    M.sure = {
      q: `That is ${the(k.o)}, and ${band(k.o) >= 3 ? 'a friend' : 'not an enemy'}. Attack anyway?`,
      o: { do: 'engage', unit: u.id, contact: no },
    }
    M.at = 'sure'
    ui5()
    return
  }
  if (hot && k.o === undefined) {
    M.sure = {
      q: `You do not know whose this is. At ${Math.round(k.conf)}% it could be a neutral.`,
      o: { do: 'engage', unit: u.id, contact: no },
    }
    M.at = 'sure'
    ui5()
    return
  }
  void order({ do: hot ? 'engage' : 'shadow', unit: u.id, contact: no }).then((ok) => {
    if (ok) toast(`${uname(u)} ${hot ? 'is attacking' : 'is on its way'}`)
  })
}
const spd = (u: Unit) => ({ missile: 1, ship: 45, sub: 25, fighter: 900, bomber: 800 })[u.c]
async function planTo(t: { base: number } | { city: number }, nuke: boolean) {
  const city = 'city' in t
  const hot = nuke || city
  const mine = free()
  const all = mine.length
    ? mine
    : G.v!.units.filter((u) => u.st === 'ready' && (hot ? u.nk > 0 : u.c === 'missile' || u.am > 0)).map((u) => u.id)
  if (!all.length) {
    toast(hot ? 'No nuclear package is ready' : 'Nothing is ready to fire', true)
    return
  }
  const r = await query<PlanQ & { err?: string }>({ q: 'plan', units: all.slice(0, 40), target: t, nuke: hot })
  if (r.err) {
    toast(r.err, true)
    return
  }
  const ok = r.items.filter((i) => !i.err).sort((a, b) => a.fly! - b.fly!)
  if (!ok.length) {
    toast(r.items[0]?.err ?? 'Nothing you have can reach it', true)
    return
  }
  G.plan = { units: (mine.length ? ok : ok.slice(0, hot ? 1 : 4)).map((i) => i.u), target: t, nuke: hot }
  G.aim = null
  P.plan = null
  const show = [...ok.map((i) => i.u).slice(0, 8), ...(mine.length ? mine.slice(0, 4) : [])]
  planSet = [...new Set(show)]
  await replan()
  fly(r.to, 5200)
}
let planSet: number[] = []
async function replan() {
  const p = G.plan
  if (!p) return
  const on = p.units
  const r = await query<PlanQ & { err?: string }>({
    q: 'plan',
    units: on.length ? on : planSet,
    target: p.target,
    nuke: p.nuke,
  })
  if (r.err || G.plan !== p) return
  const rest = planSet.filter((u) => !on.includes(u))
  if (rest.length && on.length) {
    const q = await query<PlanQ>({ q: 'plan', units: rest, target: p.target, nuke: p.nuke })
    r.items.push(...(q.items ?? []).map((i) => ({ ...i, wait: Math.max(0, r.total - (i.fly ?? 0)) })))
  }
  P.plan = r
  ui5()
}
function connect() {
  const u = new URL('ws', document.baseURI)
  u.protocol = u.protocol === 'https:' ? 'wss:' : 'ws:'
  const code = M.code.trim().toUpperCase()
  const old = load('seat', { s: '', c: '', t: 0 })
  room = remote(
    u.href,
    { name: M.name || 'Guest', code, seat: code && old.c === code ? old.s : '' },
    {
      view: onView,
      ready: () => {
        preview?.close()
        preview = null
        G.link = room
        G.v = null
        showLoad('Joining the match')
        void ready()
      },
      fail: (w) => {
        hideLoad()
        M.busy = w
        void toMenu('join')
      },
      note: (s) => toast(s),
      lobby: (l) => {
        save('seat', { s: l.seat, c: l.code, t: Date.now() })
        M.voice = l.voice
        M.lobby = l
        G.hosted = l.hosted
        if (!playing && M.at !== 'pick') M.at = 'lobby'
        ui5()
      },
    },
  )
}

document.addEventListener('click', (e) => {
  const t = (e.target as Element).closest<HTMLElement>('[data-act]')
  if (!E.menu.contains(e.target as Node)) E.menu.replaceChildren()
  if (!t) return
  sound.wake()
  if (t.getAttribute('aria-disabled') === 'true') {
    if (t.title) toast(t.title, true)
    return
  }
  if (t.dataset.act === 'revseek') {
    const r = t.getBoundingClientRect()
    rev.seek((e.clientX - r.left) / r.width)
    return
  }
  const f = A[t.dataset.act!]
  if (f) void f(JSON.parse(t.dataset.arg ?? 'null'), t)
  if (E.menu.contains(t)) E.menu.replaceChildren()
})
document.addEventListener('submit', (e) => {
  e.preventDefault()
  const i = $<HTMLInputElement>('#say')
  const s = i.value.trim()
  if (!s) return
  i.value = ''
  void order({ do: 'say', text: s }).then(() => weigh())
})
document.addEventListener('input', (e) => {
  const t = e.target as HTMLInputElement
  if (t.dataset.set) {
    const k = t.dataset.set
    const s = G.set as unknown as Record<string, unknown>
    s[k] = k === 'hand' ? (t.checked ? 'left' : 'right') : t.type === 'checkbox' ? t.checked : +t.value
    save('settings', G.set)
    apply()
    if (k !== 'sound' && k !== 'music') ui5()
    return
  }
  if (t.dataset.m) {
    ;(M as unknown as Record<string, unknown>)[t.dataset.m] = t.value
    if (t.dataset.m === 'q') ui5()
    return
  }
  if (t.dataset.sx) {
    if (t.dataset.sx === 'find') M.sx.find = t.value
    else M.sx[t.dataset.sx as 'a' | 'b'] = +t.value
    ui5()
    void traces()
  }
})
document.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && (e.target as HTMLElement).id === 'q') {
    const f = document.querySelector<HTMLElement>('#pick .list button')
    f?.click()
  }
  if (e.key === 'Enter' && ['me', 'code'].includes((e.target as HTMLElement).id)) void A.join(null, E.top)
})
async function traces() {
  if (G.v?.kind !== 'sandbox' || !playing) return
  const r = await query<typeof M.trace>({ q: 'trace', text: M.sx.find, nation: '' })
  if (Array.isArray(r)) M.trace = r
  ui5()
}
function apply() {
  const s = G.set
  document.documentElement.style.setProperty('--t', String(s.text))
  document.body.classList.toggle('left-hand', s.hand === 'left')
  cam.still = !s.motion
  sound.levels()
}

// ---- the map under the hand ----
const pts = new Map<number, { x: number; y: number }>()
let grab: LL | null = null,
  moved = 0,
  pinch = 0,
  box: { x: number; y: number } | null = null,
  hist: { x: number; y: number; t: number }[] = []
map.addEventListener('pointerdown', (e) => {
  sound.wake()
  map.focus({ preventScroll: true })
  try {
    map.setPointerCapture(e.pointerId)
  } catch {
    /* synthetic */
  }
  pts.set(e.pointerId, { x: e.clientX, y: e.clientY })
  moved = 0
  cam.stop()
  cam.vel = [0, 0]
  hist = []
  if (pts.size === 1) {
    grab = cam.pick(e.clientX, e.clientY)
    box = e.shiftKey && playing ? { x: e.clientX, y: e.clientY } : null
  } else {
    const [a, b] = [...pts.values()]
    pinch = Math.hypot(a.x - b.x, a.y - b.y)
    moved = 99
  }
  E.menu.replaceChildren()
})
map.addEventListener('pointermove', (e) => {
  const p = pts.get(e.pointerId)
  over.mouse = [e.clientX, e.clientY]
  if (!p) {
    hover(e.clientX, e.clientY)
    return
  }
  const dx = e.clientX - p.x,
    dy = e.clientY - p.y
  moved += Math.abs(dx) + Math.abs(dy)
  p.x = e.clientX
  p.y = e.clientY
  if (G.shown === 'tactical') {
    tac.drag(-dx)
    return
  }
  if (pts.size === 2) {
    const [a, b] = [...pts.values()]
    const d = Math.hypot(a.x - b.x, a.y - b.y)
    const mx = (a.x + b.x) / 2,
      my = (a.y + b.y) / 2
    if (pinch && d) cam.zoom(pinch / d, mx, my)
    pinch = d
    return
  }
  if (moved < (e.pointerType === 'touch' ? 9 : 4) || box) return
  map.classList.add('drag')
  if (e.altKey || e.ctrlKey || e.buttons === 2) {
    cam.turn(-dx * 0.25, -dy * 0.2)
    return
  }
  if (grab && cam.s.h < 9000) {
    cam.hold(grab, e.clientX, e.clientY)
  } else cam.spin(dx, dy)
  hist.push({ x: dx, y: dy, t: e.timeStamp })
  if (hist.length > 5) hist.shift()
})
const up = (e: PointerEvent) => {
  if (!pts.delete(e.pointerId)) return
  map.classList.remove('drag')
  if (pts.size) {
    grab = null
    return
  }
  if (box) {
    const a = box
    box = null
    const [x0, x1] = [Math.min(a.x, e.clientX), Math.max(a.x, e.clientX)],
      [y0, y1] = [Math.min(a.y, e.clientY), Math.max(a.y, e.clientY)]
    const ids = over.hits.flatMap((h) =>
      h.k === 'unit' && h.x >= x0 && h.x <= x1 && h.y >= y0 && h.y <= y1 ? h.ids : [],
    )
    if (ids.length) select(ids)
    return
  }
  if (moved < (e.pointerType === 'touch' ? 9 : 4) && e.button === 0)
    click(e.clientX, e.clientY, e.pointerType === 'touch', e.shiftKey)
  else if (
    G.set.motion &&
    hist.length > 2 &&
    e.timeStamp - hist[hist.length - 1].t < 60 &&
    cam.s.h > 2500 &&
    !(e.altKey || e.ctrlKey) &&
    e.button === 0
  ) {
    const n = hist.length
    cam.vel = [hist.reduce((a, b) => a + b.x, 0) / n, hist.reduce((a, b) => a + b.y, 0) / n]
  }
}
map.addEventListener('pointerup', up)
map.addEventListener('pointercancel', (e) => {
  pts.delete(e.pointerId)
  box = null
})
map.addEventListener('pointerleave', () => {
  over.mouse = null
  E.tip.textContent = ''
})
map.addEventListener(
  'wheel',
  (e) => {
    e.preventDefault()
    if (G.shown === 'tactical') {
      if (e.deltaY > 0) back()
      return
    }
    const k = Math.exp(clamp(e.deltaY * (e.deltaMode ? 24 : 1), -240, 240) * 0.0016)
    cam.zoom(k, e.clientX, e.clientY)
    if (k < 1 && cam.s.h < 32 && playing) closest()
  },
  { passive: false },
)
map.addEventListener('dblclick', (e) => {
  const g = cam.pick(e.clientX, e.clientY)
  if (g && !G.aim) cam.fly({ la: g[0], lo: g[1], h: cam.s.h * 0.45 })
})
map.addEventListener('contextmenu', (e) => {
  e.preventDefault()
  if (playing && moved < 5) menu(e.clientX, e.clientY)
})
/** all the way down: whatever is nearest is drawn as itself */
function closest() {
  const v = G.v
  if (!v || G.shown !== 'map' || v.warnings.length) return
  const at: LL = [cam.s.la, cam.s.lo]
  const us = v.units.filter((u) => u.at === null && u.st !== 'lost' && km(u.p, at) < 60),
    ks = v.contacts.filter((k) => k.conf >= 30 && km(k.p, at) < 60).sort((a, b) => b.conf - a.conf)
  if (!us.length && !ks.length) return
  const s: Subject = { units: us.slice(0, 3).map((u) => u.id), contact: ks[0]?.no }
  tac.open(s)
  G.shown = 'tactical'
  ui5()
}
let hoverT = 0
function hover(x: number, y: number) {
  const n = performance.now()
  if (n - hoverT < 45) return
  hoverT = n
  const h = playing || M.at === 'pick' ? over.hit(x, y) : null
  map.classList.toggle('over', !!h && !G.aim)
  map.classList.toggle('aim', !!G.aim)
  if (!playing || !h || h.k === 'nation') {
    E.tip.textContent = ''
    return
  }
  const [a, b] = over.tip(h)
  E.tip.innerHTML = `${esc(a)}${b ? `<small>${esc(b)}</small>` : ''}`
  E.tip.style.left = Math.min(innerWidth - 270, x + 16) + 'px'
  E.tip.style.top = y + 14 + 'px'
}
function click(x: number, y: number, touch: boolean, more: boolean) {
  if (G.shown !== 'map') return
  const h = over.hit(x, y, touch ? 12 : 3)
  const g = cam.pick(x, y)
  if (!playing) {
    if (M.at === 'pick') {
      const i = h?.k === 'nation' ? h.id : g ? earth.owner(g[0], g[1]) : null
      if (i != null) void see(i)
    }
    return
  }
  if (G.aim) {
    aimed(h, g)
    return
  }
  if (h && h.k !== 'nation') {
    if (h.k === 'unit') {
      const cur = more && G.sel?.k === 'units' ? G.sel.ids : []
      const same =
        G.sel?.k === 'units' &&
        h.ids.length > 1 &&
        G.sel.ids.length === h.ids.length &&
        h.ids.every((i) => (G.sel as { ids: number[] }).ids.includes(i))
      select(same ? [h.ids[0]] : [...new Set([...cur, ...h.ids])])
    } else if (h.k === 'contact') {
      G.sel = { k: 'contact', no: h.no }
      G.lens = null
      sound.cue('click')
      tint()
      ui5()
    } else if (h.k === 'base') {
      G.sel = { k: 'base', id: h.id }
      G.lens = null
      tint()
      ui5()
    } else if (h.k === 'other') pickNation(h.o)
    else if (h.k === 'city') pickNation(G.st!.cities[h.id][0])
    return
  }
  const i = h?.k === 'nation' ? h.id : g ? earth.owner(g[0], g[1]) : null
  if (i != null) {
    sound.cue('click')
    pickNation(i)
  } else clear()
}
function aimed(h: Hit | null, g: LL | null) {
  const a = G.aim!
  if (a.k === 'strike' || a.k === 'nuke') {
    if (h?.k === 'contact') {
      G.aim = null
      near(h.no, true)
      return
    }
    const t = h?.k === 'base' ? { base: h.id } : h?.k === 'city' ? { city: h.id } : g ? nearest(g) : null
    if (!t) {
      toast('Point at a base or a city', true)
      return
    }
    void planTo(t, a.k === 'nuke')
    return
  }
  if (!g) return
  const us = a.units
  if (a.k === 'move' && h?.k === 'contact') {
    G.aim = null
    near(h.no, false)
    return
  }
  if (a.k === 'exercise') {
    const i = earth.owner(g[0], g[1])
    if (i == null) {
      toast('Point at a country', true)
      return
    }
    G.aim = null
    void order({ do: 'exercise', unit: us[0], near: i })
    return
  }
  if (a.k === 'decoy') {
    G.aim = null
    void order({ do: 'decoy', class: a.cls, lat: g[0], lon: g[1] })
    return
  }
  G.aim = null
  void order({ do: 'move', units: us, lat: g[0], lon: g[1], standing: a.k === 'standing' })
  ui5()
}
function nearest(g: LL): { base: number } | null {
  let b = -1,
    d = 90 + cam.s.h * 0.05
  G.st!.bases.forEach((x, i) => {
    if (x[0] === G.v!.me) return
    const q = km(x[3], g)
    if (q < d) {
      d = q
      b = i
    }
  })
  return b >= 0 ? { base: b } : null
}
function menu(x: number, y: number) {
  const h = over.hit(x, y, 4),
    g = cam.pick(x, y)
  const us = free(),
    go = us.filter((i) => unit(i)!.c !== 'missile')
  const b: ReturnType<typeof raw>[] = []
  const add = (l: string, a: string, v: unknown) =>
    b.push(html`<button data-act="${a}" data-arg="${JSON.stringify(v)}">${l}</button>`)
  if (h?.k === 'contact') {
    add(us.length ? 'Follow it' : 'Send the nearest unit', 'follow', h.no)
    add('Attack it', 'attack', h.no)
  } else if (h?.k === 'base' && G.st!.bases[h.id][0] !== G.v!.me)
    add(`Strike ${G.st!.bases[h.id][2]}`, 'target', { base: h.id })
  else if (h?.k === 'base' && us.length === 1)
    add('Make this its home', 'order', { do: 'rebase', unit: us[0], base: h.id })
  if (g && go.length && h?.k !== 'contact') {
    if (go.length === us.length && !h) {
      void order({ do: 'move', units: go, lat: g[0], lon: g[1], standing: false })
      return
    }
    add('Move here', 'order', { do: 'move', units: go, lat: g[0], lon: g[1], standing: false })
  }
  if (g && !go.length) {
    const i = earth.owner(g[0], g[1])
    if (i != null && i !== G.v!.me) {
      add(`Call ${name(i)}`, 'call', i)
      add('Open its ledger', 'nation', i)
    } else if (i == null) {
      b.push(raw('<h3>Put a decoy here, 9 Budget</h3>'))
      for (const c of ['ship', 'sub', 'bomber'])
        add({ ship: 'Ships', sub: 'A submarine', bomber: 'Bombers' }[c]!, 'order', {
          do: 'decoy',
          class: c,
          lat: g[0],
          lon: g[1],
        })
    }
  }
  if (!b.length) return
  E.menu.innerHTML = b.join('')
  E.menu.style.left = Math.min(innerWidth - 190, x) + 'px'
  E.menu.style.top = Math.min(innerHeight - 40 * b.length - 20, y) + 'px'
}
document.addEventListener('keydown', (e) => {
  const t = e.target as HTMLElement
  if (t instanceof HTMLInputElement && t.type !== 'range' && t.type !== 'checkbox') {
    if (e.key === 'Escape') t.blur()
    return
  }
  const k = e.key
  const v = G.v
  const L = playing && v?.warnings.length
  if (k === 'Escape') {
    if (M.at === 'title') return
    if (!playing) {
      A.go(M.at === 'pick' && M.mode === 'lobby' ? 'lobby' : 'title', E.top)
      return
    }
    if (M.at) {
      if (M.at !== 'done') A.go('', E.top)
    } else if (G.shown === 'reveal') return
    else if (G.shown !== 'map') back()
    else if (v?.call) A.hangup(null, E.top)
    else if (G.aim || G.sel || G.plan) clear()
    else {
      if (solo() && !v!.paused) void order({ do: 'pause', on: true })
      M.at = 'pause'
      ui5()
    }
    return
  }
  if (!playing || M.at || G.shown === 'reveal') return
  if (k === ' ') {
    if (t.tagName === 'BUTTON' && t.matches(':focus-visible')) return
    e.preventDefault()
    if (solo()) A.pause(null, t)
    return
  }
  if (L) {
    const i = '12345'.indexOf(k)
    if (i >= 0) document.querySelectorAll<HTMLElement>('#launch .five button')[i]?.click()
    return
  }
  if (v?.call) return
  if (k === 'Backspace') {
    e.preventDefault()
    cam.home()
    return
  }
  const pan = 60
  if (k === 'ArrowLeft') cam.spin(pan, 0)
  else if (k === 'ArrowRight') cam.spin(-pan, 0)
  else if (k === 'ArrowUp') cam.spin(0, pan)
  else if (k === 'ArrowDown') cam.spin(0, -pan)
  else if (k === '+' || k === '=') cam.zoom(0.8, innerWidth / 2, innerHeight / 2)
  else if (k === '-') cam.zoom(1.25, innerWidth / 2, innerHeight / 2)
  else if (k === 'Tab' && !(t.closest('#ui') && t.matches(':focus-visible'))) {
    const us = v!.units.filter((u) => u.st === 'ready' && u.c !== 'missile')
    if (!us.length) return
    e.preventDefault()
    const c = G.sel?.k === 'units' ? us.findIndex((u) => u.id === (G.sel as { ids: number[] }).ids[0]) : -1
    A.unit(us[(c + (e.shiftKey ? us.length - 1 : 1)) % us.length].id, t)
  } else {
    const q = k.toLowerCase()
    const units = G.sel?.k === 'units'
    if (q === 'm' && units) A.aim('move', t)
    else if (q === 'f' && units) A.aim('strike', t)
    else if (q === 'h' && units) void order({ do: 'home', units: free() })
    else if (q === 'p' && units) void order({ do: 'ping', unit: free()[0] })
    else if (q === 'c' && G.sel?.k === 'nation' && G.sel.id !== v!.me) A.call(G.sel.id, t)
    else if (q === 'n') {
      const p = v!.prompts[0]
      if (p) A.prompt(p.id, t)
      else {
        const a = v!.alerts.filter((x) => !read.has(x.id)).slice(-1)[0]
        if (a) A.alert(a.id, t)
      }
    } else if (q === 'g') A.me(null, t)
    else if (k === '?') {
      M.from = ''
      M.at = 'help'
      ui5()
    } else if (k === '`' && v!.kind === 'sandbox') A.sandbox(null, t)
  }
})
// a controller: sticks move the globe, A picks what is in the middle, the pad walks the buttons
let pad: boolean[] = []
function pads() {
  const p = navigator.getGamepads?.().find((g) => g?.connected)
  if (!p) return
  const d = (x: number) => (Math.abs(x) < 0.16 ? 0 : x)
  const [x, y, , z] = [0, 1, 2, 3].map((i) => d(p.axes[i] ?? 0))
  if (x || y) {
    cam.stop()
    cam.spin(-x * 15, -y * 15)
  }
  if (z) cam.zoom(Math.exp(z * 0.035), innerWidth / 2, innerHeight / 2)
  const b = p.buttons.map((q) => q.pressed)
  const hit = (i: number) => b[i] && !pad[i]
  const key = (k: string) => map.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true }))
  const f = document.activeElement as HTMLElement
  const inUi = f?.closest('#ui, #tac, #sonar, #rev')
  if (hit(0)) {
    if (inUi) f.click()
    else {
      over.mouse = [innerWidth / 2, innerHeight / 2]
      click(innerWidth / 2, innerHeight / 2, true, false)
    }
  }
  if (hit(1)) {
    if (inUi) map.focus()
    key('Escape')
  }
  if (hit(2)) key('n')
  if (hit(3)) key('g')
  if (hit(9)) key(' ')
  if (hit(4) || hit(5)) key('Tab')
  for (const [i, s] of [
    [12, -1],
    [14, -1],
    [13, 1],
    [15, 1],
  ])
    if (hit(i)) {
      const all = [...document.querySelectorAll<HTMLElement>('button:not([aria-disabled=true]), input')].filter(
        (q) => q.offsetParent && !q.closest('.ev'),
      )
      const n = all.indexOf(f)
      all[(n + s + all.length) % all.length]?.focus()
    }
  pad = b
  padOn = true
}
let padOn = false

// ---- drawing ----
let uiQ = false
function ui5() {
  if (uiQ) return
  uiQ = true
  queueMicrotask(() => {
    uiQ = false
    draw()
  })
}
function draw() {
  paint(E.screen, screen())
  const v = G.v
  const on = playing && v && G.st && G.shown !== 'reveal'
  if (!on) {
    for (const e of [E.top, E.left, E.right, E.orders, E.tl, E.ask, E.call, E.warn]) paint(e, '')
    if (G.shown === 'reveal') rev.hud()
    return
  }
  const L = v.warnings.length > 0
  paint(E.warn, L ? launch() : '')
  const call = !L && !!v.call
  paint(E.call, call ? hotline(v.call!) : '')
  const hide = L || call || G.shown !== 'map'
  paint(E.top, L || call || G.shown !== 'map' ? '' : top())
  paint(E.left, hide ? '' : left(read))
  paint(E.right, hide || (G.plan && G.sel?.k !== 'units') ? '' : right())
  const o = hide ? '' : orders()
  paint(
    E.orders,
    !hide && v.kind === 'sandbox' && !G.plan
      ? html`${o}<button data-act="sandbox" data-arg="null" data-k="sandbox">Sandbox tools</button>`
      : o,
  )
  paint(E.tl, hide ? '' : time())
  const a = G.aim
  paint(
    E.ask,
    hide || !a
      ? ''
      : raw(
          {
            move: 'Point at where to go, or at a contact to follow',
            standing: 'Point at the sky to keep watch over',
            strike: 'Point at a base or a contact',
            nuke: 'Point at a target. This is a nuclear order',
            decoy: 'Point at the sea',
            shadow: 'Point at a contact',
            exercise: 'Point at the country to fly near',
          }[a.k],
        ),
  )
  map.classList.toggle('aim', !!a)
  if (G.shown === 'tactical') tac.hud()
}
let lastUi = 0,
  lastSlow = 0,
  frames = 0,
  slowF = 0,
  lastF = 0
function size() {
  const q = Math.min(devicePixelRatio || 1, quality)
  dpr = Math.max(1, q)
  const w = innerWidth,
    h = innerHeight
  cam.size(w, h)
  gpu.setPixelRatio(q)
  gpu.setSize(w, h, false)
  map.width = Math.round(w * dpr)
  map.height = Math.round(h * dpr)
  over.el = map
}
let quality = 2
function loop(now: number) {
  requestAnimationFrame(loop)
  const dt = now - lastF
  lastF = now
  frames++
  if (document.hidden) return
  // a machine that cannot keep up gets fewer pixels, within about a second
  slowF += dt > 42 ? Math.min(dt, 500) : -Math.min(slowF, 60)
  if (slowF > 1100 && quality > 0.5) {
    slowF = 0
    quality = Math.max(0.5, Math.min(quality, devicePixelRatio || 1) - 0.25)
    size()
  }
  pads()
  const w = innerWidth,
    h = innerHeight
  if (!playing && M.at !== 'pick' && G.set.motion && !pts.size && !cam.flying) cam.s.lo += 0.0011 * Math.min(60, dt)
  if (G.shown === 'reveal') rev.frame(now)
  cam.step(now)
  const u = earth.u
  const t = G.shown === 'reveal' ? rev.at : playing && G.v ? G.v.t : 9 * 3600e3
  const s = sun(t)
  u.sun.value.set(s[0], s[1], s[2])
  u.cam.value.set(...cam.pos)
  const H = cam.s.h
  u.near.value = 1 - smooth(1900, 5600, H)
  u.time.value = G.set.motion ? now / 1000 : 0
  const L = playing && !!G.v?.warnings.length
  u.grim.value += ((L ? 1 : 0) - u.grim.value) * Math.min(1, dt / 260)
  u.lost.value = playing ? (G.v?.midnight ?? 0) / 100 : 0
  earth.level(H, cam.pos)
  if (G.shown === 'tactical' && tac.on) {
    tac.frame(now, w, h)
    gpu.render(tac.scene, tac.cam)
    over.c.setTransform(1, 0, 0, 1, 0, 0)
    over.c.clearRect(0, 0, map.width, map.height)
  } else if (G.shown === 'sonar') son.draw(now, w, h, dpr)
  else {
    gpu.render(earth.scene, cam.cam)
    if (G.shown === 'reveal') {
      rev.draw(over, now, dpr)
      if (frames % 2) rev.film(gl, map)
    } else if (playing) over.draw(now, dpr)
    else if (M.at === 'pick') over.menu(dpr, M.id)
    else {
      over.c.setTransform(1, 0, 0, 1, 0, 0)
      over.c.clearRect(0, 0, map.width, map.height)
    }
    if (box && pts.size) {
      const c = over.c
      const p = [...pts.values()][0]
      c.strokeStyle = C.friend
      c.lineWidth = 1.5
      c.setLineDash([5, 4])
      c.strokeRect(box.x, box.y, p.x - box.x, p.y - box.y)
      c.setLineDash([])
    }
    if (padOn && playing) {
      const c = over.c
      c.strokeStyle = 'rgba(239,233,220,.6)'
      c.beginPath()
      c.arc(w / 2, h / 2, 12, 0, 7)
      c.stroke()
    }
  }
  if (now - lastUi > 200) {
    lastUi = now
    if (playing || G.shown === 'reveal') draw()
  }
  if (now - lastSlow > 1400) {
    lastSlow = now
    if (playing && G.sel?.k === 'nation' && G.shown === 'map') void detail()
    if (M.at === 'sandbox') void traces()
    if (G.plan) void replan()
    if (G.v?.call && OF.to >= 0) void weigh()
  }
}
async function boot() {
  const bar = $('#load .bar')
  const got: Record<string, number> = {}
  const want = 9
  const show = (n: string) => {
    got[n] = 1
    bar.style.setProperty('--f', `${Math.round((Object.keys(got).length / want) * 100)}%`)
  }
  gpu = new THREE.WebGPURenderer({
    canvas: gl,
    antialias: true,
    powerPreference: 'high-performance',
    forceWebGL: new URLSearchParams(location.search).has('webgl'),
  })
  THREE.ColorManagement.enabled = false
  gpu.outputColorSpace = THREE.LinearSRGBColorSpace
  await gpu.init()
  show('gpu')
  size()
  addEventListener('resize', size)
  const base = new URL('.', document.baseURI).href
  const [p] = await Promise.all([
    fetch(base + 'pack.json').then((r) => {
      if (!r.ok) throw new Error(`pack: ${r.status}`)
      return r.text()
    }),
    earth.load(base, (n) => show(n)),
  ])
  packText = p
  M.pack = JSON.parse(p) as PackJ
  show('pack')
  apply()
  fetch(base + 'api/hello')
    .then((r) => (r.ok ? r.json() : null))
    .then((j) => {
      if (j?.brinkline) {
        M.server = true
        ui5()
      }
    })
    .catch(() => {
      /* solo only */
    })
  await look()
  M.id = -1
  M.at = 'title'
  cam.s = { la: 34, lo: 18, h: 15500, hd: 0 }
  tint()
  draw()
  requestAnimationFrame(loop)
  hideLoad()
  const q = new URLSearchParams(location.search).get('code')
  if (q && M.server) {
    M.code = q
    M.at = 'join'
    draw()
  }
}
boot().catch((e) => {
  const l = $('#load')
  l.classList.remove('gone')
  l.querySelector('p')!.textContent = `Brinkline could not start. ${String((e as Error).message ?? e)}`
  console.error(e)
})
Object.assign(window, {
  brinkline: {
    G,
    M,
    P,
    cam,
    A,
    over,
    rev,
    tac,
    order,
    query,
    earth,
    speed: (x: number) => {
      speed = x
      G.link?.speed?.(x)
    },
    get speedNow() {
      return speed
    },
  },
})
void cap
void reach

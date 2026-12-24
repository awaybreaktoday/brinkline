// Everything drawn on top of the globe: who is where, what can be seen, what is in the air.
import { G, C, band, shape, tone, name, uname, stamp } from '../state'
import { add, clamp, cross, dest, dot, km, lerp, mul, norm, slerp, smooth, v as vec, D, R, type V } from '../geo'
import type { Contact, LL, Unit, View } from '../types'
import type { Cam } from './camera'
import type { Earth } from './earth'
import { badge, glyph } from './icons'
export type Hit = { x: number; y: number; r: number; z: number } & (
  | { k: 'unit'; ids: number[] }
  | { k: 'contact'; no: number }
  | { k: 'base'; id: number }
  | { k: 'nation'; id: number }
  | { k: 'city'; id: number }
  | { k: 'other'; o: number; c: string }
)
const F = '"Barlow Condensed", "Arial Narrow", sans-serif',
  M = '"JetBrains Mono", monospace'
export class Overlay {
  c: CanvasRenderingContext2D
  hits: Hit[] = []
  private boxes: number[][] = []
  seen = new Map<number, string>()
  constructor(
    public el: HTMLCanvasElement,
    public cam: Cam,
    public earth: Earth,
  ) {
    this.c = el.getContext('2d')!
  }
  private line(pts: V[], h = 0): boolean {
    const c = this.c
    let on = false,
      any = false
    c.beginPath()
    for (const p of pts) {
      const q = this.cam.at(p, h)
      if (!q || Math.abs(q[0]) > 9000 || Math.abs(q[1]) > 9000) {
        on = false
        continue
      }
      if (on) c.lineTo(q[0], q[1])
      else c.moveTo(q[0], q[1])
      on = any = true
    }
    return any
  }
  arc(a: LL, b: LL, n = 40): V[] {
    const x = vec(a),
      y = vec(b)
    return Array.from({ length: n + 1 }, (_, i) => slerp(x, y, i / n))
  }
  ring(p: LL, r: number, n = 56): V[] {
    const c = vec(p)
    const e = norm(cross([0, 1, 0], c))
    const f = cross(c, e)
    const a = r / R
    return Array.from({ length: n + 1 }, (_, i) => {
      const w = (i / n) * 6.28319
      return add(mul(c, Math.cos(a)), add(mul(e, Math.cos(w)), f, Math.sin(w)), Math.sin(a))
    })
  }
  text(
    s: string,
    x: number,
    y: number,
    size: number,
    col: string,
    o: { w?: number; al?: CanvasTextAlign; mono?: boolean; force?: boolean; pad?: number } = {},
  ): boolean {
    const c = this.c
    const z = size * G.set.text
    c.font = `${o.w ?? 500} ${z}px ${o.mono ? M : F}`
    c.textAlign = o.al ?? 'left'
    c.textBaseline = 'middle'
    const w = c.measureText(s).width
    const l = c.textAlign === 'center' ? x - w / 2 : c.textAlign === 'right' ? x - w : x
    const b = [l - 3, y - z / 2, l + w + 3, y + z / 2]
    if (!o.force && this.boxes.some((q) => q[0] < b[2] && q[2] > b[0] && q[1] < b[3] && q[3] > b[1])) return false
    this.boxes.push(b)
    c.lineJoin = 'round'
    c.lineWidth = 3.2
    c.strokeStyle = 'rgba(3,8,12,.82)'
    c.strokeText(s, x, y)
    c.fillStyle = col
    c.fillText(s, x, y)
    return true
  }
  private mark(x: number, y: number, r: number) {
    this.boxes.push([x - r, y - r, x + r, y + r])
  }
  /** where a unit is now, smoothed between pictures */
  where(u: { id: number; p: LL }, now: number): LL {
    const q = G.prev?.units.find((x) => x.id === u.id)
    if (!q || !G.v || G.v.paused) return u.p
    const f = clamp((now - G.tv) / 210, 0, 1)
    let d = u.p[1] - q.p[1]
    if (d > 180) d -= 360
    if (d < -180) d += 360
    return Math.abs(d) > 8 ? u.p : [lerp(q.p[0], u.p[0], f), q.p[1] + d * f]
  }

  draw(now: number, dpr: number) {
    const c = this.c,
      W = this.cam.w,
      H = this.cam.h
    c.setTransform(dpr, 0, 0, dpr, 0, 0)
    c.clearRect(0, 0, W, H)
    this.hits = []
    this.boxes = []
    const v = G.v
    if (!v || !G.st) return
    if (v.mode === 'launch' && v.warnings.length) return this.launch(v, now)
    const h = this.cam.s.h
    const lv = this.cam.level
    const lens = G.lens
    const ops = h < 6000
    if (ops) this.cover(v, h)
    this.weather(v, now, h)
    if (!lens) this.sonar(v, h)
    if (lens) this.trust(lens)
    else
      for (const [a, b] of G.slow.wars ?? [])
        if (h > 1500 && (a === v.me || b === v.me)) {
          c.strokeStyle = 'rgba(255,74,58,.55)'
          c.lineWidth = 1.4
          c.setLineDash([3, 5])
          if (this.line(this.arc(G.st.names[a].cap, G.st.names[b].cap), 60)) c.stroke()
          c.setLineDash([])
        }
    this.paths(v, now, h)
    if (!lens || ops) {
      this.bases(v, h)
      this.friends(v, h)
      this.contacts(v, now, h)
      this.mine(v, now, h)
    }
    this.salvos(v, now)
    this.pivots(now)
    this.names(v, h, lv === 'orbital')
    if (h < 1400) this.cities(h)
    this.booms(now)
    this.aim(now)
  }

  /** lit water is what somebody friendly can see */
  private cover(v: View, h: number) {
    const c = this.c
    const eyes = new Set([...(G.slow.eyes ?? []), v.me])
    const a = smooth(6000, 4200, h)
    const gone = new Set((G.slow.bases ?? []).filter((b) => b[1] < 40).map((b) => b[0]))
    c.save()
    c.globalAlpha = a
    const all: [LL, number, boolean][] = []
    G.st!.bases.forEach((b, i) => {
      if (b[1] === 'radar' && eyes.has(b[0]) && !gone.has(i)) all.push([b[3], 450, b[0] === v.me])
    })
    for (const u of v.units)
      if (u.at === null && u.st !== 'lost') {
        if (u.c === 'fighter' || u.c === 'bomber') all.push([u.p, 320, true])
        if (u.c === 'ship') all.push([u.p, 160, true])
      }
    const see = all.filter((x) => this.cam.at(vec(x[0])))
    c.beginPath()
    for (const [p, r] of see) {
      let first = true
      for (const q of this.ring(p, r, 40)) {
        const s = this.cam.at(q)
        if (!s) continue
        if (first) {
          c.moveTo(s[0], s[1])
          first = false
        } else c.lineTo(s[0], s[1])
      }
      c.closePath()
    }
    c.fillStyle = 'rgba(96,190,205,.13)'
    c.fill('nonzero')
    for (const [p, r, me] of see) {
      c.lineWidth = 1
      c.strokeStyle = me ? 'rgba(150,205,235,.5)' : 'rgba(150,205,235,.24)'
      if (this.line(this.ring(p, r))) c.stroke()
    }
    c.restore()
  }
  private weather(v: View, now: number, h: number) {
    const c = this.c
    for (const s of v.storms) {
      const p = this.cam.at(vec(s.p))
      if (!p) continue
      c.save()
      c.strokeStyle = 'rgba(200,215,225,.34)'
      c.lineWidth = 1.2
      for (let k = 1; k <= 3; k++) {
        c.setLineDash([14, 9])
        c.lineDashOffset = G.set.motion ? -now / (60 * k) : 0
        if (this.line(this.ring(s.p, (s.km * k) / 3, 44))) c.stroke()
      }
      c.setLineDash([])
      if (h < 9000) this.text('Storm', p[0], p[1], 14, '#c2ced3', { al: 'center' })
      c.restore()
    }
    for (const s of v.plumes) {
      const d = km(s.from, s.p)
      const w = 90 + d * 0.22
      const a = clamp(1 - s.age / (48 * 3600e3), 0.15, 1)
      const pts: V[] = []
      const A = vec(s.from),
        B = vec(s.p)
      const side = norm(cross(A, d > 5 ? B : [0, 1, 0]))
      for (let i = 0; i <= 20; i++) pts.push(norm(add(slerp(A, B, i / 20), side, (20 + (w * i) / 20) / R)))
      for (let i = 20; i >= 0; i--) pts.push(norm(add(slerp(A, B, i / 20), side, -(20 + (w * i) / 20) / R)))
      if (this.line(pts)) {
        c.closePath()
        c.fillStyle = `rgba(255,190,90,${0.24 * a})`
        c.fill()
        c.setLineDash([3, 4])
        c.strokeStyle = `rgba(255,200,110,${0.8 * a})`
        c.lineWidth = 1.2
        c.stroke()
        c.setLineDash([])
      }
      const p = this.cam.at(B)
      if (p && h < 9000) this.text('Fallout', p[0], p[1], 14, C.gold, { al: 'center' })
    }
  }
  private sonar(_: View, h: number) {
    const c = this.c
    if (h > 7000) return
    c.save()
    c.globalAlpha = smooth(7000, 5200, h)
    for (const [n, , a, b] of G.slow.sonar ?? []) {
      c.strokeStyle = C.teal
      c.lineWidth = 2.2
      c.setLineDash([7, 6])
      if (this.line(this.arc(a, b, 16))) c.stroke()
      c.setLineDash([])
      if (h < 3600) {
        const p = this.cam.at(slerp(vec(a), vec(b), 0.5))
        if (p) this.text(n, p[0] + 6, p[1] + 13, 14, C.teal)
      }
    }
    c.restore()
  }
  private trust(l: { id: number; rel: [number, number][] }) {
    const c = this.c
    const st = G.st!
    const from = st.names[l.id].cap
    const rows = l.rel
      .map((r, i) => ({ i, b: r[0], s: r[1], t: st.names[i].tier }))
      .filter((r) => r.i !== l.id && ((r.b !== 2 && (r.t <= 3 || Math.abs(r.s) > 55)) || (r.b === 2 && r.t <= 1)))
      .sort((a, b) => a.t - b.t || Math.abs(b.s) - Math.abs(a.s))
      .slice(0, 44)
    for (const r of rows) {
      const far = km(from, st.names[r.i].cap)
      const n = 30
      const A = vec(from),
        B = vec(st.names[r.i].cap)
      const top = Math.min(500, far * 0.09)
      const pts = Array.from({ length: n + 1 }, (_, i) => ({
        p: slerp(A, B, i / n),
        h: top * 4 * (i / n) * (1 - i / n),
      }))
      c.beginPath()
      let on = false
      for (const q of pts) {
        const s = this.cam.at(q.p, q.h)
        if (!s) {
          on = false
          continue
        }
        if (on) c.lineTo(s[0], s[1])
        else c.moveTo(s[0], s[1])
        on = true
      }
      c.lineWidth = r.b === 4 || r.b === 0 ? 3 : r.b === 2 ? 1 : 1.9
      c.strokeStyle = r.b >= 3 ? C.friend : r.b <= 1 ? C.rival : 'rgba(170,180,181,.6)'
      if (r.b === 2) c.setLineDash([5, 5])
      c.globalAlpha = 0.85
      c.stroke()
      c.globalAlpha = 1
      c.setLineDash([])
    }
  }
  private paths(v: View, _now: number, h: number) {
    const c = this.c
    const sel = new Set(G.sel?.k === 'units' ? G.sel.ids : [])
    const plan = new Set(v.plans.flatMap((p) => p.items.map((i) => i[0])))
    for (const u of v.units) {
      if (!u.path || (u.at !== null && !plan.has(u.id))) continue
      const on = sel.has(u.id)
      if (!on && h > 9000) continue
      const pts = u.path
      const all: V[] = []
      for (let i = 0; i + 1 < pts.length; i++)
        all.push(...this.arc(pts[i], pts[i + 1], clamp(Math.ceil(km(pts[i], pts[i + 1]) / 250), 2, 24)))
      c.strokeStyle = C.friend
      c.globalAlpha = on ? 0.95 : 0.4
      c.lineWidth = on ? 2.2 : 1.3
      c.setLineDash(u.c === 'bomber' || u.c === 'fighter' ? [] : [7, 6])
      if (this.line(all)) c.stroke()
      c.setLineDash([])
      c.globalAlpha = 1
    }
    for (const p of v.plans) {
      const q = this.cam.at(vec(p.to))
      if (q) {
        c.strokeStyle = p.nuke ? C.red : C.ink
        c.lineWidth = 1.8
        for (const r of [6, 15]) {
          c.beginPath()
          c.ellipse(q[0], q[1], r * 1.25, r, 0, 0, 7)
          c.stroke()
        }
        this.text(p.name, q[0], q[1] + 28, 15, C.ink, { al: 'center', w: 600 })
      }
      for (const [id] of p.items) {
        const u = v.units.find((x) => x.id === id)
        if (!u || u.at === null) continue
        c.strokeStyle = 'rgba(90,176,255,.6)'
        c.setLineDash([6, 6])
        c.lineWidth = 1.4
        if (this.line(this.arc(u.p, p.to))) c.stroke()
        c.setLineDash([])
      }
    }
    if (G.sel?.k === 'units' && h < 7000)
      for (const u of v.units)
        if (sel.has(u.id) && reach(u) < 6000 && u.st !== 'lost') {
          c.strokeStyle = 'rgba(239,233,220,.38)'
          c.lineWidth = 1
          c.setLineDash([2, 5])
          if (this.line(this.ring(u.p, reach(u)))) c.stroke()
          c.setLineDash([])
          if (u.c === 'sub' && u.kn) {
            c.strokeStyle = 'rgba(111,224,208,.6)'
            if (this.line(this.ring(u.p, u.kn <= 5 ? 8 : u.kn <= 12 ? 30 : 120))) c.stroke()
          }
        }
  }
  private bases(v: View, h: number) {
    if (h > 4200) return
    const c = this.c
    const hp = new Map(G.slow.bases ?? [])
    const sel = G.sel
    const lease = new Set((G.slow.leases ?? []).filter((l) => l[1] === v.me).map((l) => l[2]))
    const near = h < 2200
    G.st!.bases.forEach((b, i) => {
      const m = b[0] === v.me
      const picked = sel?.k === 'base' && sel.id === i
      if (!m && !near && !lease.has(i) && !picked) return
      const q = this.cam.at(vec(b[3]))
      if (!q || q[0] < -20 || q[1] < -20 || q[0] > this.cam.w + 20 || q[1] > this.cam.h + 20) return
      const x = hp.get(i)
      const col = m ? '#d8e6ee' : tone(band(b[0]))
      const r = m || picked || lease.has(i) ? 7.5 : 5.5
      c.save()
      if (x === -1) c.globalAlpha = 0.45
      c.fillStyle = 'rgba(5,12,18,.8)'
      c.strokeStyle = picked ? C.gold : col
      c.lineWidth = 1.2
      c.beginPath()
      c.rect(q[0] - r, q[1] - r, r * 2, r * 2)
      c.fill()
      c.stroke()
      c.translate(q[0], q[1])
      c.scale(r / 13, r / 13)
      c.fillStyle = col
      c.fill(glyph(b[1]))
      c.restore()
      if (x !== undefined) {
        c.fillStyle = C.red
        c.fillRect(q[0] - r, q[1] + r + 2, r * 2 * clamp(x / 100, 0.08, 1), 2)
      }
      if (x === -1) {
        c.strokeStyle = C.red
        c.beginPath()
        c.moveTo(q[0] - r, q[1] - r)
        c.lineTo(q[0] + r, q[1] + r)
        c.stroke()
      }
      this.hits.push({ x: q[0], y: q[1], r: r + 4, z: 1, k: 'base', id: i })
      this.mark(q[0], q[1], r)
      if ((h < 1700 && (m || h < 900)) || picked || lease.has(i))
        this.text(b[2] + (lease.has(i) ? ' (leased)' : ''), q[0] + r + 5, q[1], 13, m ? '#cfd8da' : '#9aa6aa')
    })
  }
  private friends(v: View, h: number) {
    const c = this.c
    if (h > 7000) return
    for (const o of v.others) {
      const q = this.cam.at(vec(o.p))
      if (!q) continue
      badge(c, q[0], q[1], h < 2500 ? 9 : 6, shape(band(o.o)), h < 2500 ? o.c : null, tone(band(o.o)), {
        faint: 0.75,
        rot: o.c === 'fighter' || o.c === 'bomber' ? 0.7 : undefined,
      })
      this.mark(q[0], q[1], 9)
      this.hits.push({ x: q[0], y: q[1], r: 11, z: 2, k: 'other', o: o.o, c: o.c })
      if (h < 1100) this.text(name(o.o), q[0] + 13, q[1], 13, '#a8c4d8')
    }
  }
  private contacts(v: View, now: number, h: number) {
    const c = this.c
    const far = h > 6500
    const sel = G.sel?.k === 'contact' ? G.sel.no : -1
    for (const x of v.contacts) {
      if (far && x.conf < 45 && x.no !== sel) continue
      const q = this.cam.at(vec(x.p))
      if (!q) continue
      const b = x.o === undefined ? 1 : band(x.o)
      const col = x.o === undefined ? C.rival : tone(b)
      const on = x.no === sel
      const old = clamp((v.t - x.t) / (6 * 3600e3), 0, 1)
      c.save()
      c.globalAlpha = lerp(1, 0.42, old)
      if (h < 7000) {
        if (x.track && x.track.length > 1) {
          c.strokeStyle = col
          c.lineWidth = 1.2
          c.setLineDash([5, 5])
          if (this.line(x.track.map(vec))) c.stroke()
        }
        if (x.err > 12) {
          c.setLineDash([5, 5])
          c.lineWidth = 1.3
          c.strokeStyle = col
          if (this.line(this.ring(x.p, x.err, 40))) {
            c.fillStyle = 'rgba(255,138,61,.12)'
            c.fill()
            c.stroke()
          }
        }
        c.setLineDash([])
      }
      const r = far ? 8 : on ? 13 : 11
      badge(c, q[0], q[1], r, x.conf < 60 ? 'diamond' : shape(b), x.conf < 60 || !x.c ? '?' : x.c, col, {
        on,
        rot: x.hd !== undefined && (x.c === 'fighter' || x.c === 'bomber') ? x.hd * D : undefined,
      })
      if (x.inbound && G.set.motion) {
        c.strokeStyle = C.red
        c.lineWidth = 1.5
        c.beginPath()
        c.arc(q[0], q[1], r + 6 + ((now / 60) % 12), 0, 7)
        c.stroke()
      }
      c.restore()
      this.mark(q[0], q[1], r + 2)
      this.hits.push({ x: q[0], y: q[1], r: r + 5, z: 4, k: 'contact', no: x.no })
      if (h < 3200 || on) {
        this.text(label(x), q[0] + r + 7, q[1] - 6, 15, C.ink, { w: 600 })
        this.text(`${Math.round(x.conf)}%${x.c ? ', ' + word(x.c) : ''}`, q[0] + r + 7, q[1] + 8, 13, '#b9b3a6')
      }
    }
  }
  private mine(v: View, now: number, h: number) {
    const c = this.c
    const sel = new Set(G.sel?.k === 'units' ? G.sel.ids : [])
    const list: { u: Unit; x: number; y: number }[] = []
    for (const u of v.units) {
      if (u.st === 'lost') continue
      if (h > 2600 && u.at !== null && !sel.has(u.id) && u.st !== 'interned' && u.task.startsWith('In ')) continue
      const q = this.cam.at(vec(this.where(u, now)), u.c === 'bomber' || u.c === 'fighter' ? 8 : 0)
      if (q) list.push({ u, x: q[0], y: q[1] })
    }
    list.sort((a, b) => +sel.has(b.u.id) - +sel.has(a.u.id))
    const gap = h > 6000 ? 34 : 26
    const used = new Set<number>()
    const rot = (u: Unit) =>
      u.hd !== undefined && u.at === null && (u.c === 'fighter' || u.c === 'bomber') ? u.hd * D : undefined
    for (const a of list) {
      if (used.has(a.u.id)) continue
      const g = list.filter((b) => !used.has(b.u.id) && Math.hypot(b.x - a.x, b.y - a.y) < gap)
      g.forEach((b) => used.add(b.u.id))
      const on = g.some((b) => sel.has(b.u.id))
      const u = a.u
      const home = u.at !== null
      const held = g.every((b) => b.u.st === 'interned')
      const col = held ? C.gold : C.friend
      let { x, y } = a
      if (home && h < 2600) y -= 17
      const r = home ? 10.5 : 12.5
      badge(c, x, y, r, 'circle', u.c, col, { on, rot: rot(u), faint: u.st === 'spent' ? 0.5 : 1 })
      this.mark(x, y, r + 2)
      this.hits.push({ x, y, r: r + 5, z: 5, k: 'unit', ids: g.map((b) => b.u.id) })
      if (g.length > 1) {
        c.font = `600 12px ${M}`
        const s = String(g.length)
        const w = c.measureText(s).width + 7
        c.fillStyle = col
        c.fillRect(x + r - 5, y - r - 4, w, 14)
        c.fillStyle = '#05121d'
        c.textAlign = 'center'
        c.textBaseline = 'middle'
        c.fillText(s, x + r - 5 + w / 2, y - r + 3.5)
      }
      if ((h < 2600 && !home) || on || held) {
        this.text(g.length > 1 ? `${g.length} units` : uname(u), x + r + 7, y - 6, 15, C.ink, { w: 600, force: on })
        this.text(
          g.length > 1
            ? g
                .slice(0, 3)
                .map((b) => uname(b.u))
                .join(', ')
            : u.task,
          x + r + 7,
          y + 8,
          13,
          held ? C.gold : '#a9bccb',
          { force: on },
        )
      }
    }
  }
  private salvos(v: View, now: number) {
    const c = this.c
    for (const s of v.salvos) {
      const hot = s.k === 'nuke'
      const col = s.mine ? C.friend : s.v === v.me ? C.red : hot ? '#ffd2c9' : C.rival
      const A = vec(s.from),
        B = vec(s.to)
      const n = 60
      const pt = (f: number) => this.cam.at(slerp(A, B, f), Math.max(1, s.ap * 4 * f * (1 - f)))
      c.lineWidth = hot ? 2.8 : 1.8
      c.strokeStyle = col
      c.beginPath()
      let on = false
      for (let i = 0; i <= n * s.f; i++) {
        const q = pt(i / n)
        if (!q) {
          on = false
          continue
        }
        if (on) c.lineTo(q[0], q[1])
        else c.moveTo(q[0], q[1])
        on = true
      }
      c.stroke()
      c.globalAlpha = 0.5
      c.setLineDash([5, 6])
      c.beginPath()
      on = false
      for (let i = Math.floor(n * s.f); i <= n; i++) {
        const q = pt(i / n)
        if (!q) {
          on = false
          continue
        }
        if (on) c.lineTo(q[0], q[1])
        else c.moveTo(q[0], q[1])
        on = true
      }
      c.stroke()
      c.setLineDash([])
      c.globalAlpha = 1
      const q = pt(s.f)
      if (q) {
        c.fillStyle = '#fff'
        c.beginPath()
        c.arc(q[0], q[1], hot ? 4.5 : 3, 0, 7)
        c.fill()
        c.strokeStyle = col
        c.lineWidth = 1.6
        c.beginPath()
        c.arc(q[0], q[1], 9 + (G.set.motion ? Math.sin(now / 160) * 2 : 0), 0, 7)
        c.stroke()
        this.text(
          `${s.n > 1 ? s.n + ' ' : ''}${hot ? 'nuclear' : s.k === 'cruise' ? 'cruise' : 'missiles'}, ${Math.max(0, Math.round(s.left / 60000))} min`,
          q[0] + 14,
          q[1],
          14,
          col,
          { w: 600 },
        )
      }
    }
  }
  private pivots(now: number) {
    const c = this.c
    ;(G.slow.nations ?? []).forEach((n, i) => {
      if (!n[2]) return
      const q = this.cam.at(vec(G.st!.names[i].label))
      if (!q) return
      const r = n[2] === 2 ? 26 : 20
      c.save()
      c.strokeStyle = n[2] === 2 ? C.gold : 'rgba(255,207,110,.75)'
      c.lineWidth = n[2] === 2 ? 2.2 : 1.5
      c.setLineDash([4, 5])
      c.lineDashOffset = G.set.motion ? -now / 70 : 0
      c.beginPath()
      c.arc(q[0], q[1], r, 0, 7)
      c.stroke()
      if (n[2] === 2) {
        c.beginPath()
        c.arc(q[0], q[1], r + 7, 0, 7)
        c.globalAlpha = 0.5
        c.stroke()
      }
      c.restore()
    })
  }
  private names(v: View, h: number, orbit: boolean) {
    const st = G.st!
    const lens = G.lens
    const sel = lens?.id ?? (G.sel?.k === 'nation' ? G.sel.id : -1)
    const about = new Set((G.slow.agendas ?? []).flatMap((a) => a.about))
    const max = h > 11000 ? 2 : h > 7000 ? 3 : h > 3200 ? 4 : 5
    const L = st.names
      .map((n, i) => ({
        n,
        i,
        p:
          (i === sel ? 9 : 0) +
          (i === v.me ? 6 : 0) +
          (about.has(i) ? 3 : 0) +
          (G.slow.nations?.[i]?.[2] ? 5 : 0) +
          (5 - n.tier),
      }))
      .filter((x) => x.n.tier <= max || x.p >= 4)
      .sort((a, b) => b.p - a.p)
    for (const { n, i } of L) {
      const V = vec(n.label)
      if (dot(V, norm(this.cam.pos)) < (orbit ? 0.38 : 0.2) && h > 4000) continue
      const q = this.cam.at(V)
      if (!q || q[0] < 0 || q[0] > this.cam.w || q[1] < 46 || q[1] > this.cam.h) continue
      const b = lens ? (i === lens.id ? 5 : lens.rel[i][0]) : band(i)
      const pv = G.slow.nations?.[i]?.[2]
      const key = i === sel || i === v.me
      const size = clamp((key ? 20 : 19 - n.tier * 1.4) * (h < 2500 ? 1.06 : 1), 13, 24)
      const col = pv ? C.gold : key ? '#fff' : b >= 3 || b <= 1 ? (orbit || lens ? C.ink : '#d5dcdc') : '#97a3a6'
      const y = pv ? q[1] - 33 : q[1]
      if (this.text(n.name, q[0], y, size, col, { al: 'center', w: key ? 600 : 500 })) {
        this.hits.push({ x: q[0], y, r: 15, z: 0, k: 'nation', id: i })
        const s = G.slow.nations?.[i]?.[3]
        if (s && s >= 3 && h > 1500)
          this.text(st.steps[s], q[0], y + size * 0.85, 12.5, s >= 5 ? C.red : C.rival, { al: 'center' })
      }
    }
  }
  private cities(h: number) {
    const P = this.earth.places
    const min = h > 900 ? 1.5e6 : h > 500 ? 5e5 : h > 250 ? 1.2e5 : 3e4
    const c = this.c
    let n = 0
    const mid: LL = [this.cam.s.la, this.cam.s.lo]
    const R1 = h * 1.6 + 120
    for (let i = 0; i < P.n && n < 60; i++) {
      if (P.pop[i] < min) continue
      const la = P.ll[i * 2 + 1],
        lo = P.ll[i * 2]
      if (Math.abs(la - mid[0]) * 111 > R1) continue
      const q = this.cam.at(vec([la, lo]))
      if (!q || q[0] < 0 || q[1] < 50 || q[0] > this.cam.w || q[1] > this.cam.h) continue
      n++
      c.fillStyle = 'rgba(255,210,140,.9)'
      c.beginPath()
      c.arc(q[0], q[1], 1.8, 0, 7)
      c.fill()
    }
    G.st!.cities.forEach((x, i) => {
      const q = this.cam.at(vec(x[2]))
      if (!q || q[0] < 0 || q[1] < 50 || q[0] > this.cam.w || q[1] > this.cam.h) return
      const dead = (G.slow.dead ?? []).includes(i)
      c.strokeStyle = dead ? C.red : 'rgba(255,220,160,.9)'
      c.lineWidth = 1.2
      c.beginPath()
      c.arc(q[0], q[1], 4, 0, 7)
      c.stroke()
      this.text(x[1], q[0] + 8, q[1], 13, dead ? C.red : '#e2d3b0')
      this.hits.push({ x: q[0], y: q[1], r: 9, z: 1.5, k: 'city', id: i })
    })
  }
  /** each detonation: a point of light, a ring, and then the dark */
  booms(now: number) {
    const c = this.c
    G.boom = G.boom.filter((b) => now - b.t < 9000)
    for (const b of G.boom) {
      const q = this.cam.at(vec(b.p))
      if (!q) continue
      // a frame's clock can be a little behind the message that set this off
      const t = Math.max(0, now - b.t) / 1000
      const s = b.big ? 1 : 0.22
      const a = Math.exp(-t * (b.big ? 0.42 : 1.6))
      const r = (30 + 190 * (1 - Math.exp(-t * 2))) * s
      const g = c.createRadialGradient(q[0], q[1], 0, q[0], q[1], r)
      const k = G.set.flash ? 1 : 0.45
      g.addColorStop(0, `rgba(255,250,235,${a * k})`)
      g.addColorStop(0.25, `rgba(255,205,130,${a * 0.8 * k})`)
      g.addColorStop(1, 'rgba(255,110,40,0)')
      c.fillStyle = g
      c.beginPath()
      c.arc(q[0], q[1], r, 0, 7)
      c.fill()
      if (b.big) {
        c.strokeStyle = `rgba(255,225,180,${a * 0.7})`
        c.lineWidth = 1.5
        c.beginPath()
        c.arc(q[0], q[1], t * 46, 0, 7)
        c.stroke()
      }
    }
  }
  mouse: [number, number] | null = null
  private aim(now: number) {
    const a = G.aim
    if (!a || !this.mouse) return
    const c = this.c
    const [x, y] = this.mouse
    const g = this.cam.pick(x, y)
    const hot = a.k === 'strike' || a.k === 'nuke'
    c.strokeStyle = hot ? C.red : C.ink
    c.lineWidth = 1.6
    c.beginPath()
    c.arc(x, y, 13, 0, 7)
    c.stroke()
    for (let i = 0; i < 4; i++) {
      const w = (i * Math.PI) / 2
      c.beginPath()
      c.moveTo(x + Math.cos(w) * 9, y + Math.sin(w) * 9)
      c.lineTo(x + Math.cos(w) * 19, y + Math.sin(w) * 19)
      c.stroke()
    }
    if (g)
      for (const id of a.units) {
        const u = G.v!.units.find((q) => q.id === id)
        if (!u) continue
        c.setLineDash([5, 6])
        c.strokeStyle = hot ? 'rgba(255,74,58,.6)' : 'rgba(239,233,220,.55)'
        if (this.line(this.arc(this.where(u, now), g))) c.stroke()
        c.setLineDash([])
      }
  }

  /** choosing a country: names, the one you are looking at, and where its ships live */
  menu(dpr: number, id: number) {
    const c = this.c
    c.setTransform(dpr, 0, 0, dpr, 0, 0)
    c.clearRect(0, 0, this.cam.w, this.cam.h)
    this.hits = []
    this.boxes = []
    const st = G.st
    if (!st) return
    const h = this.cam.s.h
    const max = h > 11000 ? 2 : h > 6500 ? 3 : h > 3000 ? 4 : 5
    if (id >= 0) {
      const ports = st.bases.filter((b) => b[1] === 'port' && b[0] === id)
      const n = G.v?.units.length ? null : null
      void n
      const cap = st.names[id].cap
      if (!ports.length && G.navy) {
        const q = this.cam.at(vec(G.navy.p))
        c.strokeStyle = C.gold
        c.lineWidth = 2.6
        if (this.line(this.arc(cap, G.navy.p))) c.stroke()
        if (q) {
          badge(c, q[0], q[1], 14, 'circle', 'ship', C.gold)
          this.mark(q[0], q[1], 16)
          this.text('Your navy', q[0] + 22, q[1] - 7, 16, '#fff', { w: 600 })
          this.text(`${G.navy.name}, leased`, q[0] + 22, q[1] + 9, 14, '#b8c2c4')
        }
      }
    }
    const L = st.names
      .map((n, i) => ({ n, i, p: (i === id ? 9 : 0) + 5 - n.tier }))
      .filter((x) => x.n.tier <= max || x.i === id)
      .sort((a, b) => b.p - a.p)
    for (const { n, i } of L) {
      const V = vec(n.label)
      if (dot(V, norm(this.cam.pos)) < 0.3 && h > 4000) continue
      const q = this.cam.at(V)
      if (!q) continue
      const b = G.lens?.rel[i]?.[0] ?? 2
      if (
        this.text(n.name, q[0], q[1], i === id ? 23 : 18 - n.tier, i === id ? '#fff' : b === 2 ? '#a3aeb0' : C.ink, {
          al: 'center',
          w: i === id ? 600 : 500,
        })
      )
        this.hits.push({ x: q[0], y: q[1], r: 16, z: 0, k: 'nation', id: i })
    }
  }
  /** a launch: the arc, where it came from, where it may fall. Nothing else. */
  private launch(v: View, now: number) {
    const c = this.c
    for (const s of v.salvos)
      if (s.mine && s.k === 'nuke') {
        c.strokeStyle = C.friend
        c.lineWidth = 2
        if (this.line(this.arc(s.from, s.to))) c.stroke()
      }
    for (const w of v.warnings) {
      const A = vec(w.from),
        B = vec(w.to)
      const n = 80
      const pt = (f: number) => this.cam.at(slerp(A, B, f), w.ap * 4 * f * (1 - f))
      const run = (a: number, b: number) => {
        c.beginPath()
        let on = false
        for (let i = Math.floor(a * n); i <= Math.ceil(b * n); i++) {
          const q = pt(clamp(i / n, a, b))
          if (!q) {
            on = false
            continue
          }
          if (on) c.lineTo(q[0], q[1])
          else c.moveTo(q[0], q[1])
          on = true
        }
        c.stroke()
      }
      if (this.line(this.ring(w.to, w.radius))) {
        c.fillStyle = 'rgba(255,60,50,.26)'
        c.fill()
        c.strokeStyle = C.red
        c.lineWidth = 2.2
        c.stroke()
      }
      if (this.line(this.ring(w.to, w.radius * 0.45))) {
        c.setLineDash([6, 6])
        c.lineWidth = 1.2
        c.stroke()
        c.setLineDash([])
      }
      c.setLineDash([5, 5])
      c.lineWidth = 1.3
      if (this.line(this.ring(w.from, 260))) c.stroke()
      c.setLineDash([])
      c.strokeStyle = '#ff6b5c'
      c.lineWidth = 5
      c.lineCap = 'round'
      run(0, w.f)
      c.lineCap = 'butt'
      c.strokeStyle = 'rgba(239,233,220,.75)'
      c.lineWidth = 1.8
      c.setLineDash([9, 9])
      run(w.f, 1)
      c.setLineDash([])
      const q = pt(w.f)
      if (q) {
        c.strokeStyle = C.red
        c.lineWidth = 2
        c.beginPath()
        c.arc(q[0], q[1], 12, 0, 7)
        c.stroke()
        for (let i = 0; i < 4; i++) {
          const a = (i * Math.PI) / 2
          c.beginPath()
          c.moveTo(q[0] + Math.cos(a) * 12, q[1] + Math.sin(a) * 12)
          c.lineTo(q[0] + Math.cos(a) * 19, q[1] + Math.sin(a) * 19)
          c.stroke()
        }
        c.fillStyle = '#fff'
        c.beginPath()
        c.arc(q[0], q[1], 5.5, 0, 7)
        c.fill()
      }
      const o = this.cam.at(A)
      if (o) this.text(w.origin || 'Origin unknown', o[0], o[1] + 22, 15, C.ink, { al: 'center' })
    }
    this.booms(now)
  }
  /** what is under the cursor */
  hit(x: number, y: number, slack = 0): Hit | null {
    let best: Hit | null = null,
      d0 = 1e9
    for (const h of this.hits) {
      const d = Math.hypot(h.x - x, h.y - y)
      if (d > h.r + slack) continue
      const s = d - h.z * 14
      if (s < d0) {
        d0 = s
        best = h
      }
    }
    return best
  }
  tip(h: Hit): [string, string?] {
    const v = G.v!
    if (h.k === 'unit') {
      const u = v.units.find((x) => x.id === h.ids[0])
      return u
        ? h.ids.length > 1
          ? [`${h.ids.length} of your units`, 'Click to select them all']
          : [uname(u), u.task]
        : ['Unit']
    }
    if (h.k === 'contact') {
      const x = v.contacts.find((q) => q.no === h.no)
      return x ? [label(x), `${Math.round(x.conf)}% sure, last seen ${stamp(x.t)}`] : ['Contact']
    }
    if (h.k === 'base') {
      const b = G.st!.bases[h.id]
      return [b[2], `${{ port: 'Port', air: 'Airfield', radar: 'Radar', silo: 'Missile site' }[b[1]]}, ${name(b[0])}`]
    }
    if (h.k === 'city') return [G.st!.cities[h.id][1], name(G.st!.cities[h.id][0])]
    if (h.k === 'other') return [`${name(h.o)}: ${word(h.c)}`, 'They share their picture with you']
    return [name(h.id)]
  }
}
export const word = (c: string) =>
  ({ missile: 'missile battery', ship: 'ship group', sub: 'submarine', fighter: 'fighters', bomber: 'bombers' })[c] ?? c
export const label = (x: Contact) =>
  x.name ??
  (x.o !== undefined ? `${name(x.o)}, ${x.c ? word(x.c) : 'unknown'}` : `Contact ${String(x.no).padStart(2, '0')}`)
/** how far its weapons go, in km */
export const reach = (u: Unit) => u.reach ?? { missile: 2000, ship: 1500, sub: 1500, fighter: 1200, bomber: 10000 }[u.c]
export { dest }

// What really happened: ninety seconds, nothing hidden, every agenda on the table.
import { G, C, day, name, stamp } from '../state'
import { smooth, v as vec, type V } from '../geo'
import type { LL, RevealQ } from '../types'
import type { Overlay } from '../globe/overlay'
import { badge } from '../globe/icons'
import type { Cam } from '../globe/camera'
import { act, btn, esc, html, paint, raw, type Raw } from './dom'
type Ev = RevealQ['hist'][number]
const WORTH: Record<string, number> = {
  detonation: 100,
  false_flag: 96,
  fireback: 95,
  exposed: 90,
  caught: 84,
  false_alarm: 82,
  pivot: 78,
  flip: 78,
  exile: 76,
  war: 62,
  cable: 60,
  decoy: 58,
  intern: 55,
  collapse: 50,
  truce: 44,
  leak: 44,
  spy: 40,
  treaty: 34,
  strike: 30,
  sunk: 24,
}
const SHORT: Record<string, string> = {
  detonation: 'Detonation',
  false_flag: 'False flag',
  fireback: 'Fired back',
  false_alarm: 'False alarm',
  pivot: 'turns',
  war: 'War',
  cable: 'Cable cut',
  exile: 'Exile',
  truce: 'Ceasefire',
  intern: 'Interned',
  decoy: 'Decoy',
  exposed: 'A lie exposed',
}
export class Reveal {
  r: RevealQ | null = null
  at = 0
  playing = true
  private key: Ev[] = []
  private last = 0
  private cur = -1
  private agenda = 0
  private agendaT = 0
  el = document.createElement('div')
  private rec: MediaRecorder | null = null
  private chunks: Blob[] = []
  private cv: HTMLCanvasElement | null = null
  clip: Blob | null = null
  private path = ''
  private labels: { x: number; y: number; s: string }[] = []
  onevent: (e: Ev) => void = () => {}
  constructor(private cam: Cam) {
    this.el.id = 'rev'
    this.el.className = 'full'
  }
  open(r: RevealQ, audio: MediaStream | null) {
    this.r = r
    this.at = 0
    this.cur = -1
    this.playing = true
    this.last = performance.now()
    document.body.append(this.el)
    const hs = new Set(r.humans)
    const big = (n: number) => n !== 255 && G.st!.names[n]?.tier <= 2
    const score = (e: Ev) =>
      (WORTH[e.kind] ?? 8) + (e.hidden ? 34 : 0) + (hs.has(e.by) || hs.has(e.about) ? 40 : 0) + (big(e.by) ? 8 : 0)
    const pool = r.hist.filter((e) => e.loc && (WORTH[e.kind] || e.hidden)).sort((a, b) => score(b) - score(a))
    const gap = r.end / 26
    for (const e of pool) {
      if (this.key.length >= 15) break
      if (this.key.every((k) => Math.abs(k.t - e.t) > gap)) this.key.push(e)
    }
    this.key.sort((a, b) => a.t - b.t)
    const max = Math.max(60, ...r.tension.map((t) => t[1]))
    const pts = r.tension.map(([t, v]) => [(t / r.end) * 1000, 100 - (v / max) * 88] as const)
    this.path = pts.map((p, i) => `${i ? 'L' : 'M'}${p[0].toFixed(1)} ${p[1].toFixed(1)}`).join('')
    const lab: { x: number; y: number; s: string }[] = []
    for (const e of [...this.key].sort((a, b) => score(b) - score(a))) {
      const x = (e.t / r.end) * 1000
      if (lab.length < 4 && lab.every((l) => Math.abs(l.x - x) > 210) && x > 40 && x < 940) {
        const p = pts.reduce((a, b) => (Math.abs(b[0] - x) < Math.abs(a[0] - x) ? b : a), pts[0] ?? [0, 90])
        lab.push({
          x,
          y: p[1],
          s: e.kind === 'pivot' ? `${name(e.by)} turns` : (SHORT[e.kind] ?? e.kind.replace(/_/g, ' ')),
        })
      }
    }
    this.labels = lab
    this.record(audio)
  }
  close() {
    this.stopRec()
    this.r = null
    this.key = []
    this.el.remove()
  }
  private record(audio: MediaStream | null) {
    try {
      this.clip = null
      this.chunks = []
      this.cv = document.createElement('canvas')
      this.cv.width = 1280
      this.cv.height = 720
      const s = this.cv.captureStream(24)
      for (const t of audio?.getAudioTracks() ?? []) s.addTrack(t)
      const type = ['video/mp4;codecs=avc1', 'video/webm;codecs=vp9,opus', 'video/webm'].find((t) =>
        MediaRecorder.isTypeSupported(t),
      )
      this.rec = new MediaRecorder(s, { mimeType: type, videoBitsPerSecond: 3_500_000 })
      this.rec.ondataavailable = (e) => {
        if (e.data.size) this.chunks.push(e.data)
      }
      this.rec.onstop = () => {
        this.clip = new Blob(this.chunks, { type: this.rec?.mimeType || 'video/webm' })
      }
      this.rec.start(1000)
    } catch {
      this.rec = null
      this.cv = null
    }
  }
  private stopRec() {
    if (this.rec && this.rec.state !== 'inactive') this.rec.stop()
    this.cv = null
  }
  /** the clip so far, or the whole thing when it has finished */
  async save(): Promise<Blob | null> {
    if (this.rec && this.rec.state !== 'inactive') {
      this.rec.requestData()
      await new Promise((r) => setTimeout(r, 160))
      return new Blob(this.chunks, { type: this.rec.mimeType })
    }
    return this.clip
  }
  seek(f: number) {
    if (!this.r) return
    this.at = Math.max(0, Math.min(1, f)) * this.r.end
    this.cur = this.key.findIndex((k) => k.t > this.at) - 1
    if (this.cur < -1) this.cur = this.key.length - 1
    const e = this.key[this.cur]
    if (e?.loc) this.cam.fly({ la: e.loc[0], lo: e.loc[1], h: 3400 }, 700, false)
  }
  frame(now: number) {
    const r = this.r
    if (!r) return
    const dt = Math.min(100, now - this.last)
    this.last = now
    if (this.playing) {
      const near = this.key.some((k) => k.t > this.at - r.end * 0.004 && k.t < this.at + r.end * 0.018)
      this.at = Math.min(r.end, this.at + (dt / 90000) * r.end * (near ? 0.62 : 1.32))
      if (this.at >= r.end) {
        this.playing = false
        this.stopRec()
        this.cam.fly({ h: 13000 }, 1500, false)
      }
    }
    const n = this.key[this.cur + 1]
    if (n && this.at >= n.t - r.end * 0.012) {
      this.cur++
      this.cam.fly({ la: n.loc![0], lo: n.loc![1], h: 3400 }, 1100, false)
      this.onevent(n)
      const i = this.who().indexOf(n.by)
      if (i >= 0) {
        this.agenda = i
        this.agendaT = now
      }
    }
    if (now - this.agendaT > 6500) {
      this.agenda = (this.agenda + 1) % Math.max(1, this.who().length)
      this.agendaT = now
    }
  }
  /** people first, then the powers. Two hundred small states would drown the story */
  private who() {
    const h = this.r?.humans ?? []
    const n = G.st!.names
    return Object.keys(this.r?.agendas ?? {})
      .map(Number)
      .filter((i) => h.includes(i) || n[i].tier <= 2)
      .sort((a, b) => +h.includes(b) - +h.includes(a) || n[a].tier - n[b].tier)
  }
  hud() {
    const r = this.r
    if (!r) return
    const w = this.who()
    const i = w[this.agenda % w.length]
    const ag = i !== undefined ? r.agendas[i] : null
    const f = this.at / r.end
    const me = G.v!.me
    const table = r.result.filter((x) => x[0] === me || r.humans.includes(x[0]) || G.st!.names[x[0]].tier <= 2)
    const pos = table.findIndex((x) => x[0] === me)
    const rows = table.slice(0, 4).map((x, k) => [k + 1, x] as const)
    if (pos > 3) rows.push([pos + 1, table[pos]])
    const mine = table[pos]?.[1] ?? []
    const sum = (a: number[]) => a.reduce((x, y) => x + y, 0)
    const e = this.key[this.cur]
    const cr = G.slow.crisis
    const pick = ag ? ag[Math.floor(performance.now() / 6500) % ag.length] : null
    const body: Raw = html`<div class="h"><h1>What really happened</h1><div class="dim" style="font-size:1.15rem">${r.midnight >= 100 ? 'Midnight. Nobody won' : 'Nothing is hidden now'}</div>${e && this.at - e.t < r.end * 0.05 ? html`<p style="max-width:24em;margin-top:.8em;font-size:1.1rem"><b class="${e.hidden ? 'gold' : ''}">${stamp(e.t)}</b><br>${e.text}</p>` : ''}</div>
    <div class="side">${pick && !cr ? html`<div class="agenda"><div style="opacity:.7">${name(i)}'s secret agenda</div><h2>${pick.text}</h2><div>${pick.ok ? 'Done.' : 'Failed.'} ${pick.line}</div></div>` : ''}<div class="final">${cr ? html`<h2 style="font-size:1.2rem">${cr.won ? 'It held' : 'It did not hold'}</h2><p>${cr.win_text}</p>` : html`<h2 style="font-size:1.2rem">Final standing</h2><p class="dim">Players and powers. Each is judged against where it started</p><div class="rows">${rows.map(([k, x]) => html`<div class="${x[0] === me ? 'gold' : ''}"><span><span class="dim">${k}</span> ${name(x[0])}</span><span class="mono">${sum(x[1])}</span></div>`)}</div>${mine.length ? html`<p class="dim" style="margin-top:.6em">You: agendas ${mine[0]}, survival ${mine[1]}, friends ${mine[2]}, restraint ${mine[3]}</p>` : ''}`}${
      r.fallen.length
        ? html`<p class="dim">${r.fallen.length} ${r.fallen.length === 1 ? 'city' : 'cities'} dark: ${r.fallen
            .slice(0, 5)
            .map((c) => c[0])
            .join(', ')}</p>`
        : ''
    }<div class="btns">${btn('Save clip', 'clip', null, { cls: 'main' })}${btn('Play again', 'again')}${btn('Done', 'quit')}</div></div></div>
    <div class="curve"><header><b>Tension</b><span class="dim">Replaying day ${Math.min(day(r.end), day(this.at))} of ${day(r.end)}</span>${btn(this.playing ? 'Pause' : this.at >= r.end ? 'Again' : 'Play', 'revplay', null, { cls: 'quiet' })}</header>${raw(`<svg viewBox="0 0 1000 128" preserveAspectRatio="none" data-act="revseek" role="slider" aria-label="Replay position" aria-valuenow="${Math.round(f * 100)}" tabindex="0"><path d="${this.path}L1000 100L0 100Z" fill="#ff8a3d" opacity=".2"/><path d="${this.path}" fill="none" stroke="#ff8a3d" stroke-width="2.500" vector-effect="non-scaling-stroke"/><path d="M0 100H1000" stroke="rgba(239,233,220,.3)" vector-effect="non-scaling-stroke"/><path d="M${f * 1000} 0V100" stroke="#fff" stroke-width="3" vector-effect="non-scaling-stroke"/></svg><div style="position:relative;height:0">${this.labels.map((l) => `<span style="position:absolute;left:${l.x / 10}%;bottom:${20 + (128 - Math.max(16, l.y)) * 0.0078 * 118}px;transform:translateX(-50%);white-space:nowrap;font-weight:600;text-shadow:0 1px 4px #000">${esc(l.s)}</span>`).join('')}</div>`)}<div style="display:flex;justify-content:space-between" class="dim">${Array.from({ length: 7 }, (_, k) => html`<span>${r.end < 5 * 86400000 ? `${Math.round((k * r.end) / 3600000 / 6)} h` : `Day ${Math.round((k * r.end) / 86400000 / 7)}`}</span>`)}</div></div>`
    paint(this.el, body)
  }
  /** tracks and events, drawn over the globe */
  draw(o: Overlay, now: number, dpr: number) {
    const r = this.r
    if (!r) return
    const c = o.c
    const cam = o.cam
    c.setTransform(dpr, 0, 0, dpr, 0, 0)
    c.clearRect(0, 0, cam.w, cam.h)
    o.hits = []
    const t = this.at / 1000
    const hs = new Set(r.humans)
    const e = this.key[this.cur]
    const star = new Set(this.key.filter((k) => k.hidden && Math.abs(k.t - this.at) < 40 * 3600e3).map((k) => k.by))
    for (const k of r.tracks) {
      let i = k.pts.length - 1
      if (!k.pts.length || k.pts[0][0] > t) continue
      let lo = 0,
        hi = i
      while (lo < hi) {
        const m = (lo + hi + 1) >> 1
        if (k.pts[m][0] <= t) lo = m
        else hi = m - 1
      }
      i = lo
      const p = k.pts[i],
        q = k.pts[i + 1]
      if (!q && t - p[0] > 6 * 3600) continue
      const f = q ? Math.min(1, (t - p[0]) / Math.max(1, q[0] - p[0])) : 0
      const at: LL =
        q && Math.abs(q[2] - p[2]) < 90 ? [p[1] + (q[1] - p[1]) * f, p[2] + (q[2] - p[2]) * f] : [p[1], p[2]]
      const s = cam.at(vec(at))
      if (!s) continue
      const key = hs.has(k.o) || star.has(k.o)
      const col = star.has(k.o)
        ? C.gold
        : hs.has(k.o)
          ? C.friend
          : (G.slow.nations?.[k.o]?.[0] ?? 2) <= 1
            ? C.rival
            : '#9fb1ba'
      if (key) {
        const tail: V[] = []
        for (let j = i; j >= 0 && t - k.pts[j][0] < 40 * 3600; j--) tail.unshift(vec([k.pts[j][1], k.pts[j][2]]))
        tail.push(vec(at))
        c.strokeStyle = col
        c.lineWidth = star.has(k.o) ? 2.6 : 1.5
        c.beginPath()
        let on = false
        for (const x of tail) {
          const y = cam.at(x)
          if (!y) {
            on = false
            continue
          }
          if (on) c.lineTo(y[0], y[1])
          else c.moveTo(y[0], y[1])
          on = true
        }
        c.stroke()
        badge(c, s[0], s[1], 9, 'circle', k.c, col)
      } else {
        c.fillStyle = col
        c.globalAlpha = 0.6
        c.beginPath()
        c.arc(s[0], s[1], 2.1, 0, 7)
        c.fill()
        c.globalAlpha = 1
      }
    }
    for (const h of r.hist) {
      const age = (this.at - h.t) / r.end
      if (!h.loc || age < 0 || age > 0.05) continue
      const s = cam.at(vec(h.loc))
      if (!s) continue
      const big = h === e
      c.globalAlpha = 1 - age / 0.05
      c.strokeStyle = h.kind === 'detonation' ? '#fff' : h.hidden ? C.gold : C.ink
      c.lineWidth = big ? 2.2 : 1
      c.beginPath()
      c.arc(s[0], s[1], (big ? 14 : 5) + smooth(0, 0.05, age) * (big ? 26 : 10), 0, 7)
      c.stroke()
      c.globalAlpha = 1
    }
    o.booms(now)
    if (e?.loc && this.at - e.t < r.end * 0.05) {
      const s = cam.at(vec(e.loc))
      if (s)
        o.text(e.hidden ? 'Hidden until now' : stamp(e.t), s[0], s[1] - 26, 16, e.hidden ? C.gold : C.ink, {
          al: 'center',
          w: 600,
          force: true,
        })
    }
  }
  /** one frame of the clip: the globe, the drawing and a caption */
  film(gl: HTMLCanvasElement, map: HTMLCanvasElement) {
    const v = this.cv
    if (!v || !this.r || !this.playing) return
    const c = v.getContext('2d')!
    c.fillStyle = '#04070b'
    c.fillRect(0, 0, 1280, 720)
    const k = Math.max(1280 / gl.width, 720 / gl.height)
    const w = gl.width * k,
      h = gl.height * k
    for (const x of [gl, map]) c.drawImage(x, (1280 - w) / 2, (720 - h) / 2, w, h)
    c.fillStyle = C.ink
    c.font = '600 40px "Barlow Condensed", sans-serif'
    c.textBaseline = 'top'
    c.textAlign = 'left'
    c.fillText('What really happened', 34, 26)
    const e = this.key[this.cur]
    c.font = '500 25px "Barlow Condensed", sans-serif'
    c.fillStyle = '#c9cfcb'
    c.fillText(`${name(this.r.humans[0])}, day ${day(this.at)}`, 34, 74)
    if (e && this.at - e.t < this.r.end * 0.05) {
      c.fillStyle = e.hidden ? C.gold : C.ink
      c.font = '600 30px "Barlow Condensed", sans-serif'
      const words = e.text.split(' ')
      let l = '',
        y = 604
      for (const x of words) {
        if (c.measureText(l + x).width > 1150) {
          c.fillText(l, 34, y)
          l = ''
          y += 36
        }
        l += x + ' '
      }
      c.fillText(l, 34, y)
    }
    c.fillStyle = 'rgba(239,233,220,.6)'
    c.textAlign = 'right'
    c.font = '600 24px "Barlow Condensed", sans-serif'
    c.fillText('Brinkline', 1246, 30)
  }
}
void act

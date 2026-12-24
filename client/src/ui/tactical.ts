// The closest view: the actual ships and aircraft, in the light of that hour. Built from simple solids, no downloads.
import * as THREE from 'three/webgpu'
import * as T from 'three/tsl'
import { G, name, uname, clock } from '../state'
import { label } from '../globe/overlay'
import { sun as sunAt, v as vec, dot } from '../geo'
import type { Cls, LL } from '../types'
import { $, btn, html, paint, raw } from './dom'
/* eslint-disable @typescript-eslint/no-explicit-any */
const t: any = T
interface Actor {
  o: THREE.Object3D
  base: THREE.Vector3
  mine: boolean
  main: string
  sub: string
  box: number
  bank: number
}
export interface Subject {
  prompt?: number
  contact?: number
  units: number[]
}
export class Tactical {
  scene = new THREE.Scene()
  cam = new THREE.PerspectiveCamera(38, 1, 0.5, 9000)
  on: Subject | null = null
  private actors: Actor[] = []
  private group = new THREE.Group()
  private sunV = t.uniform(new THREE.Vector3(-0.4, 0.12, -1))
  private warm = t.uniform(1)
  private night = t.uniform(0)
  private sea = t.uniform(0)
  private time = t.uniform(0)
  private key = new THREE.DirectionalLight(0xffc08a, 3.2)
  private fill = new THREE.HemisphereLight(0x8fb4e8, 0x5a3a2c, 1.2)
  private orbit = 0
  private t0 = 0
  el = document.createElement('div')
  constructor() {
    this.el.id = 'tac'
    this.el.className = 'full'
    const S = this.scene
    S.add(this.group, this.key, this.fill)
    const sky = new THREE.MeshBasicNodeMaterial({ side: THREE.BackSide, depthWrite: false })
    const d = t.normalize(t.positionLocal)
    const h = d.y
    const s = t.max(t.dot(d, t.normalize(this.sunV)), 0)
    const dusk = t.mix(
      t.vec3(1, 0.66, 0.3),
      t.mix(t.vec3(0.82, 0.45, 0.34), t.vec3(0.17, 0.23, 0.38), t.smoothstep(0.06, 0.45, h)),
      t.smoothstep(0, 0.17, h),
    )
    const noon = t.mix(t.vec3(0.72, 0.84, 0.95), t.vec3(0.15, 0.36, 0.68), t.smoothstep(0, 0.5, h))
    const dark = t.mix(t.vec3(0.2, 0.27, 0.36), t.vec3(0.03, 0.05, 0.1), t.smoothstep(0, 0.4, h))
    let c = t.mix(t.mix(noon, dusk, this.warm), dark, this.night)
    c = c.add(
      t
        .vec3(1, 0.86, 0.55)
        .mul(t.smoothstep(0.9975, 0.9985, s).mul(1.2).add(t.pow(s, 28).mul(0.55)).mul(t.oneMinus(this.night))),
    )
    sky.colorNode = c
    const sm = new THREE.Mesh(new THREE.SphereGeometry(5000, 48, 32), sky)
    sm.renderOrder = -2
    S.add(sm)
    // one plane is either cloud tops or the sea
    const g = new THREE.PlaneGeometry(9000, 9000, 1, 1)
    g.rotateX(-Math.PI / 2)
    const m = new THREE.MeshBasicNodeMaterial()
    const p = t.positionWorld.xz
    const w = p.mul(0.011).add(t.vec2(0, this.time.mul(0.35)))
    const n = t
      .mx_fractal_noise_float(t.vec3(w.x, w.y, this.time.mul(0.02)), 5, 2.1, 0.55)
      .mul(0.5)
      .add(0.5)
    const wave = t.mx_fractal_noise_float(
      t.vec3(p.x.mul(0.09), p.y.mul(0.22).add(this.time.mul(0.4)), this.time.mul(0.18)),
      4,
      2.2,
      0.5,
    )
    const far = t.smoothstep(300, 3400, t.length(p.sub(t.cameraPosition.xz)))
    const lit = t.mix(t.vec3(1, 0.7, 0.45), t.vec3(0.97, 0.98, 1), t.oneMinus(this.warm))
    const cloud = t.mix(t.vec3(0.34, 0.27, 0.34).mul(t.mix(t.vec3(1), lit, 0.5)), lit, t.smoothstep(0.32, 0.78, n))
    const view = t.normalize(t.positionWorld.sub(t.cameraPosition))
    const gl = t
      .pow(t.max(t.dot(view, t.normalize(this.sunV.mul(t.vec3(1, -0.4, 1)))), 0), 24)
      .mul(t.smoothstep(0, 0.45, wave.add(0.25)))
    const water = t
      .mix(t.vec3(0.03, 0.11, 0.15), t.vec3(0.1, 0.24, 0.29), t.smoothstep(-0.4, 0.6, wave))
      .add(lit.mul(gl).mul(0.95))
    let q = t.mix(cloud, water, this.sea)
    q = t.mix(q, t.mix(t.vec3(0.72, 0.84, 0.95), t.vec3(1, 0.68, 0.36), this.warm), far.mul(0.92))
    m.colorNode = t.mix(q, q.mul(t.vec3(0.24, 0.33, 0.48)), this.night)
    const pl = new THREE.Mesh(g, m)
    pl.position.y = -60
    pl.name = 'floor'
    S.add(pl)
  }
  private metal = (c: number, rough = 0.55) =>
    new THREE.MeshStandardNodeMaterial({ color: c, roughness: rough, metalness: 0.25, side: THREE.DoubleSide })
  private wing(pts: [number, number][], y: number, th: number, m: THREE.Material) {
    const s = new THREE.Shape(pts.map((p) => new THREE.Vector2(p[0], p[1])))
    const g = new THREE.ExtrudeGeometry(s, {
      depth: th,
      bevelEnabled: true,
      bevelSize: th * 0.5,
      bevelThickness: th * 0.4,
      bevelSegments: 1,
    })
    g.rotateX(Math.PI / 2)
    g.translate(0, y, 0)
    return new THREE.Mesh(g, m)
  }
  private body(prof: [number, number][], m: THREE.Material, seg = 20) {
    const g = new THREE.LatheGeometry(
      prof.map((p) => new THREE.Vector2(p[0], p[1])),
      seg,
    )
    g.rotateX(Math.PI / 2)
    return new THREE.Mesh(g, m)
  }
  /** nose along -z */
  private bomber() {
    const o = new THREE.Group()
    const m = this.metal(0x8e979f),
      d = this.metal(0x5d666e)
    o.add(
      this.body(
        [
          [0, -24],
          [1.1, -22.8],
          [1.9, -20],
          [2.1, -14],
          [2.1, 12],
          [1.5, 19],
          [0.5, 24],
          [0, 24.3],
        ].map(([r, z]) => [r, z]) as [number, number][],
        m,
      ),
    )
    for (const s of [-1, 1]) {
      o.add(
        this.wing(
          [
            [s * 1.6, -7],
            [s * 27, 7],
            [s * 27, 9.6],
            [s * 1.6, 1.5],
          ],
          1.1,
          0.5,
          m,
        ),
      )
      o.add(
        this.wing(
          [
            [s * 0.5, 17],
            [s * 9.5, 21.5],
            [s * 9.5, 23.4],
            [s * 0.5, 22],
          ],
          1.3,
          0.3,
          m,
        ),
      )
      for (const x of [9, 17]) {
        const e = this.body(
          [
            [0, -3],
            [0.85, -2.9],
            [1.05, -1],
            [1, 2],
            [0.6, 3.2],
          ],
          d,
          14,
        )
        e.position.set(s * x, -0.7, -3 + x * 0.42)
        o.add(e)
        const py = new THREE.Mesh(new THREE.BoxGeometry(0.25, 1.4, 3), d)
        py.position.set(s * x, 0.3, -2 + x * 0.42)
        o.add(py)
      }
    }
    const f = new THREE.Shape(
      [
        [14, 1.5],
        [21.5, 10.5],
        [24.6, 10.5],
        [23.5, 1.2],
      ].map((p) => new THREE.Vector2(p[0], p[1])),
    )
    const fg = new THREE.ExtrudeGeometry(f, { depth: 0.35, bevelEnabled: false })
    fg.rotateY(-Math.PI / 2)
    fg.translate(0.17, 0, 0)
    o.add(new THREE.Mesh(fg, m))
    const gl = new THREE.Mesh(new THREE.SphereGeometry(1.5, 14, 10), this.metal(0x141c22, 0.15))
    gl.scale.set(1, 0.7, 1.5)
    gl.position.set(0, 1.1, -20.4)
    o.add(gl)
    const doors = new THREE.Mesh(new THREE.BoxGeometry(2.4, 0.2, 9), this.metal(0x6c757c))
    doors.position.set(0, -2.05, -2)
    doors.name = 'doors'
    o.add(doors)
    return o
  }
  private fighter() {
    const o = new THREE.Group()
    const m = this.metal(0x7e8d99),
      d = this.metal(0x46525c)
    o.add(
      this.body(
        [
          [0, -8.4],
          [0.28, -7],
          [0.75, -4.6],
          [0.95, -1],
          [0.95, 5],
          [0.72, 7.2],
          [0.6, 7.6],
        ],
        m,
        16,
      ),
    )
    for (const s of [-1, 1]) {
      o.add(
        this.wing(
          [
            [s * 0.7, -2.6],
            [s * 5.8, 2.7],
            [s * 5.8, 4],
            [s * 0.7, 3.9],
          ],
          0.2,
          0.14,
          m,
        ),
      )
      o.add(
        this.wing(
          [
            [s * 0.6, 4.9],
            [s * 3.1, 6.7],
            [s * 3.1, 7.7],
            [s * 0.6, 7.2],
          ],
          0.1,
          0.12,
          m,
        ),
      )
      const i = new THREE.Mesh(new THREE.BoxGeometry(0.75, 0.95, 4.6), d)
      i.position.set(s * 0.95, -0.25, -0.6)
      o.add(i)
    }
    const f = new THREE.Shape(
      [
        [2.6, 0.7],
        [5.7, 4],
        [7.2, 4],
        [6.9, 0.7],
      ].map((p) => new THREE.Vector2(p[0], p[1])),
    )
    const fg = new THREE.ExtrudeGeometry(f, { depth: 0.14, bevelEnabled: false })
    fg.rotateY(-Math.PI / 2)
    fg.translate(0.07, 0, 0)
    o.add(new THREE.Mesh(fg, m))
    const gl = new THREE.Mesh(new THREE.SphereGeometry(0.62, 16, 12), this.metal(0x0d1418, 0.08))
    gl.scale.set(1, 0.85, 2.5)
    gl.position.set(0, 0.72, -3.9)
    o.add(gl)
    const j = new THREE.Mesh(new THREE.CircleGeometry(0.58, 20), new THREE.MeshBasicNodeMaterial({ color: 0xffb070 }))
    j.position.z = 7.65
    o.add(j)
    return o
  }
  private ship() {
    const o = new THREE.Group()
    const m = this.metal(0x77838b, 0.7),
      d = this.metal(0x4d5961, 0.8)
    const s = new THREE.Shape()
    s.moveTo(0, -38)
    s.quadraticCurveTo(6.2, -24, 6.4, -6)
    s.lineTo(5.6, 33)
    s.lineTo(-5.6, 33)
    s.lineTo(-6.4, -6)
    s.quadraticCurveTo(-6.2, -24, 0, -38)
    const g = new THREE.ExtrudeGeometry(s, { depth: 6.5, bevelEnabled: false })
    g.rotateX(Math.PI / 2)
    g.translate(0, 4.6, 0)
    o.add(new THREE.Mesh(g, m))
    const box = (w: number, h: number, l: number, y: number, z: number, mm = m) => {
      const b = new THREE.Mesh(new THREE.BoxGeometry(w, h, l), mm)
      b.position.set(0, y + h / 2, z)
      o.add(b)
    }
    box(9, 4, 17, 4.6, -5)
    box(7.4, 3.6, 9, 8.6, -8)
    box(4.2, 2, 5, 12.2, -8, d)
    box(7, 3.4, 9, 4.6, 14)
    box(3, 4.4, 4, 8, 12, d)
    const mast = new THREE.Mesh(new THREE.CylinderGeometry(0.2, 0.7, 11, 8), d)
    mast.position.set(0, 18, -5)
    o.add(mast)
    const rad = new THREE.Mesh(new THREE.BoxGeometry(5, 1.2, 0.5), d)
    rad.position.set(0, 20, -5)
    rad.name = 'radar'
    o.add(rad)
    const tur = new THREE.Mesh(new THREE.SphereGeometry(1.9, 12, 8, 0, 6.3, 0, 1.6), d)
    tur.position.set(0, 4.6, -22)
    o.add(tur)
    const gun = new THREE.Mesh(new THREE.CylinderGeometry(0.22, 0.22, 6), d)
    gun.rotation.x = Math.PI / 2 - 0.15
    gun.position.set(0, 6, -26)
    o.add(gun)
    return o
  }
  private sub() {
    const o = new THREE.Group()
    const m = this.metal(0x20272c, 0.35)
    const h = this.body(
      [
        [0, -34],
        [2.6, -32],
        [4.1, -27],
        [4.4, -18],
        [4.4, 14],
        [2.6, 28],
        [0.4, 35],
      ],
      m,
      24,
    )
    h.position.y = -2.4
    o.add(h)
    const f = new THREE.Mesh(new THREE.BoxGeometry(1.7, 6, 7.5), m)
    f.position.set(0, 3.6, -9)
    o.add(f)
    const p = new THREE.Mesh(new THREE.CylinderGeometry(0.12, 0.12, 5), m)
    p.position.set(0, 8, -10)
    o.add(p)
    const v = new THREE.Mesh(new THREE.BoxGeometry(0.5, 7, 3.4), m)
    v.position.set(0, 0, 30)
    o.add(v)
    return o
  }
  private make(c: Cls) {
    return c === 'bomber' ? this.bomber() : c === 'fighter' ? this.fighter() : c === 'sub' ? this.sub() : this.ship()
  }
  open(s: Subject) {
    this.close()
    const v = G.v!
    this.on = s
    this.t0 = performance.now()
    const p = s.prompt !== undefined ? v.prompts.find((q) => q.id === s.prompt) : undefined
    const k = s.contact !== undefined ? v.contacts.find((q) => q.no === s.contact) : undefined
    const us = s.units.map((i) => v.units.find((u) => u.id === i)!).filter(Boolean)
    const at: LL = p?.loc ?? k?.p ?? us[0]?.p ?? [60, 0]
    const sunk = dot(vec(at), sunAt(v.t))
    this.night.value = sunk < -0.1 ? 1 : 0
    this.warm.value = Math.max(0, Math.min(1, 1 - (sunk - 0.08) * 3.4))
    this.sunV.value.set(-0.42, Math.max(0.09, sunk), -1).normalize()
    this.key.position.copy(this.sunV.value).multiplyScalar(200)
    this.key.color.set(sunk < -0.1 ? 0x7f9cc8 : sunk < 0.3 ? 0xffb272 : 0xfff1dc)
    this.key.intensity = sunk < -0.1 ? 2.6 : 3.4
    this.fill.intensity = sunk < -0.1 ? 2.1 : 1.5
    const add = (
      c: Cls,
      x: number,
      y: number,
      z: number,
      mine: boolean,
      main: string,
      sub: string,
      box: number,
      bank = 0,
    ) => {
      const o = this.make(c)
      o.position.set(x, y, z)
      this.group.add(o)
      this.actors.push({ o, base: new THREE.Vector3(x, y, z), mine, main, sub, box, bank })
    }
    const cls: Cls = p ? 'bomber' : (k?.c ?? us[0]?.c ?? 'ship')
    const sea = cls === 'ship' || cls === 'sub'
    this.sea.value = sea ? 1 : 0
    const floor = this.scene.getObjectByName('floor')!
    floor.position.y = sea ? 0 : -75
    if (p) {
      const n = 4
      for (let i = 0; i < n; i++)
        add(
          'bomber',
          8 + i * 5,
          6 + i * 6.5,
          -52 - i * 46,
          false,
          i ? '' : 'Lead bomber',
          i ? '' : `of ${['one', 'two', 'three', 'four'][n - 1]}`,
          i ? 0 : 27,
          0.05,
        )
      add('fighter', -17, -6, -11, true, 'Your fighter', '', 8, -0.34)
      add('fighter', 31, -5, -27, true, 'Wingman', '', 7, 0.16)
    } else if (sea) {
      let i = 0
      for (const u of us.filter((q) => q.c === 'ship' || q.c === 'sub').slice(0, 3))
        add(u.c, -34 - i * 34, 0, -30 - i++ * 46, true, uname(u), u.task, 30)
      if (k) add(k.c ?? 'ship', 40, 0, -100, false, label(k), `${Math.round(k.conf)}% sure`, 40)
      if (!this.actors.length) add('ship', 0, 0, -60, true, 'Ship', '', 36)
    } else {
      let i = 0
      for (const u of us.slice(0, 3))
        add(u.c, -14 + i * 24, -2 + i * 2, -26 - i++ * 20, true, uname(u), u.task, u.c === 'fighter' ? 8 : 27, -0.12)
      if (k)
        add(k.c ?? 'bomber', 18, 8, -80, false, label(k), `${Math.round(k.conf)}% sure`, k.c === 'fighter' ? 8 : 27)
    }
    this.orbit = !p && !k ? 0.75 : 0
    this.el.replaceChildren()
    this.marks = []
    document.body.append(this.el)
    const hud = document.createElement('div')
    hud.className = 'hud'
    hud.style.display = 'contents'
    this.el.append(hud)
    for (const a of this.actors)
      if (a.box) {
        const b = document.createElement('div')
        b.className = 'box'
        b.style.setProperty('--c', a.mine ? 'var(--blue)' : 'var(--orange)')
        const l = document.createElement('div')
        l.className = 'lab'
        const m = document.createElement('span')
        m.textContent = a.main + ' '
        const q = document.createElement('span')
        q.textContent = a.sub
        q.style.color = a.mine ? 'var(--blue)' : 'var(--orange)'
        l.append(m, q)
        this.el.append(b, l)
        this.marks.push([a, b, l])
      }
  }
  private marks: [Actor, HTMLElement, HTMLElement][] = []
  close() {
    this.on = null
    this.group.clear()
    this.actors = []
    this.el.remove()
  }
  hud() {
    const s = this.on
    const v = G.v
    if (!s || !v) return
    const p = v.prompts.find((q) => q.id === s.prompt)
    const h = this.el.querySelector<HTMLElement>('.hud')!
    if (s.prompt !== undefined && !p) {
      this.close()
      G.shown = 'map'
      return
    }
    if (p) {
      const open = p.title === 'Weapon doors open'
      const d = this.actors[0]?.o.getObjectByName('doors')
      if (d) d.visible = !open
      const left = Math.max(0, p.until - v.t)
      paint(
        h,
        html`<header><span></span>${btn('Back to the map', 'map', null, { key: 'Esc' })}</header><div class="foot"><div><h1>${open ? 'Weapon doors are open' : 'Exercise or attack?'}</h1><div>${open ? 'This is not an exercise.' : 'Weapon doors closed. Pilots not answering.'} ${name(p.from)} is ${G.slow.nations?.[p.from!]?.[0] === 4 ? 'an ally' : ['an enemy', 'a rival', 'neutral', 'a friend', 'an ally'][G.slow.nations?.[p.from!]?.[0] ?? 2]}. They cross in <span class="mono">${Math.floor(left / 60000)}:${String(Math.floor((left / 1000) % 60)).padStart(2, '0')}</span></div></div><div class="btns">${p.opts.map((o, i) => btn(o.label, 'answer', [p.id, i], { cls: i === 0 ? 'main' : i === 3 ? 'hot' : '' }))}</div></div>`,
      )
    } else {
      const k = v.contacts.find((q) => q.no === s.contact)
      const near = v.units.find((u) => s.units.includes(u.id))
      paint(
        h,
        html`<header><span></span>${btn('Back to the map', 'map', null, { key: 'Esc' })}</header><div class="foot"><div><h1>${k ? label(k) : near ? uname(near) : 'Nothing here'}</h1><div>${k ? `Closest guess, ${Math.round(k.conf)}% sure. ${clock(v.t)} local light` : (near?.task ?? '')}</div></div><div class="btns">${k ? html`${btn('Shadow', 'follow', k.no, { cls: 'main' })}${btn('Attack', 'attack', k.no, { cls: 'hot' })}${btn('Turn away', 'map')}` : raw('')}</div></div>`,
      )
    }
  }
  drag(dx: number) {
    this.orbit += dx * 0.004
  }
  frame(now: number, w: number, h: number) {
    const s = (now - this.t0) / 1000
    this.time.value = now / 1000
    const sea = this.sea.value > 0.5
    const mv = G.set.motion ? 1 : 0
    this.cam.aspect = w / h
    this.cam.fov = w < h ? 62 : 38
    this.cam.updateProjectionMatrix()
    const a = this.orbit + Math.sin(s * 0.08) * 0.06 * mv
    const xs = this.actors.map((q) => q.base.x)
    const mid = this.actors.length ? (Math.min(...xs) + Math.max(...xs)) / 2 : 0
    const c = new THREE.Vector3(sea ? mid : mid * 0.6, 0, sea ? -58 : -42)
    const r = sea ? 118 : 74
    this.cam.position.set(c.x + Math.sin(a) * r, (sea ? 21 : 11) + Math.sin(s * 0.5) * 0.4 * mv, c.z + Math.cos(a) * r)
    this.cam.lookAt(c.x, sea ? 7 : 3, c.z)
    for (const [i, q] of this.actors.entries()) {
      const f = i * 1.7 + s
      q.o.position.set(
        q.base.x + Math.sin(f * 0.31) * 0.8 * mv,
        q.base.y + Math.sin(f * (sea ? 0.8 : 0.53)) * (sea ? 0.7 : 0.6) * mv,
        q.base.z + Math.cos(f * 0.27) * 0.9 * mv,
      )
      q.o.rotation.set(Math.sin(f * 0.7) * 0.012, 0, q.bank * 0.5 + Math.sin(f * 0.43) * 0.025 * mv)
      const rd = q.o.getObjectByName('radar')
      if (rd) rd.rotation.y = now / 700
    }
    this.cam.updateMatrixWorld()
    for (const [q, b, l] of this.marks) {
      const p = q.o.position.clone().project(this.cam)
      const x = (p.x * 0.5 + 0.5) * w,
        y = (-p.y * 0.5 + 0.5) * h
      const d = this.cam.position.distanceTo(q.o.position)
      const z = (q.box / d) * (h / 2 / Math.tan((this.cam.fov * Math.PI) / 360))
      const show = p.z < 1
      b.style.cssText = `--c:${q.mine ? 'var(--blue)' : 'var(--orange)'};display:${show ? 'block' : 'none'};left:${x - z}px;top:${y - z * 0.42}px;width:${z * 2}px;height:${z * 0.84}px`
      l.style.cssText = `display:${show ? 'block' : 'none'};left:${x - z}px;top:${q.mine ? y + z * 0.42 : y - z * 0.42 - 30}px`
    }
  }
}
void $

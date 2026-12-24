// The Earth itself, painted back to front: stars, air glow, sea, land by owner, borders, clouds.
import * as THREE from 'three/webgpu'
import * as T from 'three/tsl'
import { D } from '../geo'
/* eslint-disable @typescript-eslint/no-explicit-any */
const t: any = T
export interface Places {
  n: number
  ll: Float32Array
  pop: Uint32Array
  own: Uint8Array
}
export type Bytes = (name: string, got: number, all: number) => void

class Bits {
  o = 0
  d: DataView
  constructor(
    public b: Uint8Array,
    o = 0,
  ) {
    this.o = o
    this.d = new DataView(b.buffer, b.byteOffset)
  }
  u32() {
    const v = this.d.getUint32(this.o, true)
    this.o += 4
    return v
  }
  /** one section: zigzag varints */
  sec(): number[] {
    const len = this.u32(),
      end = this.o + len,
      out: number[] = []
    const b = this.b
    let o = this.o
    while (o < end) {
      let v = 0,
        m = 1
      for (;;) {
        const x = b[o++]
        v += (x & 127) * m
        if (x < 128) break
        m *= 128
      }
      out.push(v % 2 ? -(v + 1) / 2 : v / 2)
    }
    this.o = end
    return out
  }
}
const xyz = (lo: number, la: number, out: Float32Array, i: number) => {
  const c = Math.cos(la * D)
  out[i] = c * Math.cos(lo * D)
  out[i + 1] = Math.sin(la * D)
  out[i + 2] = -c * Math.sin(lo * D)
}

function mesh(b: Bits) {
  const nv = b.u32(),
    ni = b.u32()
  const x = b.sec(),
    y = b.sec(),
    run = b.sec(),
    id = b.sec()
  const pos = new Float32Array(nv * 3),
    uv = new Float32Array(nv * 2),
    own = new Float32Array(nv),
    ix = new Uint32Array(ni)
  let lo = 0,
    la = 0
  for (let i = 0; i < nv; i++) {
    lo += x[i]
    la += y[i]
    const a = lo / 1e4,
      c = la / 1e4
    xyz(a, c, pos, i * 3)
    uv[i * 2] = (a + 180) / 360
    uv[i * 2 + 1] = (c + 90) / 180
  }
  let k = 0
  for (let i = 0; i < run.length; i += 2) {
    own.fill(run[i], k, k + run[i + 1])
    k += run[i + 1]
  }
  let v = 0
  for (let i = 0; i < ni; i++) {
    v += id[i]
    ix[i] = v
  }
  const g = new THREE.BufferGeometry()
  g.setAttribute('position', new THREE.BufferAttribute(pos, 3))
  g.setAttribute('uv', new THREE.BufferAttribute(uv, 2))
  g.setAttribute('own', new THREE.BufferAttribute(own, 1))
  g.setIndex(new THREE.BufferAttribute(ix, 1))
  return g
}
function lines(b: Bits) {
  const nl = b.u32(),
    np = b.u32()
  const head = b.sec(),
    x = b.sec(),
    y = b.sec()
  const pos = new Float32Array(np * 3),
    kind = new Float32Array(np)
  const ix = new Uint32Array(Math.max(0, np - nl) * 2)
  let lo = 0,
    la = 0,
    p = 0,
    q = 0
  for (const h of head) {
    const k = h % 2,
      n = (h - k) / 2
    for (let i = 0; i < n; i++, p++) {
      lo += x[p]
      la += y[p]
      xyz(lo / 1e4, la / 1e4, pos, p * 3)
      kind[p] = k
      if (i) {
        ix[q++] = p - 1
        ix[q++] = p
      }
    }
  }
  const g = new THREE.BufferGeometry()
  g.setAttribute('position', new THREE.BufferAttribute(pos, 3))
  g.setAttribute('kind', new THREE.BufferAttribute(kind, 1))
  g.setIndex(new THREE.BufferAttribute(ix.subarray(0, q), 1))
  return g
}
/** Some hosts do not hand out .bin files. Next to each there may be the same bytes as base64 text: tools/artifact.mjs */
async function grab(url: string, name: string, on: Bytes): Promise<Uint8Array<ArrayBuffer>> {
  try {
    return await bytes(url, name, on)
  } catch (e) {
    const t = await bytes(url.replace(/\.bin$/, '.txt'), name, on).catch(() => {
      throw e
    })
    return Uint8Array.from(atob(new TextDecoder().decode(t).trim()), (c) => c.charCodeAt(0))
  }
}
async function bytes(url: string, name: string, on: Bytes) {
  const r = await fetch(url)
  if (!r.ok) throw new Error(`${name}: ${r.status}`)
  const all = +(r.headers.get('content-length') ?? 0)
  if (!r.body) return new Uint8Array(await r.arrayBuffer())
  const rd = r.body.getReader()
  const parts: Uint8Array[] = []
  let n = 0
  for (;;) {
    const { done, value } = await rd.read()
    if (done) break
    parts.push(value)
    n += value.length
    on(name, n, all)
  }
  const out = new Uint8Array(n)
  let o = 0
  for (const p of parts) {
    out.set(p, o)
    o += p.length
  }
  return out
}

/** a patch of land that can be left out when it is over the horizon or off the screen */
interface Tile {
  o: THREE.Mesh
  v: THREE.Vector3
  r: number
}
function tiles(g: THREE.BufferGeometry, ix: Uint32Array): Tile[] {
  const p = g.getAttribute('position') as THREE.BufferAttribute
  const A = p.array
  const bins = new Map<number, number[]>()
  for (let k = 0; k < ix.length; k += 3) {
    let x = 0,
      y = 0,
      z = 0
    for (let j = 0; j < 3; j++) {
      const i = ix[k + j] * 3
      x += A[i]
      y += A[i + 1]
      z += A[i + 2]
    }
    const la = Math.asin(y / Math.hypot(x, y, z)),
      lo = Math.atan2(-z, x)
    const c = Math.floor((la / Math.PI + 0.5) * 7.999) * 100 + Math.floor((lo / Math.PI + 1) * 7.999)
    const b = bins.get(c)
    if (b) b.push(ix[k], ix[k + 1], ix[k + 2])
    else bins.set(c, [ix[k], ix[k + 1], ix[k + 2]])
  }
  return [...bins.values()].map((b) => {
    const q = new THREE.BufferGeometry()
    for (const n of Object.keys(g.attributes)) q.setAttribute(n, g.getAttribute(n))
    q.setIndex(new THREE.BufferAttribute(new Uint32Array(b), 1))
    const v = new THREE.Vector3()
    for (const i of b) v.add(new THREE.Vector3(A[i * 3], A[i * 3 + 1], A[i * 3 + 2]))
    v.normalize()
    let r = 0
    for (const i of b) r = Math.max(r, Math.hypot(A[i * 3] - v.x, A[i * 3 + 1] - v.y, A[i * 3 + 2] - v.z))
    q.boundingSphere = new THREE.Sphere(v.clone(), r)
    return { o: new THREE.Mesh(q), v, r: 2 * Math.asin(Math.min(1, r / 2)) }
  })
}
/** the same land for the view from orbit: points closer than one pixel are joined, everywhere alike, so no gaps open */
function thin(g: THREE.BufferGeometry, deg: number): [THREE.BufferGeometry, Uint32Array] {
  const uv = g.getAttribute('uv').array,
    ix = g.index!.array
  const w = Math.round(360 / deg),
    first = new Map<number, number>(),
    to = new Uint32Array(uv.length / 2)
  for (let i = 0; i < to.length; i++) {
    const c = Math.floor((uv[i * 2 + 1] * 180) / deg) * w + Math.floor((uv[i * 2] * 360) / deg)
    const f = first.get(c)
    if (f === undefined) {
      first.set(c, i)
      to[i] = i
    } else to[i] = f
  }
  const out: number[] = []
  const p0 = g.getAttribute('position').array,
    P = new Float32Array(p0.length),
    U = new Float32Array(uv.length)
  for (let i = 0; i < to.length; i++) {
    const f = to[i]
    P.set([p0[f * 3], p0[f * 3 + 1], p0[f * 3 + 2]], i * 3)
    U.set([uv[f * 2], uv[f * 2 + 1]], i * 2)
  }
  for (let k = 0; k < ix.length; k += 3)
    if (to[ix[k]] !== to[ix[k + 1]] && to[ix[k + 1]] !== to[ix[k + 2]] && to[ix[k]] !== to[ix[k + 2]])
      out.push(ix[k], ix[k + 1], ix[k + 2])
  const q = new THREE.BufferGeometry()
  q.setAttribute('position', new THREE.BufferAttribute(P, 3))
  q.setAttribute('uv', new THREE.BufferAttribute(U, 2))
  q.setAttribute('own', g.getAttribute('own'))
  return [q, new Uint32Array(out)]
}
export class Earth {
  scene = new THREE.Scene()
  places!: Places
  tint = new Uint8Array(256 * 4)
  private tintTex!: THREE.DataTexture
  private dark!: THREE.CanvasTexture
  private dctx!: CanvasRenderingContext2D
  u = {
    sun: t.uniform(new THREE.Vector3(1, 0, 0)),
    cam: t.uniform(new THREE.Vector3(4, 0, 0)),
    near: t.uniform(0),
    ops: t.uniform(0),
    time: t.uniform(0),
    grim: t.uniform(0),
    lost: t.uniform(0),
    lines: t.uniform(1),
  }
  private tri!: { ix: Uint32Array; ll: Float32Array; own: Float32Array; cells: Map<number, number[]> }
  /** whose ground is this? */
  owner(la: number, lo: number): number | null {
    const q = this.tri
    const c = q.cells.get(Math.floor(la + 90) * 360 + Math.floor(lo + 180))
    if (!c) return null
    for (const k of c) {
      const a = q.ix[k] * 2,
        b = q.ix[k + 1] * 2,
        d = q.ix[k + 2] * 2
      const L = q.ll
      const s = (i: number, j: number) => (L[j] - L[i]) * (la - L[i + 1]) - (L[j + 1] - L[i + 1]) * (lo - L[i])
      const x = s(a, b),
        y = s(b, d),
        z = s(d, a)
      if ((x >= 0 && y >= 0 && z >= 0) || (x <= 0 && y <= 0 && z <= 0)) {
        const o = q.own[q.ix[k]]
        return o === 255 ? null : o
      }
    }
    return null
  }
  private index(g: THREE.BufferGeometry) {
    const uv = g.getAttribute('uv').array as Float32Array,
      own = g.getAttribute('own').array as Float32Array,
      ix = g.index!.array as Uint32Array
    const L = new Float32Array(uv.length)
    for (let i = 0; i < uv.length; i += 2) {
      L[i] = uv[i] * 360 - 180
      L[i + 1] = uv[i + 1] * 180 - 90
    }
    const cells = new Map<number, number[]>()
    for (let k = 0; k < ix.length; k += 3) {
      const a = ix[k] * 2,
        b = ix[k + 1] * 2,
        d = ix[k + 2] * 2
      const x0 = Math.floor(Math.min(L[a], L[b], L[d]) + 180),
        x1 = Math.floor(Math.max(L[a], L[b], L[d]) + 180),
        y0 = Math.floor(Math.min(L[a + 1], L[b + 1], L[d + 1]) + 90),
        y1 = Math.floor(Math.max(L[a + 1], L[b + 1], L[d + 1]) + 90)
      for (let y = y0; y <= y1; y++)
        for (let x = x0; x <= x1; x++) {
          const c = y * 360 + x
          const v = cells.get(c)
          if (v) v.push(k)
          else cells.set(c, [k])
        }
    }
    this.tri = { ix, ll: L, own, cells }
  }
  private near: Tile[] = []
  private far: Tile[] = []
  private coarse!: THREE.LineSegments
  private fine!: THREE.LineSegments
  private clouds!: THREE.Mesh
  private hatch!: THREE.Mesh
  async load(base: string, on: Bytes) {
    const tl = new THREE.TextureLoader()
    const tex = (n: string) =>
      new Promise<THREE.Texture>((ok, no) =>
        tl.load(
          `${base}geo/${n}.webp`,
          (x) => {
            x.colorSpace = THREE.NoColorSpace
            x.wrapS = THREE.RepeatWrapping
            x.anisotropy = 8
            x.generateMipmaps = true
            x.minFilter = THREE.LinearMipmapLinearFilter
            on(n, 1, 1)
            ok(x)
          },
          undefined,
          () => no(new Error(`${n} did not load`)),
        ),
      )
    const [land, pl, day, night, depth, relief, cloud] = await Promise.all([
      grab(`${base}geo/land.bin`, 'land', on),
      grab(`${base}geo/places.bin`, 'places', on),
      tex('day'),
      tex('night'),
      tex('depth'),
      tex('relief'),
      tex('clouds'),
    ])
    this.build(land, { day, night, depth, relief, cloud })
    const v = new DataView(pl.buffer, pl.byteOffset)
    const n = v.getUint32(0, true)
    const c = new Float32Array(n * 2),
      pop = new Uint32Array(n),
      own = new Uint8Array(n)
    let o = 4
    for (let i = 0; i < n * 2; i++, o += 4) c[i] = v.getInt32(o, true) / 1e6
    for (let i = 0; i < n; i++, o += 4) pop[i] = v.getUint32(o, true)
    for (let i = 0; i < n; i++) own[i] = v.getUint8(o + i)
    this.places = { n, ll: c, pop, own }
  }
  private build(land: Uint8Array, x: Record<string, THREE.Texture>) {
    const b = new Bits(land, 4)
    const fill = mesh(b),
      disp = mesh(b),
      lc = lines(b),
      lf = lines(b)
    this.index(fill)
    const u = this.u
    const S = this.scene
    S.background = new THREE.Color(0x04070b)
    this.tintTex = new THREE.DataTexture(this.tint, 256, 1, THREE.RGBAFormat)
    this.tintTex.magFilter = this.tintTex.minFilter = THREE.NearestFilter
    this.tintTex.needsUpdate = true
    const cv = document.createElement('canvas')
    cv.width = 1024
    cv.height = 512
    this.dctx = cv.getContext('2d')!
    this.dctx.fillStyle = '#000'
    this.dctx.fillRect(0, 0, 1024, 512)
    this.dark = new THREE.CanvasTexture(cv)
    this.dark.wrapS = THREE.RepeatWrapping
    this.dark.colorSpace = THREE.NoColorSpace
    const flat = (m: any, order: number, blend = false) => {
      m.depthTest = m.depthWrite = false
      m.transparent = blend
      m.fog = false
      m.userData.order = order
      return m
    }
    const put = <O extends THREE.Object3D>(o: O, order: number) => {
      o.renderOrder = order
      o.frustumCulled = false
      S.add(o)
      return o
    }
    const P = t.normalize(t.positionWorld),
      V3 = t.normalize(u.cam.sub(t.positionWorld)),
      sunK = t.dot(P, u.sun)
    const dayK = t.smoothstep(-0.16, 0.22, sunK)
    const rim = t.oneMinus(t.max(t.dot(P, V3), 0))
    const seen = t.smoothstep(1.0, 1.0015, t.dot(P, u.cam))
    // stars
    {
      const n = 1600,
        p = new Float32Array(n * 3),
        a = new Float32Array(n)
      let s = 7
      const r = () => (s = (s * 16807) % 2147483647) / 2147483647
      for (let i = 0; i < n; i++) {
        const z = r() * 2 - 1,
          q = r() * 6.283,
          c = Math.sqrt(1 - z * z) * 30
        p[i * 3] = c * Math.cos(q)
        p[i * 3 + 1] = z * 30
        p[i * 3 + 2] = c * Math.sin(q)
        a[i] = 0.12 + r() ** 4 * 0.75
      }
      const g = new THREE.BufferGeometry()
      g.setAttribute('position', new THREE.BufferAttribute(p, 3))
      g.setAttribute('a', new THREE.BufferAttribute(a, 1))
      const m = flat(new THREE.PointsNodeMaterial(), 0, true)
      m.colorNode = t.vec3(0.82, 0.9, 1)
      m.opacityNode = t.attribute('a', 'float')
      put(new THREE.Points(g, m), 0)
    }
    // the air, measured by how close each line of sight passes to the ground
    {
      const g = new THREE.SphereGeometry(1.2, 64, 32)
      const m = flat(new THREE.MeshBasicNodeMaterial(), 1, true)
      m.side = THREE.BackSide
      m.blending = THREE.AdditiveBlending
      const d = t.normalize(t.positionWorld.sub(u.cam))
      const b0 = t.dot(u.cam, d)
      const cl = u.cam.sub(d.mul(b0))
      const r = t.length(cl)
      const h = t.max(r.sub(1), 0)
      const lit = t
        .smoothstep(-0.5, 0.45, t.dot(t.normalize(cl), u.sun))
        .mul(0.72)
        .add(0.28)
      const ahead = t.step(b0, 0.0)
      const a = t
        .exp(h.mul(-58))
        .mul(0.95)
        .add(t.exp(h.mul(-17)).mul(0.34))
        .mul(lit)
        .mul(ahead)
        .mul(t.oneMinus(t.smoothstep(0.06, 0.18, h)))
        .mul(t.smoothstep(0.998, 1.0005, r))
      m.colorNode = t
        .mix(t.vec3(0.2, 0.5, 0.95), t.vec3(0.62, 0.86, 1), t.exp(h.mul(-90)))
        .mul(a)
        .mul(t.oneMinus(u.grim.mul(0.55)))
      m.opacityNode = t.float(1)
      put(new THREE.Mesh(g, m), 1)
    }
    const day = (uv: any) => t.texture(x.day, uv).rgb,
      lum = (c: any) => t.dot(c, t.vec3(0.3, 0.55, 0.15))
    // the sea: photographs from orbit, a chart from close up
    {
      const g = new THREE.SphereGeometry(1, 168, 84)
      const m = flat(new THREE.MeshBasicNodeMaterial(), 2)
      const uv = t.uv()
      const dp = t.texture(x.depth, uv).r
      const step = t.floor(dp.mul(11).add(0.5)).div(11)
      const deep = t.smoothstep(0.02, 1, t.mix(dp, step, 0.72))
      const ph = day(uv)
      const sat = t
        .mix(t.vec3(0.03, 0.115, 0.215), t.vec3(0.012, 0.026, 0.085), t.smoothstep(0.02, 0.62, dp))
        .add(t.min(ph, t.vec3(0.55, 0.62, 0.7)).mul(t.vec3(0.1, 0.17, 0.27)))
      const chart = t.mix(t.vec3(0.118, 0.292, 0.318), t.vec3(0.038, 0.118, 0.152), deep)
      const night = t.mix(t.float(0.62), t.float(1.12), dayK)
      let c = t.mix(sat.mul(t.mix(night, 1, u.near.mul(0.4))), chart.mul(t.mix(t.float(0.8), t.float(1), dayK)), u.near)
      const glint = t
        .pow(t.max(t.dot(P, t.normalize(u.sun.add(V3))), 0), 150)
        .mul(dayK)
        .mul(t.oneMinus(u.near))
        .mul(0.2)
      c = c.add(t.vec3(0.7, 0.85, 1).mul(glint))
      c = c.add(
        t
          .vec3(0.16, 0.42, 0.8)
          .mul(t.pow(rim, 3.2))
          .mul(t.mix(0.75, 0.3, u.near))
          .mul(dayK.mul(0.6).add(0.4)),
      )
      m.colorNode = t.mix(c, c.mul(t.vec3(0.35, 0.4, 0.5)), u.grim)
      put(new THREE.Mesh(g, m), 2)
    }
    const lights = (uv: any) => {
      const n = t.texture(x.night, uv).r
      const off = t.texture(this.dark, uv).r
      const k = t.mix(t.oneMinus(dayK), t.float(1), t.max(u.near.mul(0.72), u.grim))
      return t
        .vec3(1, 0.7, 0.36)
        .mul(t.pow(t.smoothstep(0.16, 1, n), 1.25))
        .mul(k)
        .mul(t.oneMinus(off))
        .mul(t.oneMinus(u.lost.mul(0.35)))
        .mul(1.15)
    }
    // the land, tinted by who owns it
    const ground = (uv: any, tint: any) => {
      const d = day(uv)
      const l = lum(d)
      const re = t.texture(x.relief, uv).r
      const sat = t
        .mix(d, t.vec3(l, l, l), 0.12)
        .mul(1.12)
        .add(re.mul(0.06))
      const table = t.mix(
        t.vec3(0.075, 0.108, 0.13),
        t.vec3(0.18, 0.205, 0.2),
        t.smoothstep(0.08, 0.75, l.add(re.mul(0.5))),
      )
      let base = t.mix(sat.mul(0.86), table, u.near.mul(0.86))
      base = t.mix(base.mul(t.mix(t.float(0.66), t.float(1.05), dayK)), base, u.near.mul(0.7))
      // ice is white already: tinted at full strength it glows like a sign
      const li = l.min(0.5)
      const lit = t.mix(li.mul(1.35).add(0.24), li.mul(0.7).add(re.mul(0.4)).add(0.17), u.near)
      const col = tint.rgb.mul(lit)
      let c = t.mix(base, col, tint.a.mul(t.mix(t.float(1), t.float(0.72), u.near)))
      c = c.add(t.vec3(0.14, 0.38, 0.72).mul(t.pow(rim, 3)).mul(0.55))
      c = t.mix(c, c.mul(t.vec3(0.28, 0.34, 0.45)), u.grim)
      return c.add(lights(uv))
    }
    {
      const m = flat(new THREE.MeshBasicNodeMaterial(), 3, true)
      m.side = THREE.DoubleSide
      const own = t.attribute('own', 'float')
      const tint = t.texture(this.tintTex, t.vec2(own.add(0.5).div(256), 0.5))
      m.colorNode = ground(t.uv(), tint)
      m.opacityNode = seen
      this.near = tiles(fill, fill.index!.array as Uint32Array)
      this.far = tiles(...thin(fill, 0.15))
      for (const c of [...this.near, ...this.far]) {
        c.o.material = m
        c.o.renderOrder = 3
        S.add(c.o)
      }
    }
    {
      const m = flat(new THREE.MeshBasicNodeMaterial(), 4, true)
      m.side = THREE.DoubleSide
      const s = t.screenCoordinate
      const st = t.smoothstep(0.42, 0.58, t.abs(t.fract(s.x.add(s.y).div(9)).sub(0.5)).mul(2))
      m.colorNode = t.mix(ground(t.uv(), t.vec4(0.5, 0.5, 0.5, 0.35)), t.vec3(0.72, 0.68, 0.58), st.mul(0.35))
      m.opacityNode = seen
      this.hatch = put(new THREE.Mesh(disp, m), 4)
    }
    // coasts and borders
    const ln = (g: THREE.BufferGeometry) => {
      const m = flat(new THREE.LineBasicNodeMaterial(), 5, true)
      const k = t.attribute('kind', 'float')
      m.colorNode = t.mix(t.vec3(0.8, 0.88, 0.9), t.vec3(0.86, 0.84, 0.78), k)
      m.opacityNode = t
        .smoothstep(1.0, 1.004, t.dot(P, u.cam))
        .mul(t.mix(t.float(0.62), t.float(0.46), k))
        .mul(t.oneMinus(u.grim.mul(0.45)))
        .mul(u.lines)
      return put(new THREE.LineSegments(g, m), 5)
    }
    this.coarse = ln(lc)
    this.fine = ln(lf)
    {
      const g = new THREE.SphereGeometry(1.004, 128, 64)
      const m = flat(new THREE.MeshBasicNodeMaterial(), 6, true)
      const uv = t.uv().add(t.vec2(u.time.mul(0.00035), 0))
      const c = t.texture(x.cloud, uv).r
      m.colorNode = t.vec3(0.86, 0.92, 1).mul(dayK.mul(0.85).add(0.1))
      m.opacityNode = t.smoothstep(0.35, 1, c).mul(0.26).mul(t.oneMinus(u.near)).mul(t.oneMinus(u.grim))
      this.clouds = put(new THREE.Mesh(g, m), 6)
    }
  }
  tinted() {
    this.tintTex.needsUpdate = true
  }
  /** put out the lights around the cities that are gone */
  lightsOut(cs: { p: [number, number]; km: number }[]) {
    const c = this.dctx
    c.fillStyle = '#000'
    c.fillRect(0, 0, 1024, 512)
    for (const { p, km } of cs)
      for (const w of [-1024, 0, 1024]) {
        const x = ((p[1] + 180) / 360) * 1024 + w,
          y = ((90 - p[0]) / 180) * 512,
          r = (km / 111) * (512 / 180)
        const g = c.createRadialGradient(0, 0, 0, 0, 0, r)
        g.addColorStop(0, '#fff')
        g.addColorStop(0.65, '#fff')
        g.addColorStop(1, 'rgba(255,255,255,0)')
        c.save()
        c.translate(x, y)
        c.scale(1 / Math.max(0.2, Math.cos(p[0] * D)), 1)
        c.fillStyle = g
        c.beginPath()
        c.arc(0, 0, r, 0, 7)
        c.fill()
        c.restore()
      }
    this.dark.needsUpdate = true
  }
  level(h: number, eye: number[]) {
    const d = Math.hypot(...eye)
    const edge = Math.acos(1 / d)
    const vis = (T: Tile[], on: boolean) => {
      for (const c of T)
        c.o.visible =
          on &&
          Math.acos(Math.max(-1, Math.min(1, (c.v.x * eye[0] + c.v.y * eye[1] + c.v.z * eye[2]) / d))) < edge + c.r
    }
    vis(this.near, h < 5200)
    vis(this.far, h >= 5200)
    const fine = h < 5200
    this.fine.visible = fine
    this.coarse.visible = !fine
    this.clouds.visible = h > 2600
    this.hatch.visible = true
  }
}

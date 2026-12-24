// The camera: a point on the ground, a height, a tilt. Zoom goes to the cursor, drags roll the globe, north stays up.
import { PerspectiveCamera } from 'three/webgpu'
import { R, D, add, clamp, cross, dot, ll, lerp, mul, norm, smooth, vec, type V } from '../geo'
import type { LL } from '../types'
export const FOV = 32,
  NEAR_KM = 22,
  FAR_KM = 20000
export interface Shot {
  la: number
  lo: number
  h: number
  hd: number
  tilt?: number
}
export type Level = 'orbital' | 'theatre' | 'operational' | 'tactical'
export class Cam {
  s: Shot = { la: 40, lo: 10, h: 15000, hd: 0 }
  w = 1
  h = 1
  cam = new PerspectiveCamera(FOV, 1, 0.0004, 60)
  pos: V = [4, 0, 0]
  fwd: V = [-1, 0, 0]
  right: V = [0, 0, 1]
  up: V = [0, 1, 0]
  f = 1
  dx = 0
  back: Shot[] = []
  private from: Shot | null = null
  private to: Shot | null = null
  private t0 = 0
  private dur = 0
  still = false
  vel: [number, number] = [0, 0]
  get level(): Level {
    const h = this.s.h
    return h > 6000 ? 'orbital' : h > 1000 ? 'theatre' : h > 150 ? 'operational' : 'tactical'
  }
  /** near the ground the horizon comes up, so tilt with height */
  tilt(s: Shot) {
    return s.tilt ?? lerp(0, 34, 1 - smooth(300, 5200, s.h))
  }
  size(w: number, h: number) {
    this.w = w
    this.h = h
    this.cam.aspect = w / h
    this.cam.fov = this.fov()
    this.cam.updateProjectionMatrix()
  }
  private fov() {
    return this.w / this.h < 1
      ? Math.min(62, (2 * Math.atan(Math.tan((FOV / 2) * D) / Math.max(0.42, this.w / this.h))) / D)
      : FOV
  }
  solve(s = this.s) {
    const T = vec(s.la, s.lo)
    const n0 = norm([
      -Math.sin(s.la * D) * Math.cos(s.lo * D),
      Math.cos(s.la * D),
      Math.sin(s.la * D) * Math.sin(s.lo * D),
    ])
    const e0 = cross(n0, T)
    const a = s.hd * D
    const n = add(mul(n0, Math.cos(a)), e0, Math.sin(a))
    const t = this.tilt(s) * D
    const k = s.h / R
    const off = add(mul(T, Math.cos(t)), n, -Math.sin(t))
    this.pos = add(T, off, k)
    this.fwd = mul(off, -1)
    this.right = norm(cross(this.fwd, n))
    this.up = cross(this.right, this.fwd)
    this.f = this.h / 2 / Math.tan((this.fov() / 2) * D)
    const c = this.cam
    c.position.set(...this.pos)
    c.up.set(...this.up)
    c.lookAt(...add(this.pos, this.fwd))
    const alt = Math.hypot(...this.pos) - 1
    c.near = Math.max(alt * 0.15, 2e-5)
    c.far = 60
    c.updateProjectionMatrix()
    c.updateMatrixWorld()
  }
  /** screen position of a point `km` above the ground, or null when the Earth is in the way */
  at(p: V, km = 0, any = false): [number, number, number] | null {
    const q = km ? mul(p, 1 + km / R) : p
    const r = add(q, this.pos, -1)
    const z = dot(r, this.fwd)
    if (z <= 1e-6) return null
    if (!any) {
      const cp = dot(p, this.pos)
      if (km <= 0) {
        if (cp < 1.0002) return null
      } else {
        const L = Math.hypot(...r),
          d = mul(r, 1 / L)
        const b = dot(this.pos, d)
        const c = dot(this.pos, this.pos) - 1
        const q2 = b * b - c
        if (q2 > 0 && b < 0 && -b - Math.sqrt(q2) < L - 1e-4) return null
      }
    }
    return [this.w / 2 + (dot(r, this.right) / z) * this.f, this.h / 2 - (dot(r, this.up) / z) * this.f, z]
  }
  ray(x: number, y: number): V {
    return norm(add(add(this.fwd, this.right, (x - this.w / 2) / this.f), this.up, -(y - this.h / 2) / this.f))
  }
  pick(x: number, y: number): LL | null {
    const d = this.ray(x, y)
    const b = dot(this.pos, d)
    const c = dot(this.pos, this.pos) - 1
    const q = b * b - c
    if (q < 0) return null
    const t = -b - Math.sqrt(q)
    return t < 0 ? null : ll(add(this.pos, d, t))
  }
  private keep(s: Shot) {
    s.la = clamp(s.la, -84, 84)
    s.lo = ((((s.lo + 180) % 360) + 360) % 360) - 180
    s.h = clamp(s.h, NEAR_KM, FAR_KM)
  }
  /** move so that `g` sits under the cursor */
  hold(g: LL, x: number, y: number) {
    for (let i = 0; i < 3; i++) {
      const p = this.pick(x, y)
      if (!p) return
      let dl = g[1] - p[1]
      if (dl > 180) dl -= 360
      if (dl < -180) dl += 360
      this.s.la += clamp(g[0] - p[0], -25, 25)
      this.s.lo += clamp(dl, -40, 40)
      this.keep(this.s)
      this.solve()
    }
  }
  stop() {
    this.to = null
  }
  zoom(k: number, x: number, y: number) {
    this.to = null
    const g = this.pick(x, y)
    this.s = { ...this.s, h: this.s.h * k, tilt: undefined }
    this.keep(this.s)
    this.solve()
    if (g) {
      const la = this.s.la,
        lo = this.s.lo
      this.hold(g, x, y)
      if (this.s.h > 9000) {
        this.s.la = lerp(la, this.s.la, 0.5)
        let d = this.s.lo - lo
        if (d > 180) d -= 360
        if (d < -180) d += 360
        this.s.lo = lo + d * 0.5
        this.solve()
      }
    }
  }
  spin(dx: number, dy: number) {
    const k = this.s.h / R / this.f / D
    const c = Math.max(0.15, Math.cos(this.s.la * D))
    const a = this.s.hd * D
    const x = dx * Math.cos(a) - dy * Math.sin(a),
      y = dx * Math.sin(a) + dy * Math.cos(a)
    this.s.lo -= (x * k) / c
    this.s.la += y * k
    this.keep(this.s)
  }
  turn(d: number, t: number) {
    this.s.hd += d
    this.s.tilt = clamp(this.tilt(this.s) + t, 0, 68)
  }
  fly(to: Partial<Shot>, ms = 850, remember = true) {
    if (remember) {
      this.back.push({ ...this.s })
      if (this.back.length > 20) this.back.shift()
    }
    const n = { ...this.s, hd: 0, tilt: undefined, ...to }
    this.keep(n)
    if (this.still || ms <= 0) {
      this.s = n
      this.to = null
      return
    }
    this.from = { ...this.s }
    this.to = n
    this.t0 = performance.now()
    this.dur = ms
    this.vel = [0, 0]
  }
  home() {
    const s = this.back.pop()
    if (s) this.fly(s, 700, false)
  }
  get flying() {
    return !!this.to
  }
  step(now: number) {
    if (this.to && this.from) {
      const t = clamp((now - this.t0) / this.dur, 0, 1),
        e = t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2
      const a = this.from,
        b = this.to
      let d = b.lo - a.lo
      if (d > 180) d -= 360
      if (d < -180) d += 360
      const far = Math.hypot(b.la - a.la, d * Math.cos(a.la * D)) / 90
      const hop = 1 + Math.sin(Math.PI * t) * Math.min(1.2, far * 1.6) * clamp(4000 / Math.max(a.h, b.h, 800), 0, 1)
      let dh = b.hd - a.hd
      if (dh > 180) dh -= 360
      if (dh < -180) dh += 360
      this.s = {
        la: lerp(a.la, b.la, e),
        lo: a.lo + d * e,
        h: Math.exp(lerp(Math.log(a.h), Math.log(b.h), e)) * hop,
        hd: a.hd + dh * e,
        tilt: a.tilt !== undefined || b.tilt !== undefined ? lerp(this.tilt(a), this.tilt(b), e) : undefined,
      }
      this.keep(this.s)
      if (t >= 1) {
        this.s = { ...b }
        this.to = null
      }
    } else if (this.vel[0] || this.vel[1]) {
      this.spin(...this.vel)
      this.vel = [this.vel[0] * 0.92, this.vel[1] * 0.92]
      if (Math.hypot(...this.vel) < 0.15) this.vel = [0, 0]
    }
    this.solve()
  }
}

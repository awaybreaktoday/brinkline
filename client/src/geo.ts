import type { LL } from './types'
export const R = 6371,
  D = Math.PI / 180
export type V = [number, number, number]
/** unit vector, y up, longitude 0 on +x */
export const vec = (la: number, lo: number): V => {
  const c = Math.cos(la * D)
  return [c * Math.cos(lo * D), Math.sin(la * D), -c * Math.sin(lo * D)]
}
export const v = (p: LL): V => vec(p[0], p[1])
export const ll = (a: V): LL => {
  const l = Math.hypot(...a)
  return [Math.asin(Math.max(-1, Math.min(1, a[1] / l))) / D, Math.atan2(-a[2], a[0]) / D]
}
export const dot = (a: V, b: V) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
export const cross = (a: V, b: V): V => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
]
export const add = (a: V, b: V, k = 1): V => [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
export const mul = (a: V, k: number): V => [a[0] * k, a[1] * k, a[2] * k]
export const norm = (a: V): V => {
  const l = Math.hypot(...a) || 1
  return [a[0] / l, a[1] / l, a[2] / l]
}
export const km = (a: LL, b: LL) => {
  const x = v(a),
    y = v(b)
  return 2 * Math.asin(Math.min(1, Math.hypot(x[0] - y[0], x[1] - y[1], x[2] - y[2]) / 2)) * R
}
export const slerp = (a: V, b: V, t: number): V => {
  const w = Math.acos(Math.max(-1, Math.min(1, dot(a, b))))
  if (w < 1e-6) return b
  const s = Math.sin(w)
  return add(mul(a, Math.sin((1 - t) * w) / s), b, Math.sin(t * w) / s)
}
export const dest = (p: LL, brg: number, d: number): LL => {
  const a = d / R,
    la = p[0] * D,
    b = brg * D
  const la2 = Math.asin(Math.sin(la) * Math.cos(a) + Math.cos(la) * Math.sin(a) * Math.cos(b))
  return [
    la2 / D,
    p[1] + Math.atan2(Math.sin(b) * Math.sin(a) * Math.cos(la), Math.cos(a) - Math.sin(la) * Math.sin(la2)) / D,
  ]
}
export const lerp = (a: number, b: number, t: number) => a + (b - a) * t
export const clamp = (x: number, a: number, b: number) => Math.max(a, Math.min(b, x))
export const smooth = (a: number, b: number, x: number) => {
  const t = clamp((x - a) / (b - a), 0, 1)
  return t * t * (3 - 2 * t)
}
/** height in km at fraction f of a minimum-energy arc whose top is ap */
export const lob = (f: number, ap: number) => ap * 4 * f * (1 - f) * (1 + 0.35 * (1 - 4 * (f - 0.5) ** 2) * 0)
/** where the sun stands on 24 December at t milliseconds past midnight UTC */
export const sun = (t: number): V => vec(-23.4, 180 - ((t / 86400000) % 1) * 360)

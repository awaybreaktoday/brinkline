// Every icon is a shape first and a colour second: circles are friends, diamonds are rivals, squares are neither.
type X = CanvasRenderingContext2D
const P: Record<string, string> = {
  ship: 'M-9 1H9L7 6H-7ZM-5 1V-3H-1V-7H1V-3H5V1Z',
  sub: 'M-9 1.5C-9-1.5-7-2-5-2H-1V-5H3V-2H5C8-2 10 0 10 1.5S8 5 5 5H-5C-7 5-9 4.500-9 1.500Z',
  fighter: 'M0-9 2-3 9 4V6L2 4 1 7 3 9H-3L-1 7-2 4-9 6V4L-2-3Z',
  bomber:
    'M0-9C1.500-9 1.800-6 1.800-3L10 3V5L1.800 3 1.300 7 4 9V10H-4V9L-1.300 7-1.800 3-10 5V3L-1.800-3C-1.800-6-1.500-9 0-9Z',
  missile: 'M0-9C2-6 2.500-3 2.500 0V4L5 8H-5L-2.500 4V0C-2.500-3-2-6 0-9Z',
  port: 'M-1-8H1V-5H4V-3H1V4C4 3.500 6 2 6.500 0L8.500 1C7 5 4 7 0 7.500-4 7-7 5-8.500 1L-6.500 0C-6 2-4 3.500-1 4V-3H-4V-5H-1Z',
  air: 'M0-8 1.500-2 8 2V4L1.500 2 1 6 3 8H-3L-1 6-1.500 2-8 4V2L-1.500-2Z',
  radar: 'M-7-4C-6 1-1 6 4 6L-1 1 3-3 1.500-4.500-2.500-0.500ZM-2 6H2V8H-2Z',
  silo: 'M0-8 3-3V5H-3V-3ZM-6 6H6V8H-6Z',
}
const cache = new Map<string, Path2D>()
export const glyph = (k: string) => {
  let p = cache.get(k)
  if (!p) cache.set(k, (p = new Path2D(P[k] ?? P.ship)))
  return p
}
export const svg = (k: string, size = 18) =>
  `<svg viewBox="-11 -11 22 22" width="${size}" height="${size}" aria-hidden="true"><path d="${P[k] ?? P.ship}" fill="currentColor"/></svg>`
export function frame(c: X, x: number, y: number, r: number, s: 'circle' | 'diamond' | 'square') {
  c.beginPath()
  if (s === 'circle') c.arc(x, y, r, 0, 6.2832)
  else if (s === 'diamond') {
    const q = r * 1.25
    c.moveTo(x, y - q)
    c.lineTo(x + q, y)
    c.lineTo(x, y + q)
    c.lineTo(x - q, y)
    c.closePath()
  } else c.rect(x - r * 0.88, y - r * 0.88, r * 1.76, r * 1.76)
}
export function badge(
  c: X,
  x: number,
  y: number,
  r: number,
  s: 'circle' | 'diamond' | 'square',
  k: string | null,
  col: string,
  o: { on?: boolean; faint?: number; rot?: number; fill?: string } = {},
) {
  c.save()
  c.globalAlpha *= o.faint ?? 1
  frame(c, x, y, r, s)
  c.fillStyle = o.on ? col : (o.fill ?? 'rgba(5,14,22,.86)')
  c.fill()
  c.lineWidth = o.on ? 2.6 : 1.7
  c.strokeStyle = col
  c.stroke()
  if (o.on) {
    frame(c, x, y, r + 4, s)
    c.lineWidth = 1.2
    c.stroke()
  }
  c.fillStyle = o.on ? '#05121d' : col
  if (k === '?') {
    c.font = `600 ${r * 1.35}px "Barlow Condensed", sans-serif`
    c.textAlign = 'center'
    c.textBaseline = 'middle'
    c.fillText('?', x, y + 0.5)
  } else if (k) {
    c.translate(x, y)
    if (o.rot !== undefined) c.rotate(o.rot)
    const z = (r / 15) * 1.02
    c.scale(z, z)
    c.fill(glyph(k))
  }
  c.restore()
}

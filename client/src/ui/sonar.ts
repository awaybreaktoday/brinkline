// The sea from the side: why you can hear some submarines and not the one below you.
import { G, C, name, uname } from '../state'
import { km } from '../geo'
import { btn, html, paint } from './dom'
const F = '"Barlow Condensed", sans-serif'
export class SonarView {
  el = document.createElement('div')
  private cv = document.createElement('canvas')
  private hd = document.createElement('header')
  unit = -1
  constructor() {
    this.el.id = 'sonar'
    this.el.className = 'full'
    this.el.append(this.cv, this.hd)
  }
  open(u: number) {
    this.unit = u
    document.body.append(this.el)
    this.cv.setAttribute('role', 'img')
  }
  close() {
    this.unit = -1
    this.el.remove()
  }
  draw(now: number, w: number, h: number, dpr: number) {
    const v = G.v
    const u = v?.units.find((q) => q.id === this.unit)
    if (!v || !u) {
      if (this.unit >= 0) {
        this.close()
        G.shown = 'map'
      }
      return
    }
    const sub = u.c === 'sub'
    const slow = sub ? (u.kn ?? 5) <= 5 : true
    const arr = !!u.arr
    const deepSea = (u.dp ?? 0) >= 6
    const storm = v.storms.some((s) => km(s.p, u.p) < s.km)
    this.cv.setAttribute('aria-label', `Sound paths from ${uname(u)}`)
    paint(
      this.hd,
      html`<div><h1>What your sonar can hear</h1><div class="dim">${uname(u)}. ${storm ? 'A storm halves every range.' : deepSea ? 'Deep water: sound comes back up about 55 km out.' : 'Too shallow for sound to come back up.'}</div></div><div class="btns">${sub ? html`${btn('Drift and listen', 'order', { do: 'sub', unit: u.id, knots: 5, deep: u.deep }, { cls: slow ? 'main' : '' })}${btn(u.deep ? 'Come above the layer' : 'Go below the layer', 'order', { do: 'sub', unit: u.id, knots: u.kn, deep: !u.deep })}` : btn(arr ? 'Raise the array' : 'Lower the array', 'order', { do: 'array', unit: u.id, out: !arr }, { cls: arr ? 'main' : '' })}${btn('Ping', 'order', { do: 'ping', unit: u.id })}${btn('Back to the map', 'map', null, { key: 'Esc' })}</div>`,
    )
    const c = this.cv.getContext('2d')!
    if (this.cv.width !== Math.round(w * dpr) || this.cv.height !== Math.round(h * dpr)) {
      this.cv.width = Math.round(w * dpr)
      this.cv.height = Math.round(h * dpr)
    }
    c.setTransform(dpr, 0, 0, dpr, 0, 0)
    const T = G.set.text
    const sea = h * 0.235,
      floor = h * 0.94,
      layer = sea + (floor - sea) * 0.2
    const x0 = w * 0.115,
      X = (k: number) => x0 + (k / 62) * (w * 0.87 - x0 + w * 0.02)
    const sky = c.createLinearGradient(0, 0, 0, sea)
    sky.addColorStop(0, '#0d1820')
    sky.addColorStop(1, '#33424a')
    c.fillStyle = sky
    c.fillRect(0, 0, w, sea + 8)
    const g = c.createLinearGradient(0, sea, 0, floor)
    g.addColorStop(0, '#22747a')
    g.addColorStop(0.14, '#175159')
    g.addColorStop(0.55, '#0c3038')
    g.addColorStop(1, '#06171d')
    c.fillStyle = g
    c.beginPath()
    c.moveTo(0, sea)
    for (let x = 0; x <= w + 12; x += 12) c.lineTo(x, sea + Math.sin(x / 47 + (G.set.motion ? now / 900 : 0)) * 3)
    c.lineTo(w, h)
    c.lineTo(0, h)
    c.fill()
    const label = (
      s: string,
      x: number,
      y: number,
      z: number,
      col: string,
      al: CanvasTextAlign = 'center',
      wt = 600,
    ) => {
      c.font = `${wt} ${z * T}px ${F}`
      c.textAlign = al
      c.fillStyle = col
      c.strokeStyle = 'rgba(4,14,18,.75)'
      c.lineWidth = 3
      c.lineJoin = 'round'
      c.strokeText(s, x, y)
      c.fillText(s, x, y)
    }
    // the quiet place under the layer
    c.save()
    c.beginPath()
    c.rect(0, layer, w, floor - layer)
    c.clip()
    const sh = c.createRadialGradient(X(29), layer, 10, X(29), layer, (X(29) - X(12)) * 1.05)
    sh.addColorStop(0, 'rgba(2,8,11,.86)')
    sh.addColorStop(0.8, 'rgba(2,8,11,.62)')
    sh.addColorStop(1, 'rgba(2,8,11,0)')
    c.fillStyle = sh
    c.fillRect(0, layer, w, floor - layer)
    c.restore()
    const srcDeep = sub ? !!u.deep : arr
    const sy = srcDeep ? layer + (floor - layer) * 0.12 : sea + (layer - sea) * 0.35
    const f = storm ? 0.5 : 1
    const near = (sub ? 16 : 15) * f
    const flow = G.set.motion ? (now / 40) % 26 : 0
    // trapped between the surface and the layer
    if (!srcDeep)
      for (let i = 0; i < 7; i++) {
        c.strokeStyle = `rgba(111,224,208,${0.62 - i * 0.05})`
        c.lineWidth = 1.4
        c.beginPath()
        for (let k = 0; k <= near; k += 0.2) {
          const y = (sea + layer) / 2 + Math.cos((k / near) * (13 + i * 2.2) + i) * (layer - sea) * (0.2 + i * 0.035)
          if (k) c.lineTo(X(k), y)
          else c.moveTo(X(k), y)
        }
        c.stroke()
      }
    // from below the layer it spreads through the deep water, bending down off the layer and up off the floor
    else {
      const g = c.createLinearGradient(X(0), 0, X(34 * f), 0)
      g.addColorStop(0, 'rgba(111,224,208,.7)')
      g.addColorStop(0.75, 'rgba(111,224,208,.4)')
      g.addColorStop(1, 'rgba(111,224,208,0)')
      c.strokeStyle = g
      c.lineWidth = 1.4
      const H2 = floor - layer - 10
      for (let i = 0; i < 9; i++) {
        let y = sy,
          vy = (-0.05 + i * 0.05) * H2 * 0.13
        c.beginPath()
        c.moveTo(X(0), y)
        for (let k = 0.4; k <= 34 * f; k += 0.4) {
          y += vy * 0.4
          vy += H2 * 0.0011 * (0.5 - (y - layer) / H2)
          if (y > floor - 6) {
            y = floor - 6
            vy = -Math.abs(vy) * 0.9
          }
          if (y < layer + 4) {
            y = layer + 4
            vy = Math.abs(vy)
          }
          c.lineTo(X(k), y)
        }
        c.stroke()
      }
    }
    if (deepSea && !storm) {
      for (let i = 0; i < 11; i++) {
        const bot = layer + (floor - layer) * (0.66 + i * 0.029)
        const end = 52 + i * 0.75
        c.strokeStyle = `rgba(111,224,208,${0.26 + i * 0.045})`
        c.lineWidth = 1.4
        c.setLineDash(i === 6 ? [18, 8] : [])
        c.lineDashOffset = -flow
        c.beginPath()
        c.moveTo(X(0), sy)
        c.bezierCurveTo(
          X(11 + i * 0.4),
          layer + (bot - layer) * 1.22,
          X(end - 14 - i * 0.2),
          layer + (bot - layer) * 1.42,
          X(end),
          sea + 14 + (10 - i) * 2.4,
        )
        c.stroke()
      }
      c.setLineDash([])
      label('Sound bends down, then up again', X(29), floor - 16, 17, C.teal, 'center', 500)
    }
    c.setLineDash([9, 7])
    c.strokeStyle = C.gold
    c.lineWidth = 1.7
    c.beginPath()
    c.moveTo(0, layer)
    c.lineTo(w, layer)
    c.stroke()
    c.setLineDash([])
    label('Bottom of the warm layer', X(17), layer - 9, 16, C.gold, 'left', 500)
    c.fillStyle = '#040d11'
    c.strokeStyle = 'rgba(200,225,225,.3)'
    c.lineWidth = 1
    c.beginPath()
    c.moveTo(0, h)
    for (let x = 0; x <= w + 22; x += 22) c.lineTo(x, floor + Math.sin(x / 61) * 6 + Math.sin(x / 23) * 3)
    c.lineTo(w, h)
    c.fill()
    c.stroke()
    c.font = `500 ${13 * T}px "JetBrains Mono", monospace`
    c.fillStyle = '#93a5a8'
    c.textAlign = 'center'
    for (let k = 0; k <= 60; k += 10) c.fillText(k === 60 ? '60 km' : String(k), X(k), h - 10)
    const hull = (x: number, y: number, z: number, col: string, ship: boolean) => {
      c.save()
      c.translate(x, y)
      c.scale(z, z)
      c.fillStyle = col
      c.beginPath()
      if (ship) {
        c.moveTo(-42, -8)
        c.lineTo(42, -8)
        c.lineTo(34, 4)
        c.lineTo(-36, 4)
        c.closePath()
        c.rect(-20, -20, 34, 12)
        c.rect(-9, -30, 15, 10)
        c.rect(-3, -46, 2.5, 18)
      } else {
        c.ellipse(0, 0, 40, 9, 0, 0, 7)
        c.moveTo(-12, -7)
        c.lineTo(-9, -21)
        c.lineTo(5, -21)
        c.lineTo(7, -7)
        c.closePath()
        c.moveTo(35, -3)
        c.lineTo(47, -10)
        c.lineTo(47, 10)
        c.lineTo(35, 3)
      }
      c.fill()
      c.restore()
    }
    if (sub) hull(X(0), sy, 0.9, '#9ccdf8', false)
    else hull(X(0), sea + 3, 1, '#9ccdf8', true)
    label(sub ? 'You' : 'Your ship', X(0) + 52, sub ? sy + 6 : sea - 16, 18, C.ink, 'left')
    if (arr) {
      c.strokeStyle = '#9ccdf8'
      c.lineWidth = 1.6
      c.beginPath()
      c.moveTo(X(0) - 34, sea)
      c.quadraticCurveTo(X(0) - 60, layer, X(0) - 14, sy)
      c.stroke()
    }
    // what is really on the plot, at its real range
    const near2 = v.contacts
      .filter((q) => q.c === 'sub' || !q.c)
      .map((q) => ({ q, d: km(q.p, u.p) }))
      .filter((q) => q.d < 62)
      .slice(0, 4)
    if (near2.length)
      for (const { q, d } of near2) {
        const y = q.deep ? layer + (floor - layer) * 0.2 : sea + (layer - sea) * 0.55
        c.strokeStyle = C.rival
        c.lineWidth = 2
        c.beginPath()
        c.arc(X(d), y, 40, 0, 7)
        c.stroke()
        hull(X(d), y, 0.8, C.rival, false)
        label(`Heard at ${Math.round(d)} km`, X(d), y + 66, 17, C.ink)
        label(
          q.o !== undefined ? name(q.o) : `Contact ${String(q.no).padStart(2, '0')}, ${Math.round(q.conf)}%`,
          X(d),
          y + 86,
          15,
          '#b8c4c2',
          'center',
          500,
        )
      }
    else {
      hull(X(29), layer + (floor - layer) * 0.17, 0.85, 'rgba(255,138,61,.75)', false)
      label(srcDeep ? 'Heard here' : 'Not heard here', X(29), layer + (floor - layer) * 0.17 + 42, 18, C.ink)
      label(
        srcDeep ? 'your array is under the layer too' : 'a boat under the warm layer',
        X(29),
        layer + (floor - layer) * 0.17 + 62,
        15,
        '#aebcbb',
        'center',
        500,
      )
      if (deepSea && !storm) {
        label('Heard here', X(55), sea + 62, 18, C.ink)
        label('where sound comes back up', X(55), sea + 82, 15, '#aebcbb', 'center', 500)
      }
    }
  }
}

// Small DOM helpers. Everything interpolated is escaped unless wrapped in raw(), because names and chat come from other people.
import { G, C, sgn, svg, tone, shape, type Hue } from './look'
export class Raw {
  constructor(public s: string) {}
  toString() {
    return this.s
  }
}
export const raw = (s: string) => new Raw(s)
export const esc = (s: unknown) =>
  String(s ?? '').replace(
    /[&<>"']/g,
    (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]!,
  )
export const html = (t: TemplateStringsArray, ...a: unknown[]): Raw =>
  raw(t.reduce((s, x, i) => s + (i ? part(a[i - 1]) : '') + x, ''))
const part = (x: unknown): string =>
  x instanceof Raw ? x.s : Array.isArray(x) ? x.map(part).join('') : x === false || x == null ? '' : esc(x)
export const $ = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector(s) as T
let pressed = false
const late = new Map<HTMLElement, string>()
const last = new WeakMap<HTMLElement, string>()
addEventListener(
  'pointerdown',
  () => {
    pressed = true
  },
  true,
)
const flush = () => {
  pressed = false
  setTimeout(() => {
    if (pressed) return
    for (const [e, s] of late) put(e, s)
    late.clear()
  }, 0)
}
addEventListener('pointerup', flush, true)
addEventListener('pointercancel', flush, true)
/** change what differs and leave the rest alone, so hover, focus, typing and scrolling survive a countdown */
function patch(a: Node, b: Node) {
  const old = [...a.childNodes],
    now = [...b.childNodes]
  let o = 0
  const key = (n: Node | undefined) => (n instanceof HTMLElement ? n.dataset.k || n.id : '') || ''
  for (const n of now) {
    let x: ChildNode | undefined = old[o]
    const k = key(n)
    if (k && key(x) !== k) {
      const at = old.findIndex((q, i) => i > o && key(q) === k)
      if (at > 0) {
        for (; o < at; o++) old[o].remove()
        x = old[o]
      }
    }
    if (!x) {
      a.appendChild(n)
      continue
    }
    if (x.nodeType !== n.nodeType || x.nodeName !== n.nodeName || key(x) !== k) {
      if (!k && key(x) && old.slice(o).length <= now.length - now.indexOf(n) - 1) {
        a.insertBefore(n, x)
        continue
      }
      x.replaceWith(n)
      o++
      continue
    }
    o++
    if (!(x instanceof Element)) {
      if (x.nodeValue !== n.nodeValue) x.nodeValue = n.nodeValue
      continue
    }
    const e = n as Element
    for (const t of [...x.attributes]) if (!e.hasAttribute(t.name)) x.removeAttribute(t.name)
    for (const t of [...e.attributes]) if (x.getAttribute(t.name) !== t.value) x.setAttribute(t.name, t.value)
    if (x instanceof HTMLInputElement) {
      if (x.type === 'checkbox') x.checked = e.hasAttribute('checked')
      else if (document.activeElement !== x && e.hasAttribute('value')) x.value = e.getAttribute('value')!
    } else if (x instanceof SVGElement) {
      if (x.innerHTML !== e.innerHTML) x.innerHTML = e.innerHTML
    } else patch(x, e)
    if (x instanceof HTMLSelectElement && document.activeElement !== x) {
      const i = [...x.options].findIndex((q) => q.hasAttribute('selected'))
      if (i >= 0) x.selectedIndex = i
    }
  }
  for (; o < old.length; o++) old[o].remove()
}
function put(el: HTMLElement, s: string) {
  if (last.get(el) === s) return
  last.set(el, s)
  const ends = [...el.querySelectorAll<HTMLElement>('[data-scroll^="chat"]')].filter(
    (e) => e.scrollHeight - e.clientHeight - e.scrollTop < 8,
  )
  const t = document.createElement('template')
  t.innerHTML = s
  patch(el, t.content)
  for (const e of ends) e.scrollTop = 1e6
}
/** draw a region, but never under a finger that is still pressing one of its buttons */
export function paint(el: HTMLElement, s: Raw | '') {
  const x = String(s)
  if (pressed && el.innerHTML && last.get(el) !== x) late.set(el, x)
  else {
    late.delete(el)
    put(el, x)
  }
}
export const act = (name: string, arg: unknown = null) =>
  raw(`data-act="${esc(name)}" data-arg="${esc(JSON.stringify(arg))}" data-k="${esc(name + JSON.stringify(arg))}"`)
export const btn = (
  label: string,
  name: string,
  arg: unknown = null,
  o: { cls?: string; note?: string; off?: boolean | string; key?: string } = {},
) =>
  html`<button class="${o.cls ?? ''}" ${o.off ? raw(`aria-disabled="true" title="${esc(typeof o.off === 'string' ? o.off : '')}"`) : ''} ${act(name, arg)}>${label}${o.note ? html`<small>${o.note}</small>` : ''}${o.key ? html`<kbd>${o.key}</kbd>` : ''}</button>`
export const icon = (k: string, n = 18) => raw(svg(k, n))
export const pip = (b: number, h = 10): Raw => {
  const s = shape(b)
  const c = tone(b)
  return raw(`<i class="pip ${s}" style="--c:${c};--s:${h}px"></i>`)
}
export const pts = (n: number) => html`<b class="pts ${n > 0 ? 'up' : n < 0 ? 'down' : ''}">${sgn(n)}</b>`
export const bar = (f: number, col = C.ink, o: { mark?: number; h?: number } = {}) =>
  raw(
    `<div class="bar" style="--f:${Math.round(Math.max(0, Math.min(1, f)) * 1000) / 10}%;--c:${col};--h:${o.h ?? 6}px">${o.mark !== undefined ? `<i style="left:${o.mark * 100}%"></i>` : ''}</div>`,
  )
/** the friendship ruler, from enemy to ally, with a mark at the score */
export const ruler = (s: number) =>
  raw(
    `<div class="ruler" role="img" aria-label="Score ${s} on a scale from minus 100 to 100"><i style="left:${(s + 100) / 2}%"></i></div>`,
  )
export const tones: Record<string, Hue> = { red: 'red', orange: 'orange', blue: 'blue', grey: 'grey' }
export { G }

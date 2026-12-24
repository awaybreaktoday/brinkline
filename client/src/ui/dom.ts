// Small DOM helpers. Everything interpolated is escaped unless wrapped in raw(), because names and chat come from other people.
import { G, C, sgn, svg, tone, shape, type Hue } from './look'
export class Raw { constructor(public s: string) {} toString() { return this.s } }
export const raw = (s: string) => new Raw(s)
export const esc = (s: unknown) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]!)
export const html = (t: TemplateStringsArray, ...a: unknown[]): Raw => raw(t.reduce((s, x, i) => s + (i ? part(a[i - 1]) : '') + x, ''))
const part = (x: unknown): string => (x instanceof Raw ? x.s : Array.isArray(x) ? x.map(part).join('') : x === false || x == null ? '' : esc(x))
export const $ = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector(s) as T
let pressed = false; const late = new Map<HTMLElement, string>(); const last = new WeakMap<HTMLElement, string>()
addEventListener('pointerdown', () => { pressed = true }, true)
const flush = () => { pressed = false; setTimeout(() => { if (pressed) return; for (const [e, s] of late) put(e, s); late.clear() }, 0) }
addEventListener('pointerup', flush, true); addEventListener('pointercancel', flush, true)
function put(el: HTMLElement, s: string) {
  if (last.get(el) === s) return; last.set(el, s); const f = document.activeElement as HTMLElement | null; const key = f && el.contains(f) ? f.dataset.k || f.id : ''; const v = f instanceof HTMLInputElement ? { v: f.value, a: f.selectionStart, b: f.selectionEnd } : null; const sc = [...el.querySelectorAll<HTMLElement>('[data-scroll]')].map((e) => [e.dataset.scroll!, e.scrollTop, e.scrollHeight - e.clientHeight - e.scrollTop < 8] as const); const top = el.scrollTop
  el.innerHTML = s; el.scrollTop = top
  for (const [k, y, end] of sc) { const e = el.querySelector<HTMLElement>(`[data-scroll="${k}"]`); if (e) e.scrollTop = end && k.startsWith('chat') ? 1e6 : y }
  if (key) { const n = el.querySelector<HTMLElement>(`[data-k="${CSS.escape(key)}"], #${CSS.escape(key)}`); if (n) { n.focus({ preventScroll: true }); if (v && n instanceof HTMLInputElement) { n.value = v.v; try { n.setSelectionRange(v.a, v.b) } catch { /* not a text box */ } } } }
}
/** draw a region, but never under a finger that is still pressing one of its buttons */
export function paint(el: HTMLElement, s: Raw | '') { const x = String(s); if (pressed && el.innerHTML && last.get(el) !== x) late.set(el, x); else { late.delete(el); put(el, x) } }
export const act = (name: string, arg: unknown = null) => raw(`data-act="${esc(name)}" data-arg="${esc(JSON.stringify(arg))}" data-k="${esc(name + JSON.stringify(arg))}"`)
export const btn = (label: string, name: string, arg: unknown = null, o: { cls?: string; note?: string; off?: boolean | string; key?: string } = {}) => html`<button class="${o.cls ?? ''}" ${o.off ? raw(`aria-disabled="true" title="${esc(typeof o.off === 'string' ? o.off : '')}"`) : ''} ${act(name, arg)}>${label}${o.note ? html`<small>${o.note}</small>` : ''}${o.key ? html`<kbd>${o.key}</kbd>` : ''}</button>`
export const icon = (k: string, n = 18) => raw(svg(k, n))
export const pip = (b: number, h = 10): Raw => { const s = shape(b); const c = tone(b); return raw(`<i class="pip ${s}" style="--c:${c};--s:${h}px"></i>`) }
export const pts = (n: number) => html`<b class="pts ${n > 0 ? 'up' : n < 0 ? 'down' : ''}">${sgn(n)}</b>`
export const bar = (f: number, col = C.ink, o: { mark?: number; h?: number } = {}) => raw(`<div class="bar" style="--f:${Math.round(Math.max(0, Math.min(1, f)) * 1000) / 10}%;--c:${col};--h:${o.h ?? 6}px">${o.mark !== undefined ? `<i style="left:${o.mark * 100}%"></i>` : ''}</div>`)
/** the friendship ruler, from enemy to ally, with a mark at the score */
export const ruler = (s: number) => raw(`<div class="ruler" role="img" aria-label="Score ${s} on a scale from minus 100 to 100"><i style="left:${(s + 100) / 2}%"></i></div>`)
export const tones: Record<string, Hue> = { red: 'red', orange: 'orange', blue: 'blue', grey: 'grey' }
export { G }

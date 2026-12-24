// The hotline, and the launch screen: the two moments when a leader or a missile fills the room.
import { km } from '../geo'
import { G, name, the, score, sgn, C } from '../state'
import type { Call, Deal, Want } from '../types'
import { act, bar, btn, esc, html, paint, raw, type Raw } from './dom'

/** An invented face, drawn from a number. The same leader always looks the same. */
export function face(look: number, mood: number): string {
  const r = (k: number, n: number) => {
    let x = Math.imul(look + 1, 2654435761) ^ Math.imul(k + 7, 1597334677)
    x ^= x >>> 15
    x = Math.imul(x, 2246822519)
    x ^= x >>> 13
    return (x >>> 0) % n
  }
  const skin = ['#d9a98a', '#c58f6c', '#a46e4c', '#7d4f35', '#5a3726', '#e4bd9f', '#b98058', '#8d5c3f'][r(1, 8)]
  const hair = ['#2a1f1a', '#15110f', '#4a3222', '#6b5842', '#8c8a86', '#c9c6bf', '#5a2d1c', '#382a24'][r(2, 8)]
  const coat = ['#142631', '#1d2a22', '#2b1f2c', '#1b1f33', '#332420', '#222a2e'][r(3, 6)]
  const style = r(4, 6),
    glass = r(5, 4) === 0,
    beard = style < 3 && r(6, 3) === 0,
    w = 60 + r(7, 12),
    brow = r(8, 5) - 2
  const lip = mood > 25 ? 9 : mood < -25 ? -9 : -2
  const shade = 'rgba(20,8,4,.22)'
  const night = r(9, 3)
  const sky = [
    ['#0a2233', '#1d5560', '#3d8c80'],
    ['#111a35', '#2c3c6b', '#7a5a7c'],
    ['#0f1c26', '#27414c', '#5c7078'],
  ][night]
  const cx = 220
  const hairTop =
    style === 0
      ? `M${cx - w - 4} 300Q${cx - w - 8} 196 ${cx} 192Q${cx + w + 8} 196 ${cx + w + 4} 300Q${cx + w - 8} 246 ${cx} 240Q${cx - w + 8} 246 ${cx - w - 4} 300Z`
      : style === 1
        ? `M${cx - w - 2} 282Q${cx - w} 200 ${cx + 8} 194Q${cx + w + 6} 204 ${cx + w + 2} 280Q${cx + w - 10} 240 ${cx + 26} 232Q${cx - 20} 246 ${cx - w - 2} 282Z`
        : style === 2
          ? `M${cx - w} 292L${cx - w - 2} 262Q${cx - w + 6} 250 ${cx - w + 8} 270ZM${cx + w} 292L${cx + w + 2} 262Q${cx + w - 6} 250 ${cx + w - 8} 270Z`
          : style === 3
            ? `M${cx - w - 12} 402Q${cx - w - 26} 196 ${cx} 188Q${cx + w + 26} 196 ${cx + w + 12} 402L${cx + w - 6} 400Q${cx + w + 2} 262 ${cx + 10} 236Q${cx - w - 2} 262 ${cx - w + 6} 400Z`
            : style === 4
              ? `M${cx - w - 6} 310Q${cx - w - 12} 194 ${cx} 188Q${cx + w + 12} 194 ${cx + w + 6} 310Q${cx + w - 4} 250 ${cx} 236Q${cx - w + 4} 250 ${cx - w - 6} 310ZM${cx - 24} 194A26 24 0 1 1 ${cx + 24} 194Z`
              : `M${cx - w - 14} 350Q${cx - w - 24} 184 ${cx} 182Q${cx + w + 24} 184 ${cx + w + 14} 350Q${cx + w + 4} 250 ${cx} 240Q${cx - w - 4} 250 ${cx - w - 14} 350Z`
  const lights = Array.from(
    { length: 26 },
    (_, i) =>
      `<rect x="${40 + ((r(20 + i, 340) + i * 13) % 350)}" y="${360 + r(50 + i, 46)}" width="4" height="4" fill="#ffc46b" opacity="${0.4 + r(80 + i, 6) / 10}"/>`,
  ).join('')
  return `<svg viewBox="0 0 440 600" preserveAspectRatio="xMidYMax slice" aria-hidden="true"><defs><linearGradient id="fs" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${sky[0]}"/><stop offset=".62" stop-color="${sky[1]}"/><stop offset="1" stop-color="${sky[2]}"/></linearGradient><radialGradient id="fl" cx=".92" cy=".78" r=".62"><stop stop-color="#ffb35a" stop-opacity=".55"/><stop offset="1" stop-color="#ffb35a" stop-opacity="0"/></radialGradient></defs><rect width="440" height="600" fill="#1d1511"/><rect x="26" y="84" width="388" height="350" fill="#0d0907"/><rect x="38" y="96" width="364" height="326" fill="url(#fs)"/><path d="M38 330Q110 262 176 316T300 296T402 330V422H38Z" fill="#0c2028" opacity=".8"/><path d="M38 372Q140 330 230 368T402 356V422H38Z" fill="#081419"/>${lights}<path d="M214 96H226V422H214ZM38 250H402V262H38Z" fill="#0d0907"/>
  <path d="M40 610Q48 482 150 456L${cx} 476L290 456Q392 482 400 610Z" fill="${coat}"/><path d="M290 456Q392 482 400 610H330Q340 520 262 470Z" fill="rgba(0,0,0,.25)"/><path d="M168 452L${cx} 540L272 452L256 432H184Z" fill="#e9e2d2"/><path d="M168 452L${cx} 556L196 470ZM272 452L${cx} 556L246 470Z" fill="${coat}" stroke="rgba(0,0,0,.35)"/><path d="M190 388H252V448Q${cx} 486 190 448Z" fill="${skin}"/><path d="M190 404Q${cx} 440 252 398V432Q${cx} 452 190 424Z" fill="${shade}"/>
  <path d="M${cx - w} 268Q${cx - w + 2} 210 ${cx} 208Q${cx + w - 2} 210 ${cx + w} 268L${cx + w - 6} 344Q${cx + w - 20} 404 ${cx} 412Q${cx - w + 20} 404 ${cx - w + 6} 344Z" fill="${skin}"/><path d="M${cx + 14} 210Q${cx + w - 2} 214 ${cx + w} 268L${cx + w - 6} 344Q${cx + w - 20} 404 ${cx} 412Q${cx + 34} 380 ${cx + 32} 312Q${cx + 34} 250 ${cx + 14} 210Z" fill="${shade}"/>${beard ? `<path d="M${cx - w + 6} 334Q${cx - w + 18} 410 ${cx} 420Q${cx + w - 18} 410 ${cx + w - 6} 334Q${cx + 34} 362 ${cx} 358Q${cx - 34} 362 ${cx - w + 6} 334Z" fill="${hair}"/>` : ''}<path d="${hairTop}" fill="${hair}"/>
  <path d="M${cx - 42} ${284 + brow + (mood < -25 ? -3 : 0)}Q${cx - 28} ${276 - brow} ${cx - 13} ${283 + (mood < -25 ? 5 : 0)}M${cx + 13} ${283 + (mood < -25 ? 5 : 0)}Q${cx + 28} ${276 - brow} ${cx + 42} ${284 + brow + (mood < -25 ? -3 : 0)}" stroke="${style === 2 ? '#4a3b32' : hair}" stroke-width="5" fill="none" stroke-linecap="round"/><path d="M${cx - 38} 303Q${cx - 27} ${mood > 25 ? 296 : 309} ${cx - 16} 303M${cx + 16} 303Q${cx + 27} ${mood > 25 ? 296 : 309} ${cx + 38} 303" stroke="#20140f" stroke-width="4" fill="none" stroke-linecap="round"/>${glass ? `<g fill="none" stroke="#1a1a1a" stroke-width="3.500"><rect x="${cx - 46}" y="288" width="36" height="27" rx="7"/><rect x="${cx + 10}" y="288" width="36" height="27" rx="7"/><path d="M${cx - 10} 299H${cx + 10}"/></g>` : ''}<path d="M${cx} 306L${cx - 8} 336Q${cx} 341 ${cx + 7} 336" stroke="rgba(60,25,15,.55)" stroke-width="3.500" fill="none"/><path d="M${cx - 20} 366Q${cx} ${366 + lip} ${cx + 20} 366" stroke="#7a352a" stroke-width="5" fill="none" stroke-linecap="round"/>
  <path d="M${cx + w + 14} 610Q${cx + w + 58} 470 ${cx + w + 26} 384L${cx + w - 4} 392Q${cx + w - 6} 480 ${cx + w - 40} 610Z" fill="${coat}"/><path d="M${cx + w - 14} 272Q${cx + w + 14} 258 ${cx + w + 24} 286L${cx + w + 12} 356Q${cx + w - 6} 372 ${cx + w - 22} 358L${cx + w - 14} 336L${cx + w - 6} 300Z" fill="#101010"/><path d="M${cx + w - 12} 330Q${cx + w + 24} 312 ${cx + w + 30} 344Q${cx + w + 32} 384 ${cx + w + 8} 394Q${cx + w - 14} 386 ${cx + w - 12} 330Z" fill="${skin}"/><path d="M${cx + w - 8} 346H${cx + w + 14}M${cx + w - 8} 360H${cx + w + 14}" stroke="${shade}" stroke-width="3"/><rect width="440" height="600" fill="url(#fl)"/></svg>`
}

export const D: {
  deal: Deal
  to: number
  pct: number | null
  sure: number
  reasons: string[]
  short: boolean
  blocker: string | null
} = {
  deal: { aid: 0, apology: false, radar: false, intel: false, let_base: false, want: [] },
  to: -1,
  pct: null,
  sure: 60,
  reasons: [],
  short: false,
  blocker: null,
}
export const wants = (k: Want['k']) => D.deal.want.some((w) => w.k === k)
export function fresh(to: number) {
  D.to = to
  D.deal = { aid: 0, apology: false, radar: false, intel: false, let_base: false, want: [] }
  D.pct = null
  D.reasons = []
}
const GET: [Want['k'], string][] = [
  ['port', 'Port lease, ten days'],
  ['release', 'Your interned units'],
  ['radar', 'Their radar picture'],
  ['treaty', 'Defence treaty'],
  ['truce', 'Ceasefire'],
  ['recall', 'Their forces pulled back'],
]
const QUICK: [string, string][] = [
  ['ask_intentions', 'What do you want?'],
  ['ask_launch', 'Is that launch yours?'],
  ['praise', 'Praise them'],
  ['request_support', 'Ask for support'],
  ['threaten', 'Threaten'],
]
export function hotline(c: Call): Raw {
  const i = c.with
  const s = score(i)
  const cd = G.card?.id === i ? G.card : null
  const d = D.deal
  const v = G.v!
  const tog = (k: string, l: string, on: boolean, r: string) =>
    html`<button class="toggle" aria-pressed="${on}" ${act('deal', k)}><span>${l}</span><span class="r">${on ? r || 'Yes' : 'No'}</span></button>`
  const held = v.units.some((u) => u.st === 'interned' && G.st!.bases[u.home]?.[0] === i)
  const war = (G.slow.nations?.[i]?.[6] ?? 0) === 1
  return html`<div id="hot" class="full"><section class="who">${raw(face(c.look, s))}<header><h1>${c.title} of ${the(i)}</h1><span class="dim">${c.leader}${cd ? `, in office for ${cd.leader.days < 1 ? 'hours' : cd.leader.days > 300 ? 'years' : `${cd.leader.days} days`}` : ''}</span></header></section>
  <section class="chat"><header><b>Hotline</b>${c.hosted ? html`<span class="dim">Worded by a hosted model</span>` : ''}<span class="dim">Clock <span class="mono" style="color:var(--ink)">${v.x}x</span></span></header><div class="lines" data-scroll="chat${i}">${c.lines.map(([me, t]) => raw(`<p class="${me ? 'me' : ''}">${esc(t)}</p>`))}</div>${c.adviser ? html`<div class="note" style="margin:0"><b>Your adviser</b><br>${c.adviser}</div>` : ''}${c.over ? html`<p class="dim">The line is dead.</p>` : html`<div class="quick">${QUICK.map(([k, l]) => btn(l, 'intent', k))}</div><form data-form="say"><input id="say" autocomplete="off" maxlength="240" placeholder="Say something, or use the offer" aria-label="Say something"><button type="submit">Say</button></form>`}</section>
  <section class="offer"><h2 style="font-size:1.3rem">The offer</h2><h3 class="dim" style="font-weight:500;font-size:1em;margin-top:.5em">You give</h3><div class="toggle" style="align-items:center"><span>Aid</span><span class="step">${btn('−', 'aid', -20)}<span class="mono" style="min-width:2.4em;text-align:center">${d.aid}</span>${btn('+', 'aid', 20)}</span></div>${tog('apology', 'Public apology', d.apology, '5 Will')}${tog('radar', 'Your radar picture', d.radar, '')}${tog('intel', 'What your spies know', d.intel, '')}${G.st!.bases.some((b) => b[0] === v.me && b[1] === 'port') ? tog('let_base', 'Use of your harbour', d.let_base, '') : ''}
  <h3 class="dim" style="font-weight:500;font-size:1em;margin-top:.7em">You get</h3>${GET.filter(([k]) => (k !== 'release' || held || wants(k)) && (k !== 'truce' || war || wants(k))).map(([k, l]) => tog(k, l, wants(k), k === 'port' ? '10 days' : k === 'release' ? 'Released' : ''))}
  <div style="display:flex;justify-content:space-between;margin-top:.8em"><span>Likely to accept</span><span class="mono">${D.pct == null ? '--' : `${D.pct}%`}</span></div>${bar((D.pct ?? 0) / 100, C.friend, { h: 9 })}<p class="dim" style="font-size:.93em">${D.blocker ?? (D.reasons.slice(0, 2).join('. ') || 'Put something on the table')}${D.short ? '. You cannot pay that' : ''}</p>
  <h3 style="font-size:1.05em;margin-top:.7em">What we think of this leader</h3>${c.reads.map(([n, val, sure]) => html`<div class="read"><span>${n}</span>${bar(val / 10, C.ink)}<span class="r">${sure < 45 ? 'a guess' : `${sure}% sure`}</span></div>`)}
  ${c.counter ? html`<div class="note"><b>They will take a different deal</b></div><div class="btns">${btn('Use their terms', 'counter', null)}</div>` : ''}<div class="btns">${btn('Send offer', 'send', null, { cls: 'main', off: (c.over && 'They hung up') || (D.short && 'You cannot pay that') })}${btn('Hang up', 'hangup')}</div></section></div>`
}

export function launch(): Raw | '' {
  const v = G.v!
  const w = v.warnings[0]
  if (!w) return ''
  const secs = Math.max(0, Math.ceil(w.left / 1000 / v.x))
  const n = v.warnings.length
  const near = (G.slow.nations ?? [])
    .map((q, i) => [q[1], i, q[0]] as const)
    .filter((q) => q[2] >= 3 && q[1] !== v.me && G.st!.names[q[1]].tier <= 2)
    .sort(
      (a, b) => km(G.st!.names[a[1]].cap, G.st!.names[v.me].cap) - km(G.st!.names[b[1]].cap, G.st!.names[v.me].cap),
    )[0]
  // one friend first, then the country it seems to come from
  const ask = w.asked[0]
  const ally = ask ? ask[0] : near?.[1]
  const call = w.called
  const pk = v.pk > 0
  const ch = w.choice
  const sus = w.who.replace('Possibly ', '')
  const b = (k: number, l: string, note: string, cls = 'line', off: string | false = false) =>
    btn(l, 'launch', [k, k === 5 ? (ally ?? null) : null], { note, cls: ch === k ? 'main' : cls, off })
  const tidy = (s: string) => s.replace(/^(Radar, .*?) radar\b/, '$1')
  const wait = (ms: number) => `on the line, ${Math.ceil(ms / 1000 / v.x)} s`
  return html`<div id="launch" class="full"><div class="head"><div><h1>Launch detected</h1><p style="font-size:1.12rem">${n > 1 ? `${n} tracks` : 'One missile'}. ${v.paused ? 'Clock stopped' : `Clock slowed to ${v.x}x`}</p></div><div class="timer" role="timer"><b>${secs}</b>seconds to impact</div></div>
  <div class="real"><div><span>It is real</span><span class="mono">${Math.round(w.conf)}%</span></div>${bar(w.conf / 100, C.red, { h: 11 })}${w.sensors.map(([l, st]) => html`<p>${tidy(l)}: <b>${['nothing yet', 'sees it', 'should see it, and does not', 'blind'][st] ?? 'nothing yet'}</b></p>`)}<p>${ally != null ? name(ally) : 'Allies'}: <b>${!ask ? 'not asked' : ask[1] > 0 ? wait(ask[1]) : (['no answer', 'sees it too', 'sees nothing', 'has no satellite overhead'][ask[2]] ?? 'no answer')}</b></p>${call ? html`<p>${sus}: <b>${call[1] > 0 ? wait(call[1]) : (['no answer', 'says it is not theirs', 'does not pick up'][call[2]] ?? 'no answer')}</b></p>` : ''}<p class="dim">${w.who}</p></div>
  ${w.said.length ? html`<div class="said">${w.said.slice(-2).map((s) => html`<p>${tidy(s)}</p>`)}</div>` : ''}
  <div class="five">${b(1, 'Hold', 'Wait and watch', 'main')}${b(2, 'Scatter', 'Save your forces', 'line', v.scatter && 'Already scattering')}${b(3, 'Intercept', w.aa ? `${Math.min(2, w.aa)} shots, ${Math.min(2, w.aa) === 2 ? 84 : 60}%` : 'No interceptors', 'line', !w.aa && 'None left')}${!ask && ally != null ? b(5, `Call ${name(ally)}`, 'Costs 9 seconds') : b(4, `Call ${sus}`, call ? 'Asked' : 'Costs 9 seconds', 'line', !!call && 'Already on the line')}${b(6, 'Fire back', pk ? 'Cannot be undone' : 'You have nothing to fire', 'hot', !pk && 'No nuclear weapons')}</div>${v.solo ? html`<div style="margin-top:10px">${btn(v.paused ? 'Resume' : 'Pause and think', 'pause', null, { cls: 'quiet', key: 'Space' })}</div>` : ''}</div>`
}
void paint
void sgn

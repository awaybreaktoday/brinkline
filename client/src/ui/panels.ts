// The four edges of the screen: top, left, right, bottom. Pure functions of what the page knows, drawn five times a second.
import { G, BANDS, C, CLS, band, cap, clock, day, name, score, sgn, span, stamp, the, uname } from '../state'
import type { NationCard, PlanQ, Unit } from '../types'
import { word, label, reach } from '../globe/overlay'
import { act, bar, btn, html, icon, pip, pts, raw, ruler, type Raw } from './dom'
export const P = {
  tab: 'ledger' as 'ledger' | 'country' | 'talk' | 'whisper' | 'force',
  own: 'agenda' as 'agenda' | 'forces' | 'power',
  costs: null as null | Costs,
  targets: null as null | Targets,
  plan: null as null | PlanQ,
  target: -1,
  more: false,
  leakTo: -1,
  flag: false,
}
export interface Costs {
  steps: { name: string; will?: number; ok?: boolean; err?: string }[]
  now: number
  threat: number | null
  false_flag: number
  decoy: number
  leak: number
  doctor: number
  spy: number
  spy_cost: number
}
export interface Targets {
  bases: { id: number; k: string; name: string; hp: number | null; seen: { age: number; c: number[] } | null }[]
  cities: { id: number; name: string; pop: number }[]
}
const KIND: Record<string, string> = { port: 'Port', air: 'Airfield', radar: 'Radar', silo: 'Missile site' }

export function top(): Raw {
  const v = G.v!,
    s = G.slow
  const m = v.midnight
  const chip = v.paused ? 'Paused' : v.mode === 'launch' ? 'Launch' : v.mode === 'crisis' ? 'Crisis' : 'Calm'
  return html`<div><button class="me" ${act('me')} title="Your agendas, forces and ladder">${name(v.me)}${s.agendas?.length ? html` <small class="dim">${s.agendas.filter((a) => a.ok).length}/${s.agendas.length}</small>` : ''}</button></div>
  <div class="mid"><span class="date">Day ${day(v.t)} <span class="mono">${clock(v.t)}</span></span><button class="chip ${v.paused ? 'paused' : v.mode}" ${act('clock')} title="${v.why || 'Space pauses'}">${chip} <span class="mono">${v.paused ? '0x' : v.x + 'x'}</span></button></div>
  <div class="end"><span class="stat" title="${sgn(v.income)} a day">Budget <b>${v.budget}</b></span><span class="stat ${v.will < 15 ? 'warn' : ''}">Will <b>${v.will}</b></span><span class="stat ${m >= 50 ? 'bad' : m > 0 ? 'warn' : ''}">Midnight <b>${m % 1 ? m.toFixed(1) : m}</b></span></div>`
}

export function left(read: Set<number>): Raw {
  const v = G.v!,
    cr = G.slow.crisis
  const out: Raw[] = []
  if (cr)
    out.push(
      html`<div id="lesson"><h3>${cr.text ?? cr.title}</h3>${cr.hint ? html`<p>${cr.hint}</p>` : ''}<div class="steps" role="img" aria-label="Step ${cr.step + 1} of ${cr.steps}">${Array.from({ length: cr.steps }, (_, i) => raw(`<i class="${i < cr.step ? 'on' : ''}"></i>`))}</div>${cr.look || cr.show ? html`<div class="btns">${btn('Show me', 'show')}</div>` : ''}</div>`,
    )
  for (const p of [...v.prompts].reverse().slice(0, 4))
    out.push(
      html`<button class="card ask ${p.k === 'bombers' || p.k === 'ultimatum' || p.k === 'call_to_arms' ? 'red' : 'orange'}" ${act('prompt', p.id)}><b>${p.title}<span>${span(p.until - v.t)}</span></b>${p.text}</button>`,
    )
  for (const m of v.motions)
    out.push(
      html`<div class="card blue"><b>UN Assembly<span>${span(m.until - v.t)}</span></b>Freeze the war between ${the(m.a)} and ${the(m.b)} for six hours?<div class="btns" style="margin-top:.4em">${btn(m.mine === true ? 'For ✓' : 'For', 'vote', [m.id, true], { cls: m.mine === true ? 'on' : '' })}${btn(m.mine === false ? 'Against ✓' : 'Against', 'vote', [m.id, false], { cls: m.mine === false ? 'on' : '' })}</div></div>`,
    )
  const room = Math.max(2, (innerHeight < 700 ? 4 : 6) - Math.min(4, v.prompts.length) - (cr ? 2 : 0))
  const more = new Map<number, number>()
  const as: typeof v.alerts = []
  for (const a of [...v.alerts].reverse()) {
    if (read.has(a.id)) continue
    const same = as.find((q) => q.title === a.title && q.tone === a.tone && Math.abs(q.t - a.t) < 3 * 3600e3)
    if (same) {
      more.set(same.id, (more.get(same.id) ?? 0) + 1)
      continue
    }
    if (as.length < room) as.push(a)
    else break
  }
  for (const a of as)
    out.push(
      html`<button class="card ${a.tone} ${v.t - a.t > 8 * 3600e3 ? 'old' : ''}" ${act('alert', a.id)}><b>${a.title}<span>${clock(a.t)}</span></b>${a.text}${more.get(a.id) ? html` <small>and ${more.get(a.id)} more like it</small>` : ''}</button>`,
    )
  if (!cr && !v.prompts.length)
    for (const a of (G.slow.advice ?? []).slice(0, as.length > 3 ? 1 : 2))
      out.push(html`<button class="card gold" ${act('advice', a.n)}><b>Your staff</b>${a.text}</button>`)
  return html`${out}`
}

// ---- the selected thing ----
const x = () => raw(`<button class="x" ${act('close')} aria-label="Close">×</button>`)
export function right(): Raw | '' {
  const s = G.sel
  if (!s || !G.v || !G.st) return ''
  if (s.k === 'nation') return s.id === G.v.me ? own() : nation(s.id)
  if (s.k === 'units') return units(s.ids)
  if (s.k === 'contact') return contact(s.no)
  if (s.k === 'base') return base(s.id)
  if (s.k === 'prompt') return prompt(s.id)
  if (s.k === 'agenda') return own()
  return ''
}
const tabs = (t: string, list: [string, string][], a: string) =>
  html`<div class="tabs" role="tablist">${list.map(([k, l]) => raw(`<button role="tab" aria-selected="${k === t}" ${act(a, k)}>${l}</button>`))}</div>`
function nation(i: number): Raw {
  const v = G.v!,
    c = G.card?.id === i ? G.card : null
  const b = band(i)
  const sc = score(i)
  const head = html`<div class="panel">${x()}<div class="sub">${c?.human ? `${name(i)}, played by ${c.human}` : `${cap(the(i))}'s view of you`}</div><h2>${BANDS[b]}<span class="score ${sc > 0 ? 'up' : sc < 0 ? 'down' : ''}">${sgn(sc)}</span></h2>${ruler(sc)}`
  if (!c) return html`${head}</div>`
  const pv = c.pivot
  const war = c.wars.includes(v.me)
  const warn = html`${pv ? html`<div class="note"><b>${pv.stage === 2 ? 'The embassy has gone quiet' : 'The government is wobbling'}</b><br>${cap(pv.why)}. ${pv.partner != null ? `${cap(the(pv.partner))} is behind it. ` : ''}About ${span(pv.left)} left. ${b >= 3 ? `${pv.need} points of goodwill talks it round.` : ''}</div>` : ''}${war ? html`<div class="note red"><b>You are at war</b></div>` : ''}${c.exile ? html`<div class="note"><b>Government in exile</b>${c.shelter != null ? `, in ${name(c.shelter)}` : ''}</div>` : ''}${c.interned ? html`<div class="note"><b>${c.interned} of your units are held here</b></div>` : ''}`
  const body =
    P.tab === 'country'
      ? country(c)
      : P.tab === 'talk'
        ? talk(i, c, b)
        : P.tab === 'whisper'
          ? whisper(i, c)
          : P.tab === 'force'
            ? force(i, c)
            : ledger(i)
  return html`${head}${warn}${tabs(
    P.tab,
    [
      ['ledger', 'Ledger'],
      ['country', 'Country'],
      ['talk', 'Talk'],
      ['whisper', 'Whisper'],
      ['force', 'Force'],
    ],
    'tab',
  )}${body}</div>`
}
function ledger(i: number): Raw {
  const l = G.ledger
  const c = G.card!
  const v = G.v!
  if (!l || (l.a !== i && l.b !== i)) return raw('')
  const other = l.a === i ? l.b : l.a
  const two = c.friends.filter((f) => f[1] >= 60 && f[0] !== v.me).slice(0, 3)
  return html`<h3>${other === v.me ? 'The ledger' : `${name(i)} and ${name(other)}`}</h3><div class="rows"><div><span>Starting relationship</span>${pts(l.base)}</div>${l.entries.map((e) => html`<div title="${stamp(e.t)}"><span>${e.text}${e.forever ? html` <small>never fades</small>` : ''}</span>${pts(e.pts)}</div>`)}</div>
  ${l.treaties.length || c.shares ? html`<h3>Between you</h3><p>${[...l.treaties, c.shares ? 'Shared radar' : '', l.sanctions ? 'Sanctions' : '', l.truce ? `Ceasefire for ${span(l.truce - v.t)}` : ''].filter(Boolean).join(', ')}</p>` : l.sanctions || l.truce ? html`<h3>Between you</h3><p>${[l.sanctions ? 'Sanctions' : '', l.truce ? `Ceasefire for ${span(l.truce - v.t)}` : ''].filter(Boolean).join(', ')}</p>` : ''}
  ${two.length && other === v.me ? html`<h3>Two keys</h3><p>Also bound to ${two.map((f) => the(f[0])).join(' and ')}. ${band(i) >= 3 ? 'If you strike either, this friendship pulls the other way.' : 'What you do to them, this ledger hears.'}</p>` : ''}
  <p class="sub" style="margin-top:.7em">${l.source}</p><div class="btns">${btn('Call', 'call', i, { cls: 'main', key: 'C' })}${btn('Offer', 'offer', i)}${btn('Threaten', 'threaten', i, { note: P.costs?.threat != null ? `${P.costs.threat}% likely to work` : undefined })}</div>`
}
const reads = (r: [string, number, number][] | null) =>
  r
    ? html`${r.map(([n, val, sure]) => html`<div class="read"><span>${n}</span>${bar(val / 10, C.ink)}<span class="r">${sure < 45 ? 'a guess' : `${sure}% sure`}</span></div>`)}`
    : ''
function country(c: NationCard): Raw {
  const f = ['missile', 'ship', 'sub', 'fighter', 'bomber']
  return html`<h3>${c.leader.title}</h3><p>${c.leader.name}, in office for ${c.leader.days < 1 ? 'hours' : c.leader.days > 300 ? 'years' : `${c.leader.days} days`}. ${c.threats[0] ? `Folded ${c.threats[1]} of ${c.threats[0]} times when threatened.` : ''} ${c.broken ? `${c.broken} broken promises.` : ''}</p>${reads(c.leader.reads)}
  ${c.goal ? html`<h3>What they want</h3><p>${c.goal}</p>` : ''}${c.agendas ? html`<h3>Secret agendas</h3>${c.agendas.map((a) => html`<p>${a}</p>`)}` : ''}
  <h3>Tier ${c.tier}, ${c.region}</h3>${c.trait ? html`<p><b>${c.trait[0]}.</b> ${c.trait[1]}</p>` : ''}${c.blurb ? html`<p class="sub">${c.blurb}</p>` : ''}
  <div class="rows" style="margin-top:.5em"><div><span>Forces</span><span class="r" style="display:flex;gap:.7em">${f.map((k, n) => html`<span title="${CLS[k as 'ship']}" style="display:inline-flex;align-items:center;gap:3px">${icon(k, 15)}<span class="mono">${c.forces[n]}</span></span>`)}</span></div>${c.nukes ? html`<div><span>Nuclear packages</span><span class="r">${c.nukes}</span></div>` : ''}${c.step ? html`<div><span>Ladder</span><span class="r">${c.step}${c.target != null ? ` against ${the(c.target)}` : ''}</span></div>` : html`<div><span>Ladder</span><span class="r">Hidden</span></div>`}${c.forecast != null ? html`<div><span>Would fight for you</span><span class="r">about ${c.forecast}%</span></div>` : ''}${c.damage ? html`<div><span>Damage</span><span class="r bad">${c.damage}%</span></div>` : ''}</div>
  <h3>Trusts</h3><div class="units">${c.friends.length ? c.friends.map((q) => btn(name(q[0]), 'nation', q[0])) : html`<span class="dim">Nobody much</span>`}</div><h3>Does not</h3><div class="units">${c.foes.length ? c.foes.map((q) => btn(name(q[0]), 'nation', q[0])) : html`<span class="dim">No one in particular</span>`}</div>${c.wars.length ? html`<h3>At war with</h3><div class="units">${c.wars.map((q) => btn(name(q), 'nation', q))}</div>` : ''}`
}
const go = (label: string, note: string, o: object, off?: string | boolean) => btn(label, 'order', o, { note, off })
function talk(i: number, c: NationCard, b: number): Raw {
  const s = G.slow,
    v = G.v!
  const l = G.ledger
  const tr = !!l?.treaties.length
  const lease = (s.leases ?? []).find((q) => q[0] === i && q[1] === v.me),
    out = (s.leases ?? []).find((q) => q[0] === v.me && q[1] === i)
  const port = G.st!.bases.some((q) => q[0] === i && q[1] === 'port')
  const mine = G.st!.bases.some((q) => q[0] === v.me && q[1] === 'port')
  const sh = (s.radar_to ?? []).includes(i)
  return html`<h3>Send aid</h3><div class="units">${[20, 40, 80].map((n) => btn(String(n), 'order', { do: 'aid', to: i, amt: n }, { off: v.budget < n && 'Not enough Budget' }))}</div><div class="btns col">
  ${sh ? go('Stop sharing radar', 'They will notice', { do: 'radar', to: i, on: false }) : go('Share your radar', 'They see what you see, and where you do not', { do: 'radar', to: i, on: true })}
  ${go('Hold a joint exercise', '10 Budget', { do: 'drill', to: i })}
  ${tr ? '' : go('Offer a defence treaty', 'An attack on one is a call to both', { do: 'treaty', to: i })}
  ${port && !lease ? go('Rent their harbour', '6 Budget a day', { do: 'lease_ask', to: i }) : ''}${lease ? go('Give up your lease', `Saves ${lease[3]} a day`, { do: 'end_lease', host: i, tenant: v.me }) : ''}
  ${mine && !out ? go('Rent them your harbour', 'Income, and a friend', { do: 'lease_out', to: i, secret: false }) : ''}${out ? go('End their lease', `Costs you ${out[3]} a day`, { do: 'end_lease', host: v.me, tenant: i }) : ''}
  ${c.exile && c.shelter !== v.me ? go('Give their government shelter', '15 Budget', { do: 'shelter', to: i }) : ''}
  ${go('Apologise in public', '5 Will', { do: 'apologise', to: i })}
  ${c.wars
    .filter((w) => w !== v.me)
    .slice(0, 3)
    .map(
      (w) =>
        html`${btn(`Offer to broker peace with ${the(w)}`, 'order', { do: 'broker', a: i, b: w }, { note: '8 Will' })}${btn('Call a UN vote on it', 'order', { do: 'call_vote', a: i, b: w }, { note: 'Six quiet hours, if it passes' })}`,
    )}
  ${l?.sanctions ? go('Lift sanctions', '', { do: 'sanction', to: i, on: false }) : go('Impose sanctions', 'Costs them income, and you their friendship', { do: 'sanction', to: i, on: true })}
  ${tr ? btn('Break the treaty', 'sure', { q: `Break your treaty with ${the(i)}? It never fades from the ledger.`, o: { do: 'break_treaty', to: i } }, { note: '20 Will. Never forgotten' }) : ''}</div>${b < 0 ? '' : ''}`
}
function whisper(i: number, c: NationCard): Raw {
  const k = P.costs
  const s = G.slow
  const doc = (s.doctored ?? []).includes(i)
  const lv = c.intel
  const v = G.v!
  const pick = (a: string, verb: string) =>
    html`<div class="units">${c.friends
      .concat(c.foes)
      .filter((q) => q[0] !== v.me && q[0] !== i)
      .slice(0, 8)
      .map((q) => btn(name(q[0]), a, [i, q[0]]))}</div><p class="sub">${verb}</p>`
  return html`<h3>What you know: ${['nothing', 'a source in the ministry', 'a source in the cabinet', 'everything'][lv]}</h3><div class="btns col">
  ${btn(lv ? 'Go deeper' : 'Plant a spy', 'order', { do: 'spy', on: i }, { note: k ? `${k.spy_cost} Budget. ${k.spy}% chance of being caught` : '', off: lv >= 3 && 'You know all there is' })}
  ${doc ? go('Stop doctoring their picture', '', { do: 'doctor', to: i, on: false }) : btn('Doctor the picture you share', 'order', { do: 'doctor', to: i, on: true }, { note: `10 Budget. ${k?.doctor ?? '?'}% a day of being found out`, off: !(s.radar_to ?? []).includes(i) && band(i) < 3 && 'You share no picture with them' })}
  ${btn('Leak what you know about them', 'whisper', 'leak', { note: `4 Will. ${k?.leak ?? '?'}% chance it is traced to you`, off: !lv && 'Plant a spy first', cls: P.leakTo === 1 ? 'on' : '' })}
  ${P.leakTo === 1 && lv ? pick('leakto', 'Who should hear it?') : ''}
  ${btn('Attack them under another flag', 'whisper', 'flag', { note: `${k?.false_flag ?? '?'}% chance it leads back to you. Being caught costs three times over, for ever`, cls: P.flag ? 'on' : '' })}
  ${P.flag ? pick('flagon', 'Who gets the blame?') : ''}</div>`
}
function ladder(i: number | null): Raw {
  const k = P.costs
  const v = G.v!
  if (!k) return raw('')
  return html`<div class="rows">${k.steps.map((s, n) => {
    const at = n + 1
    const cur = v.step >= at
    return html`<button ${act('climb', [at, i, s.name, s.will ?? 0])} ${s.err || !s.ok || cur ? raw('aria-disabled="true"') : ''}><span>${cur ? raw('<b class="gold">') : ''}${at}. ${s.name}${cur ? raw('</b>') : ''}${s.err && !cur ? html`<br><small>${s.err}</small>` : ''}</span><span class="r ${s.ok ? '' : 'dim'}">${cur ? (v.step === at ? 'You are here' : '') : s.will !== undefined ? `${s.will} Will` : ''}</span></button>`
  })}</div>`
}
function force(i: number, c: NationCard): Raw {
  const v = G.v!
  const t = P.targets
  const same = v.target === i || v.step < 2
  return html`<h3>The ladder</h3>${same ? '' : html`<p class="sub">You are already at ${G.st!.steps[v.step].toLowerCase()} against ${the(v.target)}. Climbing here turns it on ${the(i)}.</p>`}${ladder(i)}<p class="sub">Skipping a rung doubles its price. ${c.nukes ? 'They have nuclear weapons.' : ''}</p>${v.step ? html`<div class="btns">${btn('Step back down', 'order', { do: 'step_down' })}</div>` : ''}
  ${t ? html`<h3>Targets</h3><div class="rows">${t.bases.map((b) => html`<button ${act('target', { base: b.id })}><span>${icon(b.k, 14)} ${b.name}<br><small>${b.seen ? `Seen ${span(b.seen.age)} ago: ${b.seen.c.reduce((a, q) => a + q, 0)} units` : KIND[b.k]}</small></span><span class="r ${b.hp != null && b.hp < 60 ? 'bad' : 'dim'}">${b.hp == null ? '' : b.hp + '%'}</span></button>`)}${v.step >= 6 || G.v!.kind === 'sandbox' ? t.cities.map((q) => html`<button ${act('target', { city: q.id })}><span>${q.name}<br><small>City</small></span><span class="r dim">nuclear only</span></button>`) : ''}</div>` : ''}`
}
function own(): Raw {
  const v = G.v!,
    s = G.slow
  const c = G.card?.id === v.me ? G.card : null
  const n = (k: string) => v.units.filter((u) => u.c === k && u.st !== 'lost' && u.st !== 'spent').length
  const t = P.own
  const head = html`<div class="panel">${x()}<div class="sub">${c ? `Tier ${c.tier}, ${c.region}` : ''}</div><h2>${name(v.me)}</h2>${tabs(
    t,
    [
      ['agenda', 'Agendas'],
      ['forces', 'Forces'],
      ['power', 'Power'],
    ],
    'own',
  )}`
  if (t === 'agenda')
    return html`${head}<h3>Your secret agendas</h3><div class="rows">${(s.agendas ?? []).map((a) => html`<div><span>${a.text}<br><small>${a.line}</small></span><span class="r ${a.ok ? 'up' : 'dim'}">${a.ok ? 'Holding' : 'Not yet'}</span></div>`)}</div><p class="sub">150 each at the end. Survival, friends and restraint make up the rest. The scores stay hidden until day ${G.st!.days}.</p>${c?.trait ? html`<h3>Signature trait</h3><p><b>${c.trait[0]}.</b> ${c.trait[1]}</p>` : ''}${(s.advice ?? []).length ? html`<h3>Your staff</h3>${s.advice!.map((a) => html`<p>${a.text}.</p>`)}` : ''}</div>`
  if (t === 'forces') {
    const cost = [
      ['missile', 35],
      ['ship', 90],
      ['sub', 110],
      ['fighter', 70],
      ['bomber', 100],
    ] as const
    return html`${head}<div class="rows" style="margin-top:.7em">${cost.map(([k]) => html`<button ${act('all', k)}><span>${icon(k, 15)} ${k === 'missile' ? 'Missile batteries' : `${CLS[k]}s`}</span><span class="r mono">${n(k)}</span></button>`)}<div><span>Interceptors</span><span class="r mono">${v.aa}</span></div>${v.pk ? html`<div><span>Nuclear packages</span><span class="r mono">${v.pk}</span></div>` : ''}</div><h3>Replace a loss</h3><div class="units">${cost.map(([k, p]) => btn(CLS[k].split(' ')[0], 'order', { do: 'build', class: k }, { note: `${p} Budget`, off: v.budget < p && 'Not enough Budget' }))}</div>${(s.leases ?? []).length ? html`<h3>Leases</h3><div class="rows">${s.leases!.map((l) => html`<div><span>${l[1] === v.me ? `You rent ${G.st!.bases[l[2]]?.[2]} from ${the(l[0])}` : `${name(l[1])} rents ${G.st!.bases[l[2]]?.[2]}`}${l[5] ? ', secretly' : ''}</span><span class="r mono">${l[1] === v.me ? '-' : '+'}${l[3]}</span></div>`)}</div>` : ''}${(s.eyes ?? []).length ? html`<h3>Friends who share their radar</h3><p>${s.eyes!.map(name).join(', ')}</p>` : ''}</div>`
  }
  return html`${head}<h3>The ladder</h3><p>${v.step ? `${G.st!.steps[v.step]}${v.target != null ? ` against ${the(v.target)}` : ''}.` : 'Calm. Open a rival and choose Force to climb.'}</p>${v.step ? html`<div class="btns">${btn('Step back down', 'order', { do: 'step_down' })}</div>` : ''}${G.slow.brink ? html`<h3>The Midnight threat</h3><p>${G.slow.brink > 0 ? `The world has ${span(G.slow.brink)} to help you.` : 'You are losing, and you still have the key. Offer to end the world unless somebody helps. It works once.'}</p>${G.slow.brink < 0 ? html`<div class="btns">${btn('Say it', 'sure', { q: 'Tell the world it ends within a day unless somebody helps you? It costs 10 Will, and if nobody comes you look like a liar.', o: { do: 'brink' } }, { cls: 'hot' })}</div>` : ''}` : ''}<h3>Income</h3><p>${sgn(v.income)} Budget a day, ${v.crisis_left > 0 ? `${Math.round(v.crisis_left / 1000)} seconds of crisis time left to call` : 'no crisis time left to call'}.</p>${
    (G.slow.nations ?? []).some((q) => q[0] <= 1)
      ? html`<h3>Rivals and enemies</h3><div class="units">${(G.slow.nations ?? [])
          .map((q, i) => [q[1], i, q[0]] as const)
          .filter((q) => q[2] <= 1 && q[1] !== v.me)
          .sort((a, b) => a[0] - b[0])
          .slice(0, 10)
          .map((q) => html`<button ${act('nation', q[1])}>${pip(q[2])}${name(q[1])}</button>`)}</div>`
      : ''
  }<h3>Closest friends</h3><div class="units">${(G.slow.nations ?? [])
    .map((q, i) => [q[1], i, q[0]] as const)
    .filter((q) => q[2] >= 3 && q[1] !== v.me)
    .sort((a, b) => b[0] - a[0])
    .slice(0, 10)
    .map((q) => html`<button ${act('nation', q[1])}>${pip(q[2])}${name(q[1])}</button>`)}</div></div>`
}
function units(ids: number[]): Raw | '' {
  const v = G.v!
  const us = ids.map((i) => v.units.find((u) => u.id === i)).filter(Boolean) as Unit[]
  if (!us.length) return ''
  if (us.length > 1)
    return html`<div class="panel">${x()}<div class="sub">Selected</div><h2>${us.length} units</h2><div class="rows" style="margin-top:.5em">${us.slice(0, 14).map((u) => html`<button ${act('unit', u.id)}><span>${icon(u.c, 15)} ${uname(u)}<br><small>${u.task}</small></span><span class="r mono">${u.hp}%</span></button>`)}</div>${us.length > 14 ? html`<p class="sub">and ${us.length - 14} more</p>` : ''}</div>`
  const u = us[0]
  const st = G.st!
  const deep = u.deep ? 'Below the layer' : 'Above the layer'
  return html`<div class="panel">${x()}<div class="sub">${u.st === 'interned' ? `Held in ${st.bases[u.home]?.[2]}` : u.task}</div><h2>${uname(u)}</h2><div class="rows" style="margin-top:.6em"><div><span>Condition</span><span class="r ${u.hp < 50 ? 'bad' : ''}">${u.hp}%</span></div>${u.c !== 'fighter' || u.am ? html`<div><span>${u.c === 'missile' ? 'Missiles' : 'Cruise missiles'}</span><span class="r">${u.c === 'missile' ? 4 : u.am}${u.nk ? html`, <span class="gold">${u.nk} nuclear</span>` : ''}</span></div>` : ''}<div><span>Home</span><span class="r">${st.bases[u.home]?.[2] ?? ''}</span></div>${reach(u) ? html`<div><span>${u.c === 'missile' ? 'Reach' : u.at === null && (u.c === 'fighter' || u.c === 'bomber') ? 'Fuel for' : 'Weapons reach'}</span><span class="r mono">${reach(u).toLocaleString('en')} km</span></div>` : ''}${u.eta ? html`<div><span>Arrives in</span><span class="r">${span(u.eta * 1000)}</span></div>` : ''}${u.kn ? html`<div><span>Speed</span><span class="r mono">${u.kn} kn</span></div><div><span>Depth</span><span class="r">${deep}</span></div>` : ''}${u.st === 'rearming' && u.in ? html`<div><span>Ready in</span><span class="r">${span(u.in)}</span></div>` : ''}</div>${u.st === 'interned' ? html`<div class="note"><b>The crew is safe, and stuck.</b> Money, an apology or a friend can get them out.</div><div class="btns">${btn(`Call ${name(st.bases[u.home][0])}`, 'call', st.bases[u.home][0], { cls: 'main' })}</div>` : ''}</div>`
}
function contact(no: number): Raw | '' {
  const v = G.v!
  const k = v.contacts.find((q) => q.no === no)
  if (!k)
    return html`<div class="panel">${x()}<h2>Contact lost</h2><p class="sub">It slipped out of everything you can see.</p></div>`
  const src = ['radar', 'sonar', 'satellite', 'patrols', 'friends', 'a ping'].filter((_, i) => k.src & (1 << i))
  const near = v.units.filter((u) => u.st === 'ready' && u.c !== 'missile' && u.at === null).length
  const eyes = (G.slow.eyes ?? []).filter((e) => e !== v.me)
  const ask = eyes.length ? eyes.sort((a, b) => dist(a, k.p) - dist(b, k.p))[0] : null
  return html`<div class="panel">${x()}<h2>${label(k)}</h2><p class="sub">${k.c ? cap(word(k.c)) : 'Unknown'}, ${k.seen ? 'in sight now' : `last heard ${span(v.t - k.t)} ago`}</p>${bar(k.conf / 100, C.rival, { mark: 0.6, h: 9 })}<div style="display:flex;justify-content:space-between"><span>Confidence <span class="mono">${Math.round(k.conf)}%</span></span><span class="dim">${k.conf < 60 ? '60% names the owner' : k.conf < 85 ? '85% names the unit' : 'Certain'}</span></div><h3>Best guess</h3><div class="rows"><div><span>Class</span><span class="r">${k.c ? cap(word(k.c)) : 'Too faint'}</span></div><div><span>Owner</span><span class="r">${k.o !== undefined ? html`${pip(band(k.o))}${name(k.o)}` : 'Unknown'}</span></div>${k.kn ? html`<div><span>Speed</span><span class="r mono">${k.kn} kn</span></div><div><span>Depth</span><span class="r">${k.deep ? 'Below the layer' : 'Above the layer'}</span></div>` : ''}${k.hd !== undefined ? html`<div><span>Heading</span><span class="r mono">${String(Math.round((k.hd + 360) % 360)).padStart(3, '0')}</span></div>` : ''}<div><span>Within</span><span class="r mono">${Math.round(k.err)} km</span></div>${src.length ? html`<div><span>From</span><span class="r">${src.join(', ')}</span></div>` : ''}</div>
  <div class="btns">${btn('Shadow', 'follow', no, { cls: 'main', off: !v.units.some((u) => u.st === 'ready' && u.c !== 'missile') && 'Nothing free' })}${btn('Ping it', 'pingit', no, { off: !near && 'Nothing near' })}${ask != null ? btn(`Ask ${name(ask)}`, 'call', ask) : ''}${btn('Attack', 'attack', no, { cls: 'line' })}${btn('Let it go', 'close')}</div>${k.conf < 60 ? html`<p class="sub" style="margin-top:.7em">Fire at this and you may sink a neutral.</p>` : ''}</div>`
}
const dist = (n: number, p: [number, number]) => {
  const c = G.st!.names[n].cap
  return Math.abs(c[0] - p[0]) + Math.abs(c[1] - p[1]) * 0.6
}
function base(id: number): Raw {
  const v = G.v!
  const b = G.st!.bases[id]
  const hp = (G.slow.bases ?? []).find((q) => q[0] === id)?.[1]
  const mine = b[0] === v.me
  const here = v.units.filter((u) => u.at === id && u.st !== 'lost')
  const l = (G.slow.leases ?? []).find((q) => q[2] === id)
  return html`<div class="panel">${x()}<div class="sub">${KIND[b[1]]}, ${name(b[0])}</div><h2>${b[2]}</h2><div class="rows" style="margin-top:.5em"><div><span>Condition</span><span class="r ${hp !== undefined ? 'bad' : ''}">${hp === undefined ? (mine ? '100%' : 'No damage seen') : hp < 0 ? 'Destroyed' : hp + '%'}</span></div>${l ? html`<div><span>Leased by</span><span class="r">${name(l[1])}, ${l[3]} a day</span></div>` : ''}</div>${here.length ? html`<h3>In port</h3><div class="units">${here.map((u) => html`<button ${act('unit', u.id)}>${icon(u.c)}${uname(u)}</button>`)}</div>` : ''}<div class="btns">${mine && hp !== undefined && hp >= 0 ? btn('Repair', 'order', { do: 'repair', base: id }, { cls: 'main' }) : ''}${mine ? '' : btn(name(b[0]), 'nation', b[0], { cls: 'main' })}${mine ? '' : btn('Plan a strike', 'target', { base: id }, { cls: 'line' })}</div></div>`
}
function prompt(id: number): Raw | '' {
  const v = G.v!
  const p = v.prompts.find((q) => q.id === id)
  if (!p) return ''
  const b = p.from != null ? band(p.from) : 2
  const f = Math.max(0, (p.until - v.t) / Math.max(1, p.until - p.t0))
  return html`<div class="panel">${x()}<div class="sub">${p.title}</div><h2 style="font-size:1.24rem;display:block">${p.text}</h2>${p.from != null ? html`<p style="margin-top:.6em">${pip(b)}${name(p.from)}: ${BANDS[b].toLowerCase()}, <span class="mono">${sgn(score(p.from))}</span></p>` : ''}${bar(f, f < 0.3 ? C.red : C.gold, { h: 4 })}<p class="sub">${span(p.until - v.t)} to answer</p><div class="btns col">${p.opts.map((o, i) => btn(o.label, 'answer', [p.id, i], { note: o.note, cls: i === 0 ? 'main' : '' }))}</div><div class="btns">${p.from != null ? btn(`Look at ${name(p.from)}`, 'nation', p.from, { cls: 'quiet' }) : ''}${p.k === 'bombers' ? btn('See them', 'tactical', p.id, { cls: 'quiet' }) : ''}</div></div>`
}

// ---- orders for the selection, and the timeline ----
export function orders(): Raw | '' {
  const v = G.v!
  const s = G.sel
  if (G.plan) return plan()
  if (!s || s.k !== 'units') return ''
  const us = s.ids.map((i) => v.units.find((u) => u.id === i)).filter((u): u is Unit => !!u && u.st !== 'lost')
  if (!us.length) return ''
  const free = us.filter((u) => u.st === 'ready')
  const one = us.length === 1 ? us[0] : null
  const has = (c: string) => free.some((u) => u.c === c)
  const go = free.some((u) => u.c !== 'missile')
  const aim = G.aim?.k
  const b: Raw[] = []
  if (go) b.push(btn('Move', 'aim', 'move', { cls: aim === 'move' ? 'on' : 'main', key: 'M' }))
  if (free.some((u) => u.c === 'fighter' || u.c === 'bomber'))
    b.push(btn('Keep a patrol', 'aim', 'standing', { cls: aim === 'standing' ? 'on' : '' }))
  if (free.length) b.push(btn('Strike', 'aim', 'strike', { cls: aim === 'strike' ? 'on' : '', key: 'F' }))
  if (free.some((u) => u.nk) && v.step >= 6) b.push(btn('Nuclear strike', 'aim', 'nuke', { cls: 'hot' }))
  if (one && one.c === 'sub' && one.st === 'ready') {
    for (const k of [5, 12, 20])
      b.push(
        btn(
          `${k} kn`,
          'order',
          { do: 'sub', unit: one.id, knots: k, deep: one.deep },
          { cls: one.kn === k ? 'on' : '' },
        ),
      )
    b.push(
      btn(one.deep ? 'Come above the layer' : 'Go below the layer', 'order', {
        do: 'sub',
        unit: one.id,
        knots: one.kn,
        deep: !one.deep,
      }),
    )
  }
  if (one && one.c === 'ship' && one.st === 'ready')
    b.push(btn(one.arr ? 'Raise the array' : 'Lower the array', 'order', { do: 'array', unit: one.id, out: !one.arr }))
  if (one && (one.c === 'ship' || one.c === 'sub') && one.at === null && one.st === 'ready') {
    b.push(btn('Ping', 'order', { do: 'ping', unit: one.id }, { key: 'P' }))
    b.push(btn('What can it hear?', 'sonar', one.id))
  }
  if (one && one.c === 'bomber' && one.st === 'ready')
    b.push(btn('Exercise', 'aim', 'exercise', { cls: aim === 'exercise' ? 'on' : '' }))
  if (has('ship') && v.step >= 2 && v.target != null)
    b.push(
      btn(`Blockade ${name(v.target)}`, 'order', {
        do: 'blockade',
        units: free.filter((u) => u.c === 'ship').map((u) => u.id),
        of: v.target,
      }),
    )
  if (us.some((u) => u.at === null && u.st === 'ready'))
    b.push(btn('Home', 'order', { do: 'home', units: us.map((u) => u.id) }, { key: 'H' }))
  if (!b.length)
    return html`<span class="who">${us[0].st === 'rearming' ? `Rearming${us[0].in ? `, ${span(us[0].in)} left` : ''}` : us[0].st === 'interned' ? 'Interned. It takes no orders' : 'Nothing it can do now'}</span>`
  return html`${b}`
}
function plan(): Raw {
  const p = P.plan,
    g = G.plan!,
    v = G.v!
  if (!p) return html`<div id="plan" style="flex:1"><h2>Working it out</h2></div>`
  const ok = p.items.filter((i) => !i.err && g.units.includes(i.u))
  const land = v.t + p.total + 60000
  const groups = p.items
    .map((i) => ({ i, u: v.units.find((u) => u.id === i.u)! }))
    .filter((q) => q.u)
    .sort((a, b) => (b.i.fly ?? -1) - (a.i.fly ?? -1))
    .slice(0, 10)
  const col = { missile: '#ffb37a', ship: '#9ccdf8', sub: C.teal, fighter: '#cfe6fa', bomber: C.friend }
  return html`<div id="plan" style="flex:1"><header><div><h2>${g.nuke ? 'Nuclear strike' : 'Arrive together'}</h2><span class="dim">${p.name}, ${name(p.nation)}${p.seen ? `. Seen ${span(p.seen.age)} ago` : ''}</span></div><div style="display:flex;gap:8px;align-items:center;flex-wrap:wrap"><span class="dim">All weapons land at <span class="mono" style="color:var(--ink)">${ok.length ? clock(land) : '--:--'}</span></span>${p.need ? btn(`Climb to ${p.need.toLowerCase()} first`, 'climbto', [p.need, p.nation], { cls: 'hot' }) : btn(g.nuke ? 'Launch' : 'Go', 'strike', null, { cls: g.nuke ? 'hot' : 'main', off: !ok.length && 'Nothing can reach it' })}${btn('Cancel', 'unplan')}</div></header><div class="bars">${groups.map(
    ({ i, u }) => {
      const f = i.fly !== undefined && p.total ? 1 - i.fly / p.total : 0
      const on = g.units.includes(u.id)
      return raw(
        `<button class="b ${on && !i.err ? '' : 'out'}" ${act('planunit', u.id)} aria-pressed="${on}"><span>${uname(u)}</span>${i.err ? `<span class="dim">${i.err}</span>` : f < 0 ? `<span class="dim">Would hold everyone back ${span((i.fly ?? 0) - p.total)}</span>` : `<i class="${f < 0.12 ? 'flip' : ''}" style="--l:${f * 100}%;--c:${col[u.c]}" data-t="${clock(v.t + (i.wait ?? 0))}"></i>`}</button>`,
      )
    },
  )}</div></div>`
}
const EV: Record<string, string> = {
  pivot: C.rival,
  war: C.red,
  truce: C.friend,
  detonation: '#fff',
  cable: C.gold,
  false_alarm: C.red,
  intern: C.gold,
  exile: C.rival,
  treaty: C.friend,
}
export function time(): Raw {
  const v = G.v!
  const end = v.end || G.st!.days * 86400000
  const days = Math.max(1, Math.round(end / 86400000))
  const step = days > 7 ? 2 : 1
  let lastX = -9
  return html`<div id="time"><div class="track"></div><div class="now" style="width:${((v.t / end) * 100).toFixed(2)}%"></div>${Array.from({ length: Math.ceil(days / step) }, (_, i) => raw(`<span style="left:${((i * step * 86400000) / end) * 100}%">${i ? `Day ${i * step}` : 'Start'}</span>`))}${(
    G.slow.marks ?? []
  )
    .slice(-40)
    .map((m) => {
      const q = (m[0] / end) * 100
      if (q - lastX < 0.9 && m[1] !== 'detonation') return ''
      lastX = q
      return raw(
        `<button class="ev" style="left:${q}%;--c:${EV[m[1]] ?? C.dim}" title="${stamp(m[0])}: ${m[2].replace(/"/g, '&quot;').replace(/</g, '&lt;')}" aria-label="${stamp(m[0])}: ${m[2].replace(/"/g, '&quot;').replace(/</g, '&lt;')}"><i></i></button>`,
      )
    })}</div>`
}

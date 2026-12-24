// Everything before and after a match: the title, choosing a country, crises, settings, the lobby.
import { G, load, name, save } from '../state'
import type { PackJ, PackNation, PackScenario, Setup } from '../types'
import type { Lobby } from '../link'
import { act, btn, html, icon, raw, type Raw } from './dom'
export type Screen =
  | ''
  | 'title'
  | 'pick'
  | 'crises'
  | 'settings'
  | 'lobby'
  | 'help'
  | 'pause'
  | 'done'
  | 'sandbox'
  | 'sure'
  | 'clip'
  | 'join'
export interface Best {
  fast: number
  calm: number
  won: number
}
export const M = {
  at: 'title' as Screen,
  from: '' as Screen,
  pack: null as PackJ | null,
  mode: 'flashpoint' as 'flashpoint' | 'sandbox' | 'lobby',
  id: -1,
  q: '',
  hard: 1,
  live: true,
  camp: false,
  server: false,
  voice: false,
  lobby: null as Lobby | null,
  name: load('me', { name: '' }).name,
  code: '',
  sure: null as null | { q: string; o: object },
  clip: '',
  busy: '',
  trace: [] as { t: number; nation: string; goal: string; reasons: string[] }[],
  sx: { a: -1, b: -1, find: '' },
  verify: '',
}
export const best = () => load<{ [k: string]: Best }>('best', {})
export const camp = () => load<{ n: number; mem: { [id: string]: number } }>('campaign', { n: 0, mem: {} })
/** what each leader will remember about you next time */
export function remember(start: number[]) {
  const c = camp()
  const names = G.st!.names
  const now = G.slow.nations ?? []
  now.forEach((q, i) => {
    const d = q[1] - (start[i] ?? q[1])
    const m = Math.round((c.mem[names[i].id] ?? 0) * 0.5 + d * 0.3)
    if (Math.abs(m) >= 3) c.mem[names[i].id] = Math.max(-25, Math.min(25, m))
    else delete c.mem[names[i].id]
  })
  c.n++
  save('campaign', c)
}
export function setup(nation: string): Setup {
  const c = camp()
  return {
    seed: Math.floor(Math.random() * 2 ** 31),
    players: [{ nation, name: M.name || 'You' }],
    mode: M.mode === 'sandbox' ? 'sandbox' : 'flashpoint',
    difficulty: M.hard,
    live_wars_paused: M.live,
    memory: M.camp && M.mode !== 'sandbox' ? Object.entries(c.mem) : [],
  }
}
/** the same crisis for everyone, a new one each Monday */
export function weekly(): PackScenario {
  const s = M.pack!.scenarios.filter((x) => x.kind !== 'tutorial')
  const w = Math.floor((Date.now() / 86400000 + 3) / 7)
  const only = s.filter((x) => x.kind === 'weekly')
  return (only.length ? only : s)[w % (only.length || s.length)]
}
const mins = (ms: number) => `${Math.floor(ms / 60000)}:${String(Math.floor((ms / 1000) % 60)).padStart(2, '0')}`
const close = (to = 'title') => btn('Back', 'go', to, { cls: 'quiet', key: 'Esc' })

export function screen(): Raw | '' {
  switch (M.at) {
    case 'title': {
      const w = weekly()
      const done = !!best().iceland
      return html`<div id="title" class="full scrim"><h1>Brinkline</h1><p class="lead">Fourteen days, one globe, and a clock that slows down when a missile flies. Keep your friends. Do not end the world.</p><div class="modes">${btn('First match: Iceland', 'crisis', 'iceland', { cls: done ? '' : 'main', note: '12 minutes. Six units, one harbour, three suitors' })}${btn('New match', 'choose', 'flashpoint', { cls: done ? 'main' : '', note: '45 minutes. Any of 197 countries' })}${btn('Crises', 'go', 'crises', { note: `This week: ${w.title}` })}${M.server ? btn('Play with others', 'go', 'join', { note: 'One to eight players on one globe' }) : ''}${btn('Sandbox', 'choose', 'sandbox', { note: 'Edit any friendship, start any war, read every mind' })}</div><div class="foot">${btn('How to play', 'go', 'help', { cls: 'quiet' })}${btn('Settings', 'go', 'settings', { cls: 'quiet' })}<span>World pack ${M.pack?.pack ?? ''}. All leaders are invented.</span><claude-share></claude-share></div></div>`
    }
    case 'pick':
      return pick()
    case 'crises': {
      const b = best()
      const w = weekly()
      const row = (s: PackScenario, week = false) => {
        const r = b[s.id]
        return btn(week ? `This week: ${s.title}` : s.title, 'crisis', s.id, {
          note: `${M.pack!.nations.find((n) => n.id === s.nation)?.name}, ${s.minutes} min. ${s.blurb}${r ? ` Best ${mins(r.fast)}, calmest ${r.calm}` : ''}`,
          cls: week ? 'main' : '',
        })
      }
      return html`<div class="full sheet"><div><h1>Crises</h1><p class="dim">Short, hand-made, and winnable without firing. Fastest and calmest are kept on this device.</p><div class="grid">${row(w, true)}${M.pack!.scenarios.filter((s) => s.id !== w.id).map((s) => row(s))}</div><div class="btns">${close()}</div></div></div>`
    }
    case 'settings': {
      const s = G.set
      const sl = (k: string, l: string, v: number, a: number, z: number, st: number) =>
        raw(
          `<label><span>${l}</span><input type="range" id="set-${k}" data-set="${k}" min="${a}" max="${z}" step="${st}" value="${v}"></label>`,
        )
      const ck = (k: string, l: string, v: boolean) =>
        raw(
          `<label><span>${l}</span><input type="checkbox" id="set-${k}" data-set="${k}" ${v ? 'checked' : ''}></label>`,
        )
      return html`<div class="full sheet"><div><h1>Settings</h1><div style="margin-top:10px">${sl('sound', 'Sounds', s.sound, 0, 1, 0.05)}${sl('music', 'Music', s.music, 0, 1, 0.05)}${sl('text', `Text size, ${Math.round(s.text * 100)}%`, s.text, 0.9, 1.5, 0.05)}${ck('twins', 'Write down every sound', s.twins)}${ck('flash', 'Bright flashes', s.flash)}${ck('motion', 'Movement', s.motion)}${raw(`<label><span>Panels for the left hand</span><input type="checkbox" id="set-hand" data-set="hand" ${s.hand === 'left' ? 'checked' : ''}></label>`)}</div>${camp().n ? html`<p class="dim" style="margin-top:14px">Campaign: ${camp().n} linked ${camp().n === 1 ? 'match' : 'matches'}, ${Object.keys(camp().mem).length} leaders remember you. ${btn('Forget it all', 'forget', null, { cls: 'quiet' })}</p>` : ''}<div class="btns">${btn('Done', 'go', M.from || 'title', { cls: 'main' })}</div></div></div>`
    }
    case 'help':
      return html`<div class="full sheet"><div class="wide"><h1>How to play</h1><div class="grid" style="grid-template-columns:repeat(auto-fit,minmax(250px,1fr));gap:6px 34px;margin-top:12px"><div><h3>What wins</h3><p>Three secret agendas are worth 150 each. Surviving, keeping friends and showing restraint make up the rest. If Midnight reaches 100, everyone scores nothing.</p></div><div><h3>Friends</h3><p>Every score is a list of reasons. Click a country to read it. Blue circles are friends, orange diamonds are rivals, grey squares are neither.</p></div><div><h3>When a friend wavers</h3><p>A yellow ring means its government is wobbling. You have about 36 hours. Aid, exercises and a phone call can talk it round.</p></div><div><h3>Contacts</h3><p>Under 60% you do not know whose it is. Look longer, from more places, before you shoot.</p></div><div><h3>The ladder</h3><p>Force costs Will. Each rung allows the next thing. Skipping a rung doubles the price, and stepping back is always free of shame.</p></div><div><h3>A launch</h3><p>Five buttons and less than a minute. Some warnings are wrong. Nobody will tell you how many.</p></div></div><h3 class="dim" style="font-weight:500;margin-top:16px">Hands</h3><p>Drag to turn, scroll or pinch to zoom, right-click to send. Space pauses, Backspace flies back, Esc closes. M move, F strike, P ping, H home, C call, N next alert, Tab next unit, arrows and + - for the camera, Alt-drag to tilt. A controller works too.</p><div class="btns">${btn('Got it', 'go', M.from || 'title', { cls: 'main' })}</div></div></div>`
    case 'pause':
      return html`<div class="full sheet"><div><h1>${G.v?.solo ? 'Paused' : 'Menu'}</h1><div class="grid">${btn('Back to the match', 'go', '', { cls: 'main' })}${btn('How to play', 'go', 'help')}${btn('Settings', 'go', 'settings')}${M.voice && M.lobby ? btn(M.lobby.hosted ? 'Hosted hotline: on' : 'Hosted hotline: off', 'voice', !M.lobby.hosted, { note: 'Whether your hotline text goes to a hosted language model' }) : ''}${G.v?.solo ? btn('Save the replay file', 'replay', null, { note: M.verify || 'Pack, seed and every order. It plays back the same match' }) : ''}${btn('Leave the match', 'quit')}</div></div></div>`
    case 'sure':
      return html`<div class="full sheet"><div style="width:min(430px,100%)"><h1>Are you sure?</h1><p style="margin-top:8px;font-size:1.1rem">${M.sure?.q}</p><div class="btns">${btn('Do it', 'sureyes', null, { cls: 'hot' })}${btn('No', 'go', '', { cls: 'main' })}</div></div></div>`
    case 'clip':
      return html`<div class="full sheet"><div class="wide"><h1>Your clip</h1>${raw(`<video src="${M.clip}" controls playsinline style="width:100%;margin-top:10px;background:#000"></video>`)}<div class="btns">${btn('Save to this device', 'keepclip', null, { cls: 'main' })}${btn('Close', 'go', '')}</div></div></div>`
    case 'done': {
      const c = G.slow.crisis!
      const b = best()[c.id]
      return html`<div class="full sheet"><div><h1>${c.won ? 'It held' : 'It did not hold'}</h1><p style="font-size:1.15rem;margin-top:8px">${c.win_text}</p><div class="rows" style="margin-top:14px"><div><span>Time</span><span class="r mono">${mins(c.real)}</span></div><div><span>Highest tension</span><span class="r mono">${Math.round(c.peak)}</span></div>${b ? html`<div><span>Your best</span><span class="r mono">${mins(b.fast)}, calmest ${b.calm}</span></div>` : ''}</div><div class="btns">${btn('What really happened', 'reveal', null, { cls: 'main' })}${btn('Try again', 'crisis', c.id)}${btn('Done', 'quit')}</div></div></div>`
    }
    case 'join':
      return html`<div class="full sheet"><div><h1>Play with others</h1><p class="dim">The server runs the match and sends each player only what they could know.</p>${raw(`<label><span>Your name</span><input id="me" data-m="name" maxlength="24" autocomplete="nickname"></label><label><span>Match code</span><input id="code" data-m="code" maxlength="6" autocomplete="off" placeholder="Leave empty to host" style="text-transform:uppercase"></label>`)}${M.busy ? html`<p class="bad" style="margin-top:10px">${M.busy}</p>` : ''}<div class="btns">${btn('Go', 'join', null, { cls: 'main' })}${Date.now() - load('seat', { t: 0 }).t < 3600000 ? btn(`Back to ${load('seat', { c: '' }).c}`, 'rejoin') : ''}${close()}</div></div></div>`
    case 'lobby': {
      const l = M.lobby
      if (!l)
        return html`<div class="full sheet"><div><h1>Joining</h1><p class="dim">${M.busy || 'Finding the match'}</p><div class="btns">${btn('Cancel', 'leave')}</div></div></div>`
      return html`<div class="full sheet"><div><h1>Match ${l.code}</h1><p class="dim">Give this code to your friends. Countries nobody picks are run by AI.</p><div class="rows" style="margin-top:12px">${l.players.map((p, i) => html`<div><span>${p.name}${i === l.you ? ' (you)' : ''}</span><span class="r">${p.nation ? (M.pack!.nations.find((n) => n.id === p.nation)?.name ?? p.nation) : html`<span class="dim">choosing</span>`}</span></div>`)}</div>${M.voice ? html`<div class="note"><b>Hotline text goes to a hosted language model</b><br>It only words the replies. The rules decide them. It is ${l.hosted ? 'on' : 'off'} for you.<div class="btns">${btn(l.hosted ? 'Keep my words here' : 'Allow it for me', 'voice', !l.hosted)}</div></div>` : ''}<div class="btns">${btn('Choose a country', 'choose', 'lobby', { cls: l.players[l.you]?.nation ? '' : 'main' })}${l.host ? btn('Start the match', 'begin', null, { cls: 'main', off: !l.players.every((p) => p.nation) && 'Everyone needs a country' }) : html`<span class="dim" style="align-self:center">Waiting for the host</span>`}${btn(M.busy === 'copied' ? 'Link copied' : 'Copy the link', 'invite')}${btn('Leave', 'leave', null, { cls: 'quiet' })}</div></div></div>`
    }
    case 'sandbox':
      return sandbox()
    default:
      return ''
  }
}
const own = (n: PackNation) => {
  const p = M.pack!
  void p
  const f = n.forces
  return [
    ['Missiles', f.missiles],
    ['Ships', f.ships],
    ['Submarines', f.subs],
    ['Fighters', f.fighters],
    ['Bombers', f.bombers],
  ] as const
}
const TIER = ['', 'a superpower', 'a major power', 'a regional power', 'a minor power', 'a micro state']
function pick(): Raw {
  const ns = M.pack!.nations
  const n = ns[M.id]
  const q = M.q.trim().toLowerCase()
  const list = (
    q
      ? ns.map((x, i) => [x, i] as const).filter(([x]) => x.name.toLowerCase().includes(q) || x.id.toLowerCase() === q)
      : ns
          .map((x, i) => [x, i] as const)
          .filter(([x]) => ['ISL', 'GBR', 'TUR', 'MNG', 'SGP', 'IND', 'NOR', 'BRA'].includes(x.id))
  ).slice(0, 12)
  const coast = !!G.st?.bases.some((b) => b[0] === M.id && b[1] === 'port')
  const host = n?.navy_host ? ns.find((x) => x.id === n.navy_host) : null
  const rel = G.lens?.rel
  const worst = rel
    ? rel
        .map((r, i) => [r[1], i, ns[i].tier] as const)
        .filter((r) => r[1] !== M.id && r[2] <= 3)
        .sort((a, b) => a[0] - b[0])[0]
    : null
  const watch = n
    ? host
      ? `If ${host.name} drops below Friend, your navy is interned there.`
      : worst && worst[0] <= -25
        ? `${ns[worst[1]].name} starts at ${worst[0]}. ${worst[0] <= -60 ? 'That is an enemy, not a rival.' : 'Watch them first.'}`
        : n.nukes
          ? 'People count your weapons before they count your promises.'
          : 'Nobody hates you yet. Nobody owes you either.'
    : ''
  return html`<div id="pick" class="full"><header><h1>Choose a country</h1><p>${ns.length} available. Drag the globe or type a name</p>${raw(`<input id="q" data-m="q" placeholder="Type a name" autocomplete="off" aria-label="Type a name">`)}<div class="list">${list.map(([x, i]) => html`<button class="${i === M.id ? 'sel' : ''}" ${act('see', i)}><span>${x.name}</span><span class="dim">Tier ${x.tier}</span></button>`)}</div><div class="btns">${btn('Back', 'go', M.mode === 'lobby' ? 'lobby' : 'title', { cls: 'quiet' })}</div></header>
  ${n ? html`<div class="side panel"><div class="sub">Tier ${n.tier}, ${coast ? 'on the coast' : 'no coast'}, ${n.nukes ? `${n.nukes} nuclear packages` : 'no nuclear weapons'}</div><h1>${n.name}</h1><p>${n.blurb ?? `${n.region}. ${TIER[n.tier].charAt(0).toUpperCase() + TIER[n.tier].slice(1)} with its own idea of who its friends are.`}</p><h3>Forces</h3><div class="rows">${own(n).map(([l, k]) => html`<div><span>${l}</span><span class="boxes" aria-label="${k}">${raw('<i></i>'.repeat(k))}</span></div>`)}</div>${n.trait ? html`<h3>Signature trait: ${n.trait.name.toLowerCase()}</h3><p>${n.trait.effect}</p>` : ''}<h3>Watch out for</h3><p>${watch}</p>${M.mode === 'lobby' ? '' : html`<h3>The other 196</h3><div class="units">${['Gentle', 'Fair', 'Ruthless'].map((l, i) => btn(l, 'hard', i, { cls: M.hard === i ? 'on' : '' }))}</div><div class="btns" style="margin-top:6px">${btn(M.live ? "Today's wars start under a ceasefire" : "Today's wars start hot", 'live', !M.live, { cls: 'quiet' })}${camp().n && M.mode === 'flashpoint' ? btn(M.camp ? `Campaign on: ${Object.keys(camp().mem).length} leaders remember you` : 'Continue the campaign', 'camp', !M.camp, { cls: 'quiet' }) : ''}</div>`}${btn(`Play ${n.name}`, 'play', n.id, { cls: 'main go' })}</div>` : ''}</div>`
}
function sandbox(): Raw {
  const x = M.sx
  const o = (k: 'a' | 'b') =>
    raw(
      `<select id="sx-${k}" data-sx="${k}" aria-label="Country">${G.st!.names.map((n, i) => [n.name, i] as const)
        .sort((p, q) => p[0].localeCompare(q[0]))
        .map(([n, i]) => `<option value="${i}" ${x[k] === i ? 'selected' : ''}>${n.replace(/</g, '')}</option>`)
        .join('')}</select>`,
    )
  const sb = (l: string, op: object, note = '') => btn(l, 'order', { do: 'sandbox', op }, { note })
  return html`<div class="full sheet"><div class="wide"><h1>Sandbox</h1><div class="grid" style="grid-template-columns:repeat(auto-fit,minmax(270px,1fr));gap:18px 28px"><div><h3>Two countries</h3><div style="display:grid;gap:6px;margin:6px 0">${o('a')}${o('b')}</div><div class="units">${[-80, -40, 0, 40, 80].map((s) => sb(`${s > 0 ? '+' : ''}${s}`, { score: { a: x.a, b: x.b, score: s } }))}</div><div class="btns">${sb('Start a war', { war: { a: x.a, b: x.b } })}${sb('Make peace', { peace: { a: x.a, b: x.b } })}${sb(`${name(x.a)} pivots to ${name(x.b)}`, { pivot: { nation: x.a, partner: x.b } })}</div><h3 style="margin-top:16px">You</h3><div class="btns" style="margin-top:4px">${sb('+500 Budget, full Will', { budget: { amount: 500 } })}${sb(`False alarm from ${name(x.a)}`, { alarm: { suspect: x.a } })}${sb('See everything', { reveal: { on: true } })}${sb('Hide it again', { reveal: { on: false } })}${sb('End the match', 'end' as unknown as object)}</div></div>
  <div><h3>Why they did it</h3>${raw(`<input id="find" data-sx="find" placeholder="Search reasons, goals" autocomplete="off" aria-label="Search the AI's reasons">`)}<div class="rows" data-scroll="trace" style="max-height:46vh;overflow:auto;margin-top:6px">${M.trace.map((t) => html`<div style="display:block"><b>${t.nation}</b> ${t.goal} <span class="dim mono">d${Math.floor(t.t / 86400000)} ${String(Math.floor((t.t / 3600000) % 24)).padStart(2, '0')}h</span><br><small>${t.reasons.join('. ')}</small></div>`)}</div></div></div><div class="btns">${btn('Close', 'go', '', { cls: 'main' })}</div></div></div>`
}
void icon

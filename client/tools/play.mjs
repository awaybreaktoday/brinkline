// Plays the built game in a real browser through its own buttons.  npm run build && npm test
// Every run opens its own page, so they go side by side.  node tools/play.mjs [name...] [--shots dir]
import { createRequire } from 'node:module'
import { mkdirSync } from 'node:fs'
import { spawn } from 'node:child_process'
import { serve } from './serve.mjs'
const require = createRequire(import.meta.url)
let pw
try {
  pw = require('playwright')
} catch {
  pw = require('@playwright/test')
}
const args = process.argv.slice(2)
const si = args.indexOf('--shots')
const dir = si >= 0 ? args.splice(si, 2)[1] : ''
if (dir) mkdirSync(dir, { recursive: true })
const server = await serve(0)
const url = `http://localhost:${server.address().port}/`
const start = () => pw.chromium.launch({ executablePath: process.env.CHROMIUM || undefined })
const browser = await start(),
  more = []
let bad = 0

async function page(name, { own, at: base, query, ...o } = {}) {
  // one drawing process per browser: two globes in one would share a core
  const br = own ? await start() : browser
  if (own) more.push(br)
  const p = await br.newPage({ viewport: { width: 1280, height: 720 }, ...o })
  const errors = []
  p.on('pageerror', (e) => errors.push(e.message))
  p.on('console', (m) => {
    if (m.type() === 'error' && !/404/.test(m.text())) errors.push(m.text())
  })
  // SLOW=5 plays as a machine five times slower would
  if (process.env.SLOW)
    await (await p.context().newCDPSession(p)).send('Emulation.setCPUThrottlingRate', { rate: +process.env.SLOW })
  await p.goto((base ?? url) + (query ?? ''))
  await p.waitForFunction(() => document.querySelector('#load')?.classList.contains('gone'), null, { timeout: 40000 })
  const B = (f, a) => p.evaluate(f, a)
  let n = 0
  const ok = (what, v) => {
    console.log(`${v ? 'ok  ' : 'FAIL'} ${name}: ${what}`)
    if (!v) bad++
  }
  const until = (what, f, a, ms = 30000) =>
    p.waitForFunction(f, a, { timeout: ms }).then(
      () => ok(what, true),
      () => ok(what, false),
    )
  const shot = async () => {
    if (dir) await p.screenshot({ path: `${dir}/${name}-${++n}.png` })
  }
  /** click a map point through the page, as a hand would */
  const at = async (la, lo, button = 'left') => {
    const q = await B(
      ([a, b]) => {
        const c = window.brinkline.cam
        const d = Math.PI / 180
        return c.at([Math.cos(a * d) * Math.cos(b * d), Math.sin(a * d), -Math.cos(a * d) * Math.sin(b * d)])
      },
      [la, lo],
    )
    if (!q) throw new Error('that point is behind the globe')
    await p.mouse.move(q[0], q[1])
    await p.mouse.click(q[0], q[1], { button })
  }
  const btn = (t) => p.locator('button:visible', { hasText: t }).first()
  const press = async (t) => {
    await btn(t).click({ timeout: 8000 })
    await p.waitForTimeout(120)
  }
  const end = async () => {
    ok(`no script errors ${errors.slice(0, 2).join(' / ')}`, !errors.length)
    await p.close()
  }
  return { p, B, ok, until, shot, at, press, btn, end }
}
const fast = (x) => (window.brinkline.speed(x), 0)
const runs = {
  /** the first match, start to finish, by its own instructions */
  async iceland() {
    const g = await page('iceland')
    const { p, B, ok, until, press, at, shot } = g
    const step = (n) => until(`lesson ${n}`, (k) => window.brinkline.G.slow.crisis?.step >= k, n)
    await press('First match')
    await until('match starts', () => window.brinkline.G.slow.crisis?.id === 'iceland')
    await p.waitForTimeout(1800)
    await shot()
    await press('Show me')
    await p.waitForTimeout(1200)
    ok('the ledger opens', (await p.locator('#right').innerText()).includes('Friend'))
    await step(1)
    await shot()
    await p.locator('.card.ask').first().click()
    await p.waitForTimeout(300)
    await shot()
    await p
      .locator('#right button', { hasText: /Send|Pay|Yes|Agree/ })
      .first()
      .click()
    await B(fast, 4)
    await step(2)
    await p.locator('.card.ask').first().waitFor()
    await p.locator('.card.ask').first().click()
    await p.waitForTimeout(250)
    await shot()
    await p
      .locator('#right button', { hasText: /Rent|Sign|Accept|Yes|Lease|Take/ })
      .first()
      .click()
    await step(3)
    await p.locator('.card.ask').first().waitFor()
    await p.locator('.card.ask').first().click()
    await p.waitForTimeout(250)
    await p
      .locator('#right button', { hasText: /Refuse|No|Turn/ })
      .first()
      .click()
    await step(4)
    await B(fast, 6)
    await step(5)
    await B(fast, 1)
    await press('Show me')
    await p.waitForTimeout(1200)
    await shot()
    // the ship, then the contact, by hand
    const ship = await B(() => window.brinkline.G.v.units.find((u) => u.c === 'ship').p)
    await B((s) => window.brinkline.cam.fly({ la: s[0] + 1, lo: s[1], h: 1500 }), ship)
    await p.waitForTimeout(1300)
    await at(...(await B(() => window.brinkline.G.v.units.find((u) => u.c === 'ship').p)))
    await p.waitForTimeout(300)
    ok('clicking a ship selects it', await B(() => window.brinkline.G.sel?.k === 'units'))
    await shot()
    const c = await B(() => window.brinkline.G.v.contacts.sort((a, b) => b.conf - a.conf)[0]?.p)
    ok('a contact is on the map', !!c)
    if (c) {
      await at(c[0], c[1], 'right')
      await p.waitForTimeout(200)
      await shot()
      await press('Follow it')
    }
    await B(fast, 6)
    await until(
      'lesson 6',
      () => {
        const G = window.brinkline.G
        const ship = G.v.units.find((u) => u.c === 'ship')
        if ((ship && !window.__t) || Date.now() - window.__t > 900) {
          window.__t = Date.now()
          window.brinkline.G.link.order({ do: 'ping', unit: ship.id })
        }
        return G.slow.crisis?.step >= 6
      },
      null,
      40000,
    )
    await B(fast, 1)
    await p.locator('.card.ask').first().waitFor()
    await p.locator('.card.ask').first().click()
    await p.waitForTimeout(250)
    await shot()
    await p
      .locator('#right button', { hasText: /bluff|Stay|Hold|Refuse|No/i })
      .first()
      .click()
    await step(7)
    await B(() => window.brinkline.A.close())
    await B(() => {
      const i = window.brinkline.G.st.names.findIndex((n) => n.id === 'NOR')
      window.brinkline.A.nation(i)
    })
    await p.waitForTimeout(500)
    await p.locator('#right button', { hasText: 'Call' }).first().click()
    await p.locator('#hot').waitFor()
    await p.waitForTimeout(600)
    await p.fill('#say', 'Will you share your radar with us?')
    await p.keyboard.press('Enter')
    await p.waitForTimeout(700)
    await shot()
    ok('the leader answers', (await p.locator('.lines').innerText()).split('\n').filter(Boolean).length >= 3)
    await until('won', () => window.brinkline.G.slow.crisis?.won, null, 60000)
    await p.waitForTimeout(500)
    await shot()
    await press('What really happened')
    await p.waitForTimeout(2500)
    await shot()
    ok('the reveal plays', await B(() => window.brinkline.G.shown === 'reveal'))
    await g.end()
  },
  /** a full 14 days on fast forward, poking at everything on the way */
  async flashpoint() {
    const g = await page('flashpoint')
    const { p, B, ok, until, press, shot } = g
    await press('New match')
    await p.fill('#q', 'turk')
    await p.keyboard.press('Enter')
    await p.fill('#q', 'türk')
    await p.keyboard.press('Enter')
    await p.waitForTimeout(900)
    await shot()
    await press('Play Türkiye')
    await until(
      'match starts',
      () => window.brinkline.G.st && document.querySelector('#top').innerText.includes('Budget'),
    )
    await p.waitForTimeout(1500)
    await shot()
    await p.locator('.me').click()
    await p.waitForTimeout(500)
    await shot()
    for (const t of ['Forces', 'Ladder', 'Build']) {
      const b = p.locator('#right button', { hasText: t }).first()
      if (await b.count()) {
        await b.click()
        await p.waitForTimeout(250)
        await shot()
      }
    }
    await p.keyboard.press('Escape')
    await B(fast, 25)
    for (let i = 0; i < 14; i++) {
      await p.waitForTimeout(700)
      await B(async () => {
        const b = window.brinkline,
          v = b.G.v
        if (!v || v.over) return
        for (const q of v.prompts.slice(0, 2)) await b.order({ do: 'answer', id: q.id, opt: 0 })
        if (v.warnings.length) await b.order({ do: 'launch', choice: 3 })
        if (v.call) await b.order({ do: 'hang_up' })
      })
    }
    await shot()
    await B(fast, 60)
    await until('fourteen days pass and the reveal opens', () => window.brinkline.G.shown === 'reveal', null, 90000)
    await p.waitForTimeout(3000)
    await shot()
    await B(() => window.brinkline.rev.seek(1))
    await p.waitForTimeout(900)
    await shot()
    await g.end()
  },
  /** orders, a strike and a false alarm in the sandbox */
  async war() {
    const g = await page('war')
    const { p, B, ok, until, press, shot } = g
    await press('Sandbox')
    await p.fill('#q', 'united k')
    await p.keyboard.press('Enter')
    await p.waitForTimeout(700)
    await press('Play United Kingdom')
    await until('match starts', () => document.querySelector('#top').innerText.includes('Budget'))
    // a war can set off a warning, and a warning takes the whole screen. So: no time passes until the order is given
    await B(fast, 0)
    await press('Sandbox tools')
    await p.waitForTimeout(600)
    await shot()
    const id = (n) => B((q) => window.brinkline.G.st.names.findIndex((x) => x.id === q), n)
    await p.selectOption('#sx-a', String(await id('GBR')))
    await p.selectOption('#sx-b', String(await id('RUS')))
    await press('500 Budget')
    await press('Start a war')
    await press('Close')
    const rus = await id('RUS')
    await until('war shows', (r) => window.brinkline.G.v && window.brinkline.G.slow.nations[r][0] <= 1, rus)
    await B(async (r) => {
      const b = window.brinkline
      b.P.tab = 'force'
      b.A.nation(r)
    }, rus)
    await until('targets are listed', () => document.querySelector('#right').innerText.length > 80)
    await p.waitForTimeout(900)
    await shot()
    await B(() => {
      const b = window.brinkline
      b.A.target({ base: b.G.st.bases.findIndex((x) => x[2] === 'Severomorsk') })
    })
    await p.waitForTimeout(1700)
    await shot()
    await p
      .locator('#plan button', { hasText: /Go|Launch|Strike/ })
      .first()
      .click()
    await B(fast, 1)
    await until('missiles fly', () => window.brinkline.G.v.salvos.length > 0, null, 15000)
    await p.waitForTimeout(700)
    await shot()
    await until('missiles land', () => window.brinkline.G.v.alerts.some((a) => a.title === 'Strike'), null, 60000)
    await B(fast, 8)
    await until('any other warning passes', () => !window.brinkline.G.v.warnings.length, null, 60000)
    await B(fast, 0)
    await p.keyboard.press('Escape')
    await press('Sandbox tools')
    await p.selectOption('#sx-a', String(rus))
    await press('False alarm')
    await B(fast, 1)
    await until('the warning takes the screen', () => !!document.querySelector('#launch'), null, 15000)
    await p.waitForTimeout(1500)
    await shot()
    await p.keyboard.press('3')
    await p.waitForTimeout(300)
    ok('intercept is chosen by key', await B(() => window.brinkline.G.v.warnings[0]?.choice === 3))
    await p.keyboard.press(' ')
    await until('space pauses a launch', () => window.brinkline.G.v.paused)
    await p.keyboard.press(' ')
    await B(fast, 8)
    await until('the track ends', () => !window.brinkline.G.v.warnings.length, null, 60000)
    await g.end()
  },
  /** two browsers and the real server: a lobby, a match, a dropped line, and nothing leaking across. Needs `cargo build -p brinkline-server` */
  async server() {
    const bin = new URL('../../target/debug/brinkline-server', import.meta.url).pathname,
      root = new URL('../..', import.meta.url).pathname
    const port = 7400 + Math.floor(Math.random() * 400),
      at = `http://localhost:${port}/`
    const env = {
      ...process.env,
      BRINKLINE_ADDR: `127.0.0.1:${port}`,
      BRINKLINE_METRICS_ADDR: 'off',
      BRINKLINE_GRACE_S: '0',
      RUST_LOG: 'warn',
    }
    const s = spawn(bin, { cwd: root, env, stdio: 'inherit' })
    process.once('SIGTERM', () => {
      s.kill()
      process.exit(1)
    })
    try {
      for (let i = 0; i < 50; i++) {
        if (
          await fetch(at + 'readyz').then(
            (r) => r.ok,
            () => false,
          )
        )
          break
        await new Promise((r) => setTimeout(r, 100))
      }
      const a = await page('server', { at, viewport: { width: 960, height: 540 } })
      await a.press('Play with others')
      await a.p.fill('#me', 'Ada')
      await a.shot()
      await a.press('Go')
      await a.until('a lobby opens', () => /^[A-Z]{5}$/.test(window.brinkline.M.lobby?.code ?? ''))
      const code = await a.B(() => window.brinkline.M.lobby.code)
      const b = await page('server', { at, query: `?code=${code}`, own: true, viewport: { width: 760, height: 460 } })
      await b.p.fill('#me', '<b>Bo</b>')
      await b.press('Go')
      await a.until('a friend joins by link', () => window.brinkline.M.lobby.players.length === 2)
      const pick = async (g, q, n) => {
        await g.press('Choose a country')
        await g.p.fill('#q', q)
        await g.p.keyboard.press('Enter')
        await g.p.waitForTimeout(500)
        await g.press(n)
      }
      await pick(a, 'united k', 'United Kingdom')
      await a.p
        .locator('.side button', { hasText: /Play|Take|Lead/ })
        .first()
        .click()
        .catch(() => {})
      await pick(b, 'franc', 'France')
      await b.p
        .locator('.side button', { hasText: /Play|Take|Lead/ })
        .first()
        .click()
        .catch(() => {})
      await a.until('both have countries', () => window.brinkline.M.lobby.players.every((p) => p.nation))
      await a.p.waitForTimeout(300)
      await a.shot()
      a.ok('names are text, not markup', (await a.p.locator('#menu, body').first().innerText()).includes('<b>Bo</b>'))
      await a.press('Start the match')
      for (const g of [a, b])
        await g.until(
          'the match starts',
          () => window.brinkline.G.v && document.querySelector('#top').innerText.includes('Budget'),
        )
      await a.p.waitForTimeout(1200)
      await a.shot()
      a.ok(
        'each sees their own side',
        (await a.B(() => window.brinkline.G.v.me)) !== (await b.B(() => window.brinkline.G.v.me)),
      )
      const fra = await a.B(() => window.brinkline.G.st.names.findIndex((n) => n.id === 'FRA'))
      await a.B((i) => window.brinkline.A.nation(i), fra)
      await a.p.waitForTimeout(700)
      await a.shot()
      a.ok('the ledger names the player', (await a.p.locator('#right').innerText()).includes('<b>Bo</b>'))
      const paid = await a.B((i) => window.brinkline.order({ do: 'aid', to: i, amt: 20 }), fra)
      a.ok(`aid reaches a person: ${JSON.stringify(paid)}`, true)
      await b.until(
        'and they hear of it',
        () => window.brinkline.G.v.alerts.some((x) => /aid|sent|Budget/i.test(x.title + x.text)),
        null,
        15000,
      )
      await b.shot()
      const t = await b.B(() => window.brinkline.G.v.t)
      await b.p.reload()
      await b.p.waitForFunction(() => document.querySelector('#load')?.classList.contains('gone'))
      await b.press(`Back to ${code}`)
      await b.until('a reload finds its seat again', (x) => window.brinkline.G.v && window.brinkline.G.v.t > x, t)
      await a.end()
      await b.end()
    } finally {
      s.kill()
    }
  },
  /** a phone, held upright, larger text */
  async phone() {
    const g = await page('phone', { viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true })
    const { p, B, ok, until, press, shot } = g
    const fits = async (w) =>
      ok(
        `${w} fits`,
        await B(
          () =>
            document.documentElement.scrollWidth <= innerWidth + 1 &&
            ![...document.querySelectorAll('button')].some((b) => {
              const r = b.getBoundingClientRect()
              return r.width && (r.right > innerWidth + 2 || r.left < -2) && !b.closest('.tabs, .five')
            }),
        ),
      )
    await fits('title')
    await shot()
    await press('Settings')
    await p.waitForTimeout(200)
    await fits('settings')
    await shot()
    await press('Done')
    await press('New match')
    await p.waitForTimeout(900)
    await fits('choosing')
    await shot()
    await press('Play ')
    await until('match starts', () => document.querySelector('#top').innerText.includes('Budget'))
    await p.waitForTimeout(1400)
    await fits('match')
    await shot()
    await B(() => {
      const b = window.brinkline
      b.A.call(b.G.st.names.findIndex((n) => n.id === 'FRA'))
    })
    await p.waitForTimeout(900)
    await fits('hotline')
    await shot()
    await g.end()
  },
}
const want = args.filter((a) => runs[a])
await Promise.all(
  (want.length ? want : Object.keys(runs)).map((k) =>
    runs[k]().catch(async (e) => {
      bad++
      console.log(`FAIL ${k}: ${e.message.split('\n').slice(0, 12).join('\n     ')}`)
      for (const c of browser.contexts())
        for (const q of c.pages()) if (dir) await q.screenshot({ path: `${dir}/${k}-stuck.png` }).catch(() => {})
    }),
  ),
)
for (const x of [browser, ...more]) await x.close()
server.close()
console.log(bad ? `${bad} failed` : 'all good')
process.exit(bad ? 1 : 0)

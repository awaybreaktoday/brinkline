// The same match must come out of the server build and the browser build, to the last bit.
//   node tools/replay.mjs     (needs public/brinkline.wasm and public/pack.json, which `npm run core` makes)
import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
const root = fileURLToPath(new URL('../..', import.meta.url))
const cli = (...a) =>
  execFileSync('cargo', ['run', '-q', '--release', '-p', 'brinkline-cli', '--', ...a], {
    cwd: root,
    encoding: 'utf8',
  }).trim()
const dir = mkdtempSync(join(tmpdir(), 'brinkline-'))
const pack = readFileSync(root + 'client/public/pack.json', 'utf8')
const c = (await WebAssembly.instantiate(readFileSync(root + 'client/public/brinkline.wasm'), {})).instance.exports
const put = (s) => {
  const b = new TextEncoder().encode(s)
  const p = c.alloc(b.length)
  new Uint8Array(c.memory.buffer, p, b.length).set(b)
  return [p, b.length]
}
const get = (n) => new TextDecoder().decode(new Uint8Array(c.memory.buffer, c.out(), n))
let bad = 0
const ok = (w, v, x = '') => {
  console.log(`${v ? 'ok  ' : 'FAIL'} ${w} ${x}`)
  if (!v) bad++
}
// recorded here, replayed there
cli('record', 'worldpack/2026-12', join(dir, 'a.json'), '-s', '11')
const v = JSON.parse(get(c.verify(...put(pack), ...put(readFileSync(join(dir, 'a.json'), 'utf8')))))
ok('a native match replays in WebAssembly', v.same === true, JSON.stringify(v).slice(0, 160))
// played there with orders, replayed here
const err = get(
  c.start(
    ...put(pack),
    ...put(
      JSON.stringify({
        seed: 77,
        players: [{ nation: 'TUR', name: 'T' }],
        mode: 'flashpoint',
        difficulty: 2,
        memory: [],
      }),
    ),
  ),
)
if (err) throw new Error(err)
const view = () => JSON.parse(get(c.view(1)))
const order = (o) => JSON.parse(get(c.order(...put(JSON.stringify(o)))))
let sent = 0
for (let i = 0; i < 700; i++) {
  if (!c.tick(30)) break
  if (i % 9) continue
  const w = view()
  for (const q of w.prompts.slice(0, 2)) {
    order({ do: 'answer', id: q.id, opt: i % 3 })
    sent++
  }
  if (w.warnings.length) order({ do: 'launch', choice: 3 })
  const s = w.units.find((u) => u.c === 'ship' && u.st === 'ready')
  if (s && i % 45 === 0) {
    order({ do: 'move', units: [s.id], lat: 35 + (i % 7), lon: 20 + (i % 11) })
    sent++
  }
  if (i === 90) {
    order({ do: 'call', to: 4 })
    order({ do: 'say', text: 'Will you share your radar?' })
    order({ do: 'hang_up' })
  }
}
writeFileSync(join(dir, 'b.json'), get(c.replay()))
let out = '',
  good = true
try {
  out = cli('replay', 'worldpack/2026-12', join(dir, 'b.json'))
} catch (e) {
  good = false
  out = String(e.stderr || e.message)
}
ok(`a browser match with ${sent} orders replays natively`, good && sent > 10, out.split('\n').pop())
rmSync(dir, { recursive: true })
process.exit(bad ? 1 : 0)

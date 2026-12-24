// The match, running off the main thread. Only strings cross the line, exactly as they would from a server.
/// <reference lib="webworker" />
interface Core {
  memory: WebAssembly.Memory
  alloc(n: number): number
  out(): number
  start(a: number, b: number, c: number, d: number): number
  tick(n: number): number
  view(f: number): number
  order(p: number, n: number): number
  query(p: number, n: number): number
  replay(): number
  verify(a: number, b: number, c: number, d: number): number
}
let c: Core | null = null
const enc = new TextEncoder(),
  dec = new TextDecoder()
let live = false,
  speed = 1,
  acc = 0,
  last = 0,
  n = 0,
  dirty = false
const put = (s: string): [number, number] => {
  const b = enc.encode(s)
  const p = c!.alloc(b.length)
  new Uint8Array(c!.memory.buffer, p, b.length).set(b)
  return [p, b.length]
}
const get = (len: number) => dec.decode(new Uint8Array(c!.memory.buffer, c!.out(), len))
const show = (full: boolean) => postMessage({ t: 'view', v: get(c!.view(full ? 1 : 0)) })
function loop() {
  if (!live || !c) return
  const now = performance.now()
  acc = Math.min(acc + (now - last) * speed, 1200 * Math.max(1, speed))
  last = now
  let ran = 0
  while (acc >= 100 && ran < 60 * speed) {
    acc -= 100
    ran++
    n++
    if (!c.tick(1)) {
      live = false
      show(true)
      return
    }
    if (speed <= 1 && n % 2 === 0) {
      show(dirty || n % 10 === 0)
      dirty = false
    }
  }
  if (speed > 1 && ran) {
    show(dirty || n % 4 === 0)
    dirty = false
  }
}
setInterval(loop, 50)
onmessage = async (e: MessageEvent) => {
  const m = e.data
  if (m.t === 'start') {
    try {
      if (!c) {
        const r = await fetch(m.wasm)
        if (!r.ok) throw new Error(`core: ${r.status}`)
        c = (await WebAssembly.instantiate(await r.arrayBuffer(), {})).instance.exports as unknown as Core
      }
      const err = get(c.start(...put(m.pack), ...put(JSON.stringify(m.setup))))
      if (err) throw new Error(err)
      live = true
      acc = 0
      n = 0
      last = performance.now()
      postMessage({ t: 'ready' })
      show(true)
    } catch (x) {
      postMessage({ t: 'fail', why: String((x as Error).message ?? x) })
    }
  } else if (!c) return
  else if (m.t === 'order') {
    const r = get(c.order(...put(JSON.stringify(m.o))))
    postMessage({ t: 'reply', id: m.id, r: JSON.parse(r) })
    dirty = true
    show(true)
  } else if (m.t === 'query')
    postMessage({ t: 'reply', id: m.id, r: JSON.parse(get(c.query(...put(JSON.stringify(m.q))))) })
  else if (m.t === 'speed') speed = m.x
  else if (m.t === 'replay') postMessage({ t: 'reply', id: m.id, r: JSON.parse(get(c.replay())) })
  else if (m.t === 'verify')
    postMessage({ t: 'reply', id: m.id, r: JSON.parse(get(c.verify(...put(m.pack), ...put(m.replay)))) })
  else if (m.t === 'stop') live = false
}

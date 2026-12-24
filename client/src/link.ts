// One interface over two worlds: a match in a worker, or a match on a server.
import type { Setup, View } from './types'
export interface Link {
  order(o: object): Promise<{ ok?: string; err?: string }>
  query<T>(q: object): Promise<T>
  close(): void
  solo: boolean
  speed?(x: number): void
  replay?(): Promise<unknown>
}
type Hooks = {
  view(v: View): void
  ready(): void
  fail(why: string): void
  lobby?(l: Lobby): void
  note?(s: string): void
}
export interface Lobby {
  code: string
  host: boolean
  you: number
  started: boolean
  players: { name: string; nation: string; ready: boolean; here: boolean }[]
  mode: string
  seat: string
  voice: boolean
  hosted: boolean
}

class Calls {
  n = 0
  m = new Map<number, (r: any) => void>()
  make(): [number, Promise<any>] {
    const id = ++this.n
    return [
      id,
      new Promise((r) => {
        this.m.set(id, r)
        setTimeout(() => {
          if (this.m.delete(id)) r({ err: 'No answer' })
        }, 9000)
      }),
    ]
  }
  done(id: number, r: unknown) {
    const f = this.m.get(id)
    if (f) {
      this.m.delete(id)
      f(r)
    }
  }
}

export function local(pack: string, setup: Setup, h: Hooks): Link {
  const w = new Worker(new URL('./worker.ts', import.meta.url), { type: 'module' })
  const c = new Calls()
  w.onmessage = (e) => {
    const m = e.data
    if (m.t === 'view') h.view(JSON.parse(m.v))
    else if (m.t === 'reply') c.done(m.id, m.r)
    else if (m.t === 'ready') h.ready()
    else if (m.t === 'fail') h.fail(m.why)
  }
  w.onerror = (e) => h.fail(e.message || 'The simulation stopped')
  w.postMessage({ t: 'start', wasm: new URL('brinkline.wasm', document.baseURI).href, pack, setup })
  const ask = (m: object) => {
    const [id, p] = c.make()
    w.postMessage({ ...m, id })
    return p
  }
  return {
    solo: true,
    order: (o) => ask({ t: 'order', o }),
    query: (q) => ask({ t: 'query', q }),
    replay: () => ask({ t: 'replay' }),
    speed: (x) => w.postMessage({ t: 'speed', x }),
    close: () => w.terminate(),
  }
}

/** The server decides everything. This side only draws what it is sent, and finds its way back to its seat if the line drops. */
export function remote(
  url: string,
  hello: { code: string; seat: string; name: string },
  h: Hooks,
): Link & { say(m: object): void } {
  const c = new Calls()
  let ws: WebSocket,
    over = false,
    started = false,
    code = hello.code,
    seat = hello.seat,
    lost = 0
  const open = () => {
    ws = new WebSocket(url)
    ws.onopen = () => ws.send(JSON.stringify({ t: 'hello', name: hello.name, code, seat }))
    ws.onmessage = (e) => {
      const m = JSON.parse(e.data as string)
      if (m.t === 'view') {
        if (m.v.over) over = true
        h.view(m.v)
      } else if (m.t === 'reply') c.done(m.id, m.r)
      else if (m.t === 'lobby') {
        code = m.l.code
        seat = m.l.seat
        if (lost) {
          lost = 0
          h.note?.('Back in the match')
        }
        h.lobby?.(m.l)
      } else if (m.t === 'ready') {
        if (!started) {
          started = true
          h.ready()
        }
      } else if (m.t === 'note') h.note?.(m.text)
      else if (m.t === 'fail') {
        over = true
        h.fail(m.why)
      }
    }
    ws.onclose = () => {
      if (over) return
      const now = Date.now()
      if (!seat) {
        over = true
        h.fail('The server did not answer')
        return
      }
      if (!lost) {
        lost = now
        h.note?.('The line dropped. Reconnecting')
      }
      if (now - lost > 60_000) {
        over = true
        h.fail('The connection to the match was lost')
        return
      }
      setTimeout(() => {
        if (!over) open()
      }, 1200)
    }
  }
  open()
  const say = (m: object) => {
    if (ws.readyState === 1) ws.send(JSON.stringify(m))
  }
  const ask = (m: object) => {
    const [id, p] = c.make()
    if (ws.readyState !== 1) c.done(id, { err: 'The line is down' })
    else say({ ...m, id })
    return p
  }
  return {
    solo: false,
    order: (o) => ask({ t: 'order', o }),
    query: (q) => ask({ t: 'query', q }),
    replay: () => ask({ t: 'replay' }),
    say,
    close: () => {
      over = true
      ws.close()
    },
  }
}

// A plain static server for the built client, for checks and for playing offline.
import { createServer } from 'node:http'
import { readFile } from 'node:fs/promises'
import { extname, join, normalize } from 'node:path'
import { fileURLToPath } from 'node:url'
const root = fileURLToPath(new URL('../dist', import.meta.url))
const type = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.json': 'application/json',
  '.wasm': 'application/wasm',
  '.webp': 'image/webp',
  '.woff2': 'font/woff2',
  '.woff': 'font/woff',
  '.bin': 'application/octet-stream',
}
export const serve = (port) =>
  new Promise((ok) => {
    const s = createServer(async (q, r) => {
      const p = normalize(decodeURIComponent(new URL(q.url, 'http://x').pathname)).replace(/^(\.\.[/\\])+/, '')
      try {
        const b = await readFile(join(root, p === '/' ? 'index.html' : p))
        r.writeHead(200, {
          'content-type': type[extname(p)] ?? (p === '/' ? 'text/html' : 'application/octet-stream'),
          'content-length': b.length,
        })
        r.end(b)
      } catch {
        r.writeHead(404)
        r.end()
      }
    })
    s.listen(port, '127.0.0.1', () => ok(s))
  })
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const port = +(process.argv[2] ?? 4173)
  await serve(port)
  console.log(`http://localhost:${port}`)
}

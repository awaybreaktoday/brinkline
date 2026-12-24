// Lays out the built game as a page that a strict host can serve: only the files it uses, and the map data as text too.
//   npm run build && node tools/artifact.mjs <empty folder>
import { cpSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
const from = fileURLToPath(new URL('../dist', import.meta.url))
const to = process.argv[2]
if (!to) throw new Error('Where to?')
mkdirSync(to, { recursive: true })
if (readdirSync(to).length) throw new Error(`${to} is not empty`)
for (const f of readdirSync(from, { recursive: true, withFileTypes: true })) {
  // every browser that runs WebAssembly reads woff2, and no text in the game needs the other scripts
  if (!f.isFile() || f.name.endsWith('.woff') || /-(vietnamese|cyrillic|cyrillic-ext|greek)-/.test(f.name)) continue
  const p = join(f.parentPath, f.name).slice(from.length + 1)
  mkdirSync(dirname(join(to, p)), { recursive: true })
  cpSync(join(from, p), join(to, p))
  if (p.endsWith('.bin'))
    writeFileSync(join(to, p.replace(/bin$/, 'txt')), readFileSync(join(from, p)).toString('base64'))
  console.log(p)
}

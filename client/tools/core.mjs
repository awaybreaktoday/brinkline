// Builds the Rust core for the browser and the world pack it loads.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
const root = fileURLToPath(new URL('../..', import.meta.url))
const run = (c, a) => execFileSync(c, a, { cwd: root, stdio: 'inherit' })
run('cargo', ['build', '-q', '--profile', 'wasm', '--target', 'wasm32-unknown-unknown', '-p', 'brinkline-wasm'])
run('cargo', [
  'run',
  '-q',
  '--release',
  '-p',
  'brinkline-cli',
  '--',
  'pack',
  'build',
  'worldpack/2026-12',
  'client/public/pack.json',
])
mkdirSync(root + 'client/public', { recursive: true })
copyFileSync(root + 'target/wasm32-unknown-unknown/wasm/brinkline_wasm.wasm', root + 'client/public/brinkline.wasm')

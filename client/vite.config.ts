import { defineConfig } from 'vite'
// relative paths, so the same build works from a server root, a subfolder or an artifact
export default defineConfig({ base: './', build: { target: 'es2022', chunkSizeWarningLimit: 1600, assetsInlineLimit: 0, sourcemap: false }, worker: { format: 'es' }, server: { port: 5173 } })

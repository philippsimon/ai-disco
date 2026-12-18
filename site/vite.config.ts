import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath } from 'node:url'
import { readFileSync } from 'node:fs'

const here = (file: string) => fileURLToPath(new URL(file, import.meta.url))
const pkg = JSON.parse(readFileSync(here('../package.json'), 'utf8')) as { version: string }

// Project website (GitHub Pages) and the tour video page.
// Relative base so it works under https://<user>.github.io/<repo>/.
export default defineConfig({
  root: here('.'),
  base: './',
  plugins: [vue()],
  define: { __APP_VERSION__: JSON.stringify(pkg.version) },
  build: {
    outDir: here('../dist-site'),
    emptyOutDir: true,
    target: 'es2022',
    rollupOptions: {
      input: { main: here('index.html'), video: here('video.html') },
    },
  },
})

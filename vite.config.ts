import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath } from 'node:url'

const entry = (file: string) => fileURLToPath(new URL(file, import.meta.url))

// Entry points: the desktop window (index.html), the DJ phone remote
// (remote.html), the guest wishes page (guest.html) and video screens
// (video.html); the engine serves the last three on the local network (ADR-0004).
export default defineConfig({
  plugins: [vue()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    target: 'es2022',
    rollupOptions: {
      input: {
        main: entry('index.html'),
        remote: entry('remote.html'),
        guest: entry('guest.html'),
        video: entry('video.html'),
      },
    },
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts', 'site/src/**/*.test.ts', 'scripts/**/*.test.mjs'],
    globals: true,
  },
})

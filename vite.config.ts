import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath } from 'node:url'

const entry = (file: string) => fileURLToPath(new URL(file, import.meta.url))

// Two entry points: the desktop window (index.html) and the phone remote
// (remote.html), which the engine serves on the local network (ADR-0004).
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
      },
    },
  },
  test: {
    environment: 'jsdom',
    include: ['src/**/*.test.ts'],
    globals: true,
  },
})

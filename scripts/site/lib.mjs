// Shared helpers for the site scripts (capture, video, build). See
// openspec/changes/add-project-showcase/design.md.
import { spawn } from 'node:child_process'
import { existsSync, readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { createServer } from 'node:http'
import { extname, join, normalize } from 'node:path'

export const root = fileURLToPath(new URL('../../', import.meta.url))
export const readJson = (rel) => JSON.parse(readFileSync(join(root, rel), 'utf8'))

/** Chromium for Playwright: PW_CHROMIUM overrides, otherwise Playwright's own. */
export async function launchBrowser() {
  const { chromium } = await import('playwright')
  const executablePath =
    process.env.PW_CHROMIUM || (existsSync('/opt/pw-browsers/chromium') && !process.env.CI ? '/opt/pw-browsers/chromium' : undefined)
  return chromium.launch(executablePath ? { executablePath } : {})
}

const types = {
  '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json',
  '.png': 'image/png', '.svg': 'image/svg+xml', '.webmanifest': 'application/manifest+json',
  '.mp4': 'video/mp4', '.webm': 'video/webm', '.woff2': 'font/woff2', '.ico': 'image/x-icon',
}

/**
 * Minimal static file server for a build folder. `mounts` serves other
 * folders under a path prefix, e.g. { 'stage/': 'dist-site' }.
 * Resolves to { url, close }.
 */
export function serve(base, mounts = {}) {
  const server = createServer((req, res) => {
    let path = normalize(decodeURIComponent(new URL(req.url, 'http://x').pathname)).replace(/^([/\\])+/, '')
    let dir = base
    for (const [prefix, d] of Object.entries(mounts)) {
      if (path.startsWith(prefix)) {
        dir = d
        path = path.slice(prefix.length)
      }
    }
    let file = join(dir, path || 'index.html')
    if (!file.startsWith(dir) || !existsSync(file)) {
      res.writeHead(404).end('not found')
      return
    }
    if (!extname(file)) file = join(file, 'index.html')
    try {
      const body = readFileSync(file)
      res.writeHead(200, { 'Content-Type': types[extname(file)] ?? 'application/octet-stream' }).end(body)
    } catch {
      res.writeHead(404).end('not found')
    }
  })
  return new Promise((resolve) =>
    server.listen(0, '127.0.0.1', () =>
      resolve({ url: `http://127.0.0.1:${server.address().port}/`, close: () => server.close() }),
    ),
  )
}

/** Runs a command, inherits output, rejects on a non-zero exit. */
export function run(cmd, args, opts = {}) {
  return new Promise((resolve, reject) => {
    const p = spawn(cmd, args, { stdio: 'inherit', cwd: root, shell: process.platform === 'win32', ...opts })
    p.on('exit', (code) => (code === 0 ? resolve() : reject(new Error(`${cmd} ${args.join(' ')} exited with ${code}`))))
  })
}

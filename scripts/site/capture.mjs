#!/usr/bin/env node
// Captures screenshots of the real desktop and remote UIs with mocked engine
// data, one per scene in site/tour.json, into site/public/screenshots/.
// Needs the app build in dist/ (npm run build).
// Usage: node scripts/site/capture.mjs
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { launchBrowser, readJson, root, serve } from './lib.mjs'

const tour = readJson('site/tour.json')
const fixtures = readJson('site/demo/fixtures.json')
const outDir = join(root, 'site/public/screenshots')
mkdirSync(outDir, { recursive: true })

const viewports = {
  desktop: { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 },
  phone: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true },
}

// '@name' strings point at fixtures.refs.
const resolve = (v) => (typeof v === 'string' && v.startsWith('@') ? fixtures.refs[v.slice(1)] : v)

// Runs in the page before the app: a fake Tauri IPC answering from fixtures.
function installTauriMock(ipc) {
  let nextId = 1
  window.isTauri = true
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} }
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { windowLabel: 'main', label: 'main' } },
    transformCallback: () => nextId++,
    unregisterCallback() {},
    convertFileSrc: (p) => p,
    invoke: async (cmd) => {
      if (cmd.startsWith('plugin:event|')) return nextId++
      if (cmd in ipc) return ipc[cmd]
      console.warn(`[demo] no fixture for command ${cmd}`)
      return null
    },
  }
}

const app = await serve(join(root, 'dist'))
const browser = await launchBrowser()
let warnings = 0

for (const scene of tour.scenes) {
  const context = await browser.newContext({ ...viewports[scene.viewport ?? 'desktop'], colorScheme: 'dark', locale: 'en-US' })
  const page = await context.newPage()
  page.on('console', (m) => m.type() === 'warning' && m.text().startsWith('[demo]') && console.warn(`  ${scene.id}: ${m.text()}`))

  const ipc = Object.fromEntries(
    Object.entries({ ...fixtures.ipc, ...(scene.ipc ?? {}) }).map(([k, v]) => [k, resolve(v)]),
  )
  await page.addInitScript(installTauriMock, ipc)
  if (scene.loggedIn !== false) await page.addInitScript(() => localStorage.setItem('ai-disco-dj-token', 'demo'))
  // The first-run setup only shows in scenes that ask for it.
  if (!scene.firstRun) await page.addInitScript(() => localStorage.setItem('ai-disco.setupDone', '1'))

  const http = { ...fixtures.http, ...(scene.http ?? {}) }
  await page.route('**/api/**', (route) => {
    const req = route.request()
    const key = `${req.method()} ${new URL(req.url()).pathname}`
    if (!(key in http)) return route.fulfill({ status: 404, body: 'no fixture' })
    return route.fulfill({ json: resolve(http[key]) })
  })
  const wsState = resolve(scene.ws ?? fixtures.ws)
  await page.routeWebSocket(/\/api\/ws/, (ws) => ws.send(JSON.stringify(wsState)))

  await page.goto(app.url + scene.page)
  await page.waitForLoadState('networkidle')
  for (const step of scene.steps ?? []) {
    try {
      if (step.click) await page.click(step.click, { timeout: 3000 })
      else if (step.fill) await page.fill(step.fill[0], step.fill[1], { timeout: 3000 })
      else if (step.wait) await page.waitForSelector(step.wait, { timeout: 3000 })
      else if (step.waitMs) await page.waitForTimeout(step.waitMs)
      else if (step.scrollTo) await page.locator(step.scrollTo).evaluate((el) => el.scrollIntoView({ block: 'start' }))
    } catch (e) {
      warnings++
      console.warn(`  ${scene.id}: step ${JSON.stringify(step)} failed: ${e.message.split('\n')[0]}`)
    }
  }
  await page.waitForTimeout(300) // let transitions settle
  await page.screenshot({ path: join(outDir, `${scene.id}.png`) })
  console.log(`screenshot ${scene.id}.png`)
  await context.close()
}

await browser.close()
app.close()
console.log(`${tour.scenes.length} screenshots, ${warnings} warnings`)

#!/usr/bin/env node
// Records the tour video: the real app (dist/, mocked engine) runs inside the
// stage page site/video.html (dist-site/), the clips of site/tour.json click
// and type in it, and the screen is captured frame by frame into
// dist-site/video/ai-disco-tour.mp4 (1920x1080, no sound). Needs ffmpeg.
// Usage: node scripts/site/video.mjs [clip-id ...]   (ids: only those clips)
import { mkdirSync, rmSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { ipcFor, mockEngine } from './demo-engine.mjs'
import { launchBrowser, readJson, root, run, serve } from './lib.mjs'

const tour = readJson('site/tour.json').video
const content = readJson('site/content.json')
const only = process.argv.slice(2)
const clips = tour.clips.filter((c) => !only.length || only.includes(c.id))

const siteDir = join(root, 'dist-site')
const outDir = join(siteDir, 'video')
const rawDir = join(root, 'dist-video-raw')
const out = join(outDir, 'ai-disco-tour.mp4')
mkdirSync(outDir, { recursive: true })
rmSync(rawDir, { recursive: true, force: true })
mkdirSync(rawDir, { recursive: true })

// The stage is laid out at 1920x1080. Chrome's screencast captures CSS
// pixels, so the viewport has that size; the app frames draw their canvases
// (waveforms, light stage) at 3x so they stay sharp when the camera zooms in.
const VIEW = { width: 1920, height: 1080 }
const TO_STAGE = 1920 / VIEW.width

const server = await serve(join(root, 'dist'), { 'stage/': siteDir })
const browser = await launchBrowser()
const context = await browser.newContext({ viewport: VIEW, colorScheme: 'dark', locale: 'en-US' })
const page = await context.newPage()
page.on('console', (m) => m.type() === 'error' && console.warn(`  page: ${m.text()}`))
await mockEngine(page, {}, { live: true })
await page.addInitScript(() => {
  if (window !== window.top) Object.defineProperty(window, 'devicePixelRatio', { get: () => 3 })
})

const desktop = () => page.frameLocator('.window iframe')
const phone = () => page.frameLocator('.phone iframe')
const desktopFrame = () => page.frames().find((f) => f.parentFrame() && /\/index\.html/.test(f.url()))
const stage = (fn, ...args) => page.evaluate(([fn, args]) => window.stage[fn](...args), [fn, args])
const set = (patch) => page.evaluate((p) => window.stage.set(p), patch)
const wait = (ms) => page.waitForTimeout(ms)

// The phone talks to the desktop like the real engine would: a guest's wish
// shows up in the app, "Fade to next" fades the decks.
const library = ipcFor().library_get ?? []
let nextWishId = 100
await page.route('**/api/guest/wishes', async (route) => {
  if (route.request().method() !== 'POST') return route.fallback()
  const body = route.request().postDataJSON() ?? {}
  const wish = {
    id: nextWishId++, name: body.name || 'Guest', kind: body.kind ?? 'song', text: body.text ?? '',
    status: 'needsApproval', reason: 'Fits the evening; it plays after the current song.',
    tracks: library.filter((t) => (body.text ?? '').toLowerCase().includes(t.title.toLowerCase())),
    dedication: body.dedication ?? '', dedicationStatus: body.dedication ? 'pending' : 'none', ageSecs: 0,
  }
  await desktopFrame()?.evaluate((w) => window.__demo.addWish(w), wish)
  return route.fulfill({ status: 200, body: '' })
})
await page.route('**/api/next', async (route) => {
  await desktopFrame()?.evaluate(() => window.__demo.fade())
  return route.fulfill({ json: {} })
})

// Frames from Chrome's screencast, with their timestamps.
const cdp = await context.newCDPSession(page)
const frames = []
cdp.on('Page.screencastFrame', ({ data, metadata, sessionId }) => {
  const file = `f${String(frames.length).padStart(6, '0')}.jpg`
  writeFileSync(join(rawDir, file), Buffer.from(data, 'base64'))
  frames.push({ file, at: metadata.timestamp })
  void cdp.send('Page.screencastFrameAck', { sessionId }).catch(() => undefined)
})

await page.goto(server.url + 'stage/video.html')
await page.waitForFunction(() => !!window.stage)
await page.evaluate(() => document.fonts.ready)
await cdp.send('Page.startScreencast', { format: 'jpeg', quality: 92, maxWidth: 1920, maxHeight: 1080, everyNthFrame: 1 })

/** Scrolling inside the app also scrolls the stage around it: undo that. */
const unscroll = () =>
  page.evaluate(() => document.querySelectorAll('.viewport, .canvas, .space, .window, .phone').forEach((e) => e.scrollTo(0, 0)))

/** Moves the pointer onto an element and returns its locator. */
async function pointAt(loc, secs = 0.6) {
  await loc.waitFor({ state: 'visible', timeout: 5000 })
  await loc.scrollIntoViewIfNeeded()
  await unscroll()
  const box = await loc.boundingBox()
  if (!box) return loc
  await stage('pointer', (box.x + box.width / 2) * TO_STAGE, (box.y + box.height / 2) * TO_STAGE, secs)
  await wait(secs * 1000 + 150)
  return loc
}

async function step(s) {
  const where = s.on === 'phone' ? phone() : desktop()
  if (s.waitMs) await wait(s.waitMs)
  else if (s.caption !== undefined) await set({ caption: s.caption })
  else if (s.float) {
    await set({ caption: '' })
    await stage('float', s.secs ?? 1.2)
    await wait((s.secs ?? 1.2) * 1000)
  } else if (s.focus) {
    const loc = where.locator(s.focus).first()
    await loc.waitFor({ timeout: 5000 })
    const c = await loc.evaluate((el) => {
      el.scrollIntoView({ block: 'nearest' })
      const r = el.getBoundingClientRect()
      return { x: r.x + r.width / 2, y: r.y + r.height / 2 }
    })
    await unscroll()
    await stage('focus', c.x, c.y, s.zoom ?? 1.5, s.secs ?? 1.2)
    await wait((s.secs ?? 1.2) * 1000 + 100)
  } else if (s.phone !== undefined) {
    await set({ phoneShown: s.phone })
    await wait(900)
  } else if (s.click) {
    const loc = await pointAt(where.locator(s.click).first())
    await stage('click')
    await loc.click({ timeout: 3000 })
    await unscroll()
    await wait(300)
  } else if (s.type) {
    const loc = await pointAt(where.locator(s.type[0]).first())
    await stage('click')
    await loc.click({ timeout: 3000 })
    await loc.fill('')
    await loc.pressSequentially(s.type[1], { delay: s.delay ?? 55 })
    await unscroll()
    await wait(300)
  } else if (s.hidePointer) {
    await page.evaluate(() => (window.stage.state.pointer.shown = false))
  }
}

async function card(c, ms) {
  await set({ card: c })
  await wait(ms)
}

const started = Date.now()
await card({ title: content.name, text: content.video.intro }, 3000)
await set({ chapters: clips.map((c) => c.chapter) })

for (const [i, clip] of clips.entries()) {
  console.log(`clip ${clip.id}`)
  await set({ curtain: true })
  await wait(600)
  await set({
    card: null, chapter: i, caption: '', mode: 'float', headline: null, phoneShown: false, glow: clip.glow ?? ['#7b3dff', '#1fa8ff'],
    desktop: `/${clip.desktop ?? 'index.html'}?clip=${clip.id}`,
    phone: clip.phone ? `/${clip.phone}?clip=${clip.id}` : '',
  })
  await page.evaluate(() => (window.stage.state.pointer.shown = false))
  await desktop().locator('#app > *').first().waitFor({ timeout: 15000 })
  if (clip.phone) await phone().locator('#app > *').first().waitFor({ state: 'attached', timeout: 15000 })
  await wait(1200)
  await set({ curtain: false, headline: clip.headline })
  await wait(400)
  for (const s of clip.steps) {
    try {
      await step(s)
    } catch (e) {
      console.warn(`  ${clip.id}: step ${JSON.stringify(s)} failed: ${e.message.split('\n')[0]}`)
    }
  }
}

await set({ caption: '', phoneShown: false, headline: null })
await page.evaluate(() => (window.stage.state.pointer.shown = false))
await card({ title: content.name, text: content.video.outro, url: content.repo.replace('https://', '') }, 4000)
await cdp.send('Page.stopScreencast')
await wait(300)
await context.close()
await browser.close()
server.close()
console.log(`recorded ${frames.length} frames in ${((Date.now() - started) / 1000).toFixed(1)}s`)

// Frames come only when the picture changes: hold each until the next one.
const lines = ['ffconcat version 1.0']
frames.forEach((f, i) => {
  const next = frames[i + 1]?.at ?? f.at + 0.1
  lines.push(`file '${f.file}'`, `duration ${Math.max(0.001, next - f.at).toFixed(4)}`)
})
lines.push(`file '${frames.at(-1).file}'`)
writeFileSync(join(rawDir, 'frames.txt'), lines.join('\n'))
await run('ffmpeg', [
  '-y', '-loglevel', 'error',
  '-f', 'concat', '-safe', '0', '-i', join(rawDir, 'frames.txt'),
  '-vf', 'fps=30,scale=1920:1080:flags=lanczos,format=yuv420p',
  '-c:v', 'libx264', '-crf', '20', '-preset', 'medium', '-movflags', '+faststart',
  out,
])
rmSync(rawDir, { recursive: true, force: true })
console.log(`video ${out}`)

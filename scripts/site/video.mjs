#!/usr/bin/env node
// Records site/video.html (built into dist-site/) and renders
// dist-site/video/ai-disco-tour.mp4 with generated easy-listening music. Needs ffmpeg.
// Usage: node scripts/site/video.mjs
import { mkdirSync, rmSync } from 'node:fs'
import { join } from 'node:path'
import { launchBrowser, root, run, serve } from './lib.mjs'

const size = { width: 1280, height: 720 }
const siteDir = join(root, 'dist-site')
const outDir = join(siteDir, 'video')
const rawDir = join(root, 'dist-video-raw')
const out = join(outDir, 'ai-disco-tour.mp4')
mkdirSync(outDir, { recursive: true })
rmSync(rawDir, { recursive: true, force: true })

const site = await serve(siteDir)
const browser = await launchBrowser()
const context = await browser.newContext({ viewport: size, recordVideo: { dir: rawDir, size }, colorScheme: 'dark' })
const recordingStart = Date.now()
const page = await context.newPage()
await page.goto(site.url + 'video.html')
await page.waitForFunction(() => window.__tourStarted === true, null, { timeout: 30_000 })
const offset = (Date.now() - recordingStart) / 1000
const secs = await page.evaluate(() => window.__tourSecs)
console.log(`recording ${secs}s tour (starts at ${offset.toFixed(2)}s)`)
await page.waitForFunction(() => window.__tourDone === true, null, { timeout: (secs + 60) * 1000, polling: 500 })
const raw = await page.video().path()
await context.close()
await browser.close()
site.close()

// Calm easy-listening background music, synthesized by music.mjs (seeded,
// no third-party audio, so no licence issues).
const music = join(rawDir, 'music.wav')
await run('node', ['scripts/site/music.mjs', String(secs), music])
const fadeOut = Math.max(0, secs - 2)
await run('ffmpeg', [
  '-y', '-loglevel', 'error',
  '-ss', offset.toFixed(2), '-i', raw,
  '-i', music,
  '-t', String(secs),
  '-filter_complex', `[1:a]volume=0.2,afade=t=in:d=1.5,afade=t=out:st=${fadeOut}:d=2[a]`,
  '-map', '0:v', '-map', '[a]',
  '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '20', '-preset', 'medium', '-r', '30',
  '-c:a', 'aac', '-b:a', '128k', '-movflags', '+faststart',
  out,
])
rmSync(rawDir, { recursive: true, force: true })
console.log(`video ${out}`)

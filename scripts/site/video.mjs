#!/usr/bin/env node
// Records site/video.html (built into dist-site/) and renders
// dist-site/video/ai-disco-tour.mp4 with a generated beat. Needs ffmpeg.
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

// 120 BPM: kick on every beat, hi-hat on the off-beat. Generated, so no licence issues.
const beat =
  'aevalsrc=' +
  "'0.8*sin(2*PI*(45+90*exp(-mod(t,0.5)*25))*mod(t,0.5))*exp(-mod(t,0.5)*7)" +
  "+0.12*(random(0)*2-1)*exp(-mod(t+0.25,0.5)*45)'" +
  ':s=44100'
const fadeOut = Math.max(0, secs - 2)
await run('ffmpeg', [
  '-y', '-loglevel', 'error',
  '-ss', offset.toFixed(2), '-i', raw,
  '-f', 'lavfi', '-i', beat,
  '-t', String(secs),
  '-filter_complex', `[1:a]volume=0.6,afade=t=in:d=1,afade=t=out:st=${fadeOut}:d=2[a]`,
  '-map', '0:v', '-map', '[a]',
  '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '20', '-preset', 'medium', '-r', '30',
  '-c:a', 'aac', '-b:a', '128k', '-movflags', '+faststart',
  out,
])
rmSync(rawDir, { recursive: true, force: true })
console.log(`video ${out}`)

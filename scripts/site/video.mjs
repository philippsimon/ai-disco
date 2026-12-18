#!/usr/bin/env node
// Records site/video.html (built into dist-site/) and renders
// dist-site/video/ai-disco-tour.mp4 with a calm generated pad. Needs ffmpeg.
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

// Calm background pad: four soft chords (Cmaj7, Am7, Fmaj7, G6), four seconds
// each, with a slow swell. Synthesized by ffmpeg, so no licence issues.
const chords = [
  [130.81, 164.81, 196.0, 246.94],
  [110.0, 130.81, 164.81, 196.0],
  [87.31, 130.81, 164.81, 220.0],
  [98.0, 146.83, 196.0, 246.94],
]
const voices = chords
  .map((fs, k) => `eq(floor(mod(t,16)/4),${k})*(${fs.map((f) => `sin(2*PI*${f}*t)`).join('+')})`)
  .join('+')
const swell = 'sqrt(abs(sin(PI*mod(t,4)/4)))' // fades to zero at each chord change, no clicks
const pad = `aevalsrc='0.06*${swell}*(${voices})':s=44100`
const fadeOut = Math.max(0, secs - 2)
await run('ffmpeg', [
  '-y', '-loglevel', 'error',
  '-ss', offset.toFixed(2), '-i', raw,
  '-f', 'lavfi', '-i', pad,
  '-t', String(secs),
  '-filter_complex', `[1:a]lowpass=f=1200,aecho=0.8:0.7:120:0.35,afade=t=in:d=2,afade=t=out:st=${fadeOut}:d=2[a]`,
  '-map', '0:v', '-map', '[a]',
  '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '20', '-preset', 'medium', '-r', '30',
  '-c:a', 'aac', '-b:a', '128k', '-movflags', '+faststart',
  out,
])
rmSync(rawDir, { recursive: true, force: true })
console.log(`video ${out}`)

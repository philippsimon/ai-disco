#!/usr/bin/env node
// Captures screenshots of the real desktop and remote UIs with mocked engine
// data, one per scene in site/tour.json, into site/public/screenshots/.
// Needs the app build in dist/ (npm run build).
// Usage: node scripts/site/capture.mjs
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { mockEngine } from './demo-engine.mjs'
import { launchBrowser, readJson, root, serve } from './lib.mjs'

const tour = readJson('site/tour.json')
const outDir = join(root, 'site/public/screenshots')
mkdirSync(outDir, { recursive: true })

const viewports = {
  desktop: { viewport: { width: 1280, height: 800 }, deviceScaleFactor: 2 },
  phone: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 3, isMobile: true, hasTouch: true },
}

const app = await serve(join(root, 'dist'))
const browser = await launchBrowser()
let warnings = 0

for (const scene of tour.scenes) {
  const context = await browser.newContext({ ...viewports[scene.viewport ?? 'desktop'], colorScheme: 'dark', locale: 'en-US' })
  const page = await context.newPage()
  page.on('console', (m) => m.type() === 'warning' && m.text().startsWith('[demo]') && console.warn(`  ${scene.id}: ${m.text()}`))

  await mockEngine(page, scene)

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

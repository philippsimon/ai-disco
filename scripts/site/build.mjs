#!/usr/bin/env node
// Builds the project website into dist-site/: app build, screenshots,
// site build and (unless --no-video) the tour video.
// Usage: node scripts/site/build.mjs [--no-video]
import { run } from './lib.mjs'

const npx = process.platform === 'win32' ? 'npx.cmd' : 'npx'
await run(npx, ['vite', 'build', '--logLevel', 'warn'])
await run('node', ['scripts/site/capture.mjs'])
await run(npx, ['vite', 'build', '--config', 'site/vite.config.ts', '--logLevel', 'warn'])
if (!process.argv.includes('--no-video')) await run('node', ['scripts/site/video.mjs'])

#!/usr/bin/env node
// Writes the feature table in README.md (between the features markers) from
// site/content.json, so README and website never disagree.
// Usage: node scripts/site/readme.mjs [--check]
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { readJson, root } from './lib.mjs'

const content = readJson('site/content.json')
const label = { available: 'Available', 'in-progress': 'In development', planned: 'Coming soon' }
const start = '<!-- features:start (generated from site/content.json by scripts/site/readme.mjs) -->'
const end = '<!-- features:end -->'
const table = [
  '| | Feature | Status |',
  '| --- | --- | --- |',
  ...content.features.map((f) => `| ${f.icon} | **${f.title}.** ${f.text.replace(/\|/g, '\\|')} | ${label[f.status]} |`),
].join('\n')

const file = join(root, 'README.md')
const readme = readFileSync(file, 'utf8')
const from = readme.indexOf(start)
const to = readme.indexOf(end)
if (from < 0 || to < 0) throw new Error('README.md has no features markers')
const next = `${readme.slice(0, from)}${start}\n${table}\n${readme.slice(to)}`

if (process.argv.includes('--check')) {
  if (next !== readme) {
    console.error('README feature table is out of date: run node scripts/site/readme.mjs')
    process.exit(1)
  }
} else if (next !== readme) {
  writeFileSync(file, next)
  console.log('README.md feature table updated')
}

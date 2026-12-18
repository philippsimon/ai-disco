#!/usr/bin/env node
// Checks the website translations in site/i18n/: every language has every
// interface text of en.json with the same {placeholders}, and translates every
// feature, use case and step of site/content.json and every release of
// site/roadmap.json. Exits 1 on a gap.
// Usage: node scripts/site/i18n.mjs
import { readdirSync } from 'node:fs'
import { readJson, root } from './lib.mjs'

const content = readJson('site/content.json')
const roadmap = readJson('site/roadmap.json')
const en = readJson('site/i18n/en.json').ui
const files = readdirSync(`${root}site/i18n`).filter((f) => f.endsWith('.json') && f !== 'en.json')
const problems = []

const flatten = (tree, prefix = '') =>
  Object.entries(tree).flatMap(([k, v]) => (typeof v === 'string' ? [[prefix + k, v]] : flatten(v, `${prefix}${k}.`)))
const holes = (s) => [...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]).sort().join(',')
const filled = (v) => typeof v === 'string' && v.trim() !== ''
const card = (where, c) => {
  if (!filled(c?.title) || !filled(c?.text)) problems.push(`${where}: needs title and text`)
}

for (const file of files) {
  const lang = file.replace('.json', '')
  const { ui = {}, content: tr = {} } = readJson(`site/i18n/${file}`)
  const local = new Map(flatten(ui))
  for (const [key, text] of flatten(en)) {
    const v = local.get(key)
    if (!filled(v)) problems.push(`${lang}: ui.${key} is missing`)
    else if (holes(v) !== holes(text)) problems.push(`${lang}: ui.${key} must use the placeholders of en.json`)
  }
  for (const key of local.keys()) if (!flatten(en).some(([k]) => k === key)) problems.push(`${lang}: ui.${key} is not in en.json`)

  for (const key of ['tagline', 'pitch']) if (!filled(tr[key])) problems.push(`${lang}: content.${key} is missing`)
  const ids = content.features.map((f) => f.id)
  for (const id of ids) card(`${lang}: content.features.${id}`, tr.features?.[id])
  for (const id of Object.keys(tr.features ?? {})) if (!ids.includes(id)) problems.push(`${lang}: content.features.${id} is not in content.json`)
  for (const list of ['useCases', 'steps']) {
    const want = content[list].length
    if ((tr[list]?.length ?? 0) !== want) problems.push(`${lang}: content.${list} needs ${want} entries, in the order of content.json`)
    tr[list]?.forEach((c, i) => card(`${lang}: content.${list}[${i}]`, c))
  }
  const versions = roadmap.releases.map((r) => r.version)
  for (const v of versions) {
    const r = tr.releases?.[v]
    if (!filled(r?.title) || !filled(r?.summary)) problems.push(`${lang}: content.releases["${v}"] needs title and summary`)
  }
  for (const v of Object.keys(tr.releases ?? {})) if (!versions.includes(v)) problems.push(`${lang}: content.releases["${v}"] is not in roadmap.json`)
  if (!filled(tr.later?.title) || !filled(tr.later?.summary)) problems.push(`${lang}: content.later needs title and summary`)
}

if (problems.length) {
  console.error(`Website translations are incomplete (site/i18n/):\n  ${problems.join('\n  ')}`)
  process.exit(1)
}
console.log(`Website translations complete: en + ${files.map((f) => f.replace('.json', '')).join(', ')}`)

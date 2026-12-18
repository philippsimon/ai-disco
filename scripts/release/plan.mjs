#!/usr/bin/env node
// Next release from the history of main (replaces release-please, ADR-0008).
// Reads the first-parent commits since the last release tag vX.Y.Z: merge
// commits of PRs ("Merge pull request #N ..." with the PR title as body) and
// older squash commits ("feat: text (#N)"). Conventional Commit types decide
// the bump: breaking -> major (minor before 1.0), feat -> minor, fix/perf ->
// patch.
//   node scripts/release/plan.mjs            prints {version, previous, notes} as JSON
//                                            (version null: nothing to release)
//   node scripts/release/plan.mjs --write F  applies the plan in JSON file F to
//                                            the working tree: versions and CHANGELOG.md
// Pure helpers are exported for tests (scripts/release/plan.test.mjs).
import { execFileSync } from 'node:child_process'
import { readFileSync, writeFileSync, existsSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('../../', import.meta.url))
const REPO_URL = 'https://github.com/philippsimon/ai-disco'

export const SECTIONS = [
  ['feat', 'Features'],
  ['fix', 'Bug fixes'],
  ['perf', 'Performance'],
  ['docs', 'Documentation'],
]

const conventional = /^(\w+)(?:\(([^)]+)\))?(!)?:\s*(.+)$/

/** One change from a first-parent commit, or null if it is not a Conventional Commit. */
export function parseCommit(subject, body = '') {
  let title = subject.trim()
  let pr
  const merge = /^Merge pull request #(\d+) from \S+/.exec(title)
  if (merge) {
    pr = Number(merge[1])
    title = body.split('\n').map((l) => l.trim()).find(Boolean) ?? ''
  } else {
    const squash = /^(.*?)\s*\(#(\d+)\)$/.exec(title)
    if (squash) {
      title = squash[1]
      pr = Number(squash[2])
    }
  }
  const m = conventional.exec(title)
  if (!m) return null
  const [, type, scope, bang, text] = m
  const breaking = !!bang || /^BREAKING[ -]CHANGE:/m.test(body)
  return { type: type.toLowerCase(), scope, text: text.trim(), pr, breaking }
}

/** Next version after `previous` for the given changes, or null for none. */
export function nextVersion(previous, changes) {
  const [major, minor, patch] = previous.split('.').map(Number)
  if (changes.some((c) => c.breaking)) return major === 0 ? `0.${minor + 1}.0` : `${major + 1}.0.0`
  if (changes.some((c) => c.type === 'feat')) return `${major}.${minor + 1}.0`
  if (changes.some((c) => c.type === 'fix' || c.type === 'perf')) return `${major}.${minor}.${patch + 1}`
  return null
}

/** CHANGELOG section in the format the website reads (site/src/changelog.ts). */
export function notes(version, previous, changes, date) {
  const lines = [`## [${version}](${REPO_URL}/compare/v${previous}...v${version}) (${date})`, '']
  for (const [type, title] of SECTIONS) {
    const list = changes.filter((c) => c.type === type)
    if (!list.length) continue
    lines.push(`### ${title}`, '')
    for (const c of list) {
      const scope = c.scope ? `**${c.scope}:** ` : ''
      const link = c.pr ? ` ([#${c.pr}](${REPO_URL}/pull/${c.pr}))` : ''
      lines.push(`* ${scope}${c.text}${link}`)
    }
    lines.push('')
  }
  return lines.join('\n')
}

/** Puts `section` first in the changelog, replacing an older section of the same version. */
export function updateChangelog(changelog, version, section) {
  const head = '# Changelog\n\n'
  let body = changelog.startsWith('# Changelog') ? changelog.slice(changelog.indexOf('\n') + 1).replace(/^\n+/, '') : changelog
  const own = new RegExp(`^## \\[?${version.replace(/\./g, '\\.')}\\]?[ (][\\s\\S]*?(?=^## |(?![\\s\\S]))`, 'm')
  body = body.replace(own, '')
  return `${head}${section.trimEnd()}\n\n${body.replace(/^\n+/, '')}`.trimEnd() + '\n'
}

const git = (...args) => execFileSync('git', args, { cwd: root, encoding: 'utf8' }).trim()

function plan() {
  const tag = git('describe', '--tags', '--abbrev=0', '--match', 'v[0-9]*.[0-9]*.[0-9]*', '--exclude', '*-*', 'HEAD')
  const previous = tag.replace(/^v/, '')
  const log = git('log', '--first-parent', '--format=%s%x1f%b%x1e', `${tag}..HEAD`)
  const changes = log
    .split('\x1e')
    .map((e) => e.trim())
    .filter(Boolean)
    .map((e) => {
      const [subject, body = ''] = e.split('\x1f')
      return parseCommit(subject, body)
    })
    .filter((c) => c && !(c.type === 'chore' && /^release\b/.test(c.text)))
  const version = nextVersion(previous, changes)
  const date = new Date().toISOString().slice(0, 10)
  return { version, previous, notes: version ? notes(version, previous, changes, date) : '' }
}

function write(p) {
  const file = (f) => join(root, f)
  const edit = (f, fn) => writeFileSync(file(f), fn(readFileSync(file(f), 'utf8')))
  const pkg = JSON.parse(readFileSync(file('package.json'), 'utf8'))
  const old = pkg.version
  edit('package.json', (s) => s.replace(/"version": "[^"]+"/, `"version": "${p.version}"`))
  edit('package-lock.json', (s) => {
    const j = JSON.parse(s)
    j.version = p.version
    if (j.packages?.['']) j.packages[''].version = p.version
    return `${JSON.stringify(j, null, 2)}\n`
  })
  edit('Cargo.toml', (s) => s.replace(/(\[workspace\.package\][^[]*?\nversion = )"[^"]+"/, `$1"${p.version}"`))
  const members = ['crates/engine/Cargo.toml', 'src-tauri/Cargo.toml']
    .filter((f) => existsSync(file(f)))
    .map((f) => /^name = "([^"]+)"/m.exec(readFileSync(file(f), 'utf8'))?.[1])
    .filter(Boolean)
  edit('Cargo.lock', (s) =>
    members.reduce((acc, name) => acc.replace(`name = "${name}"\nversion = "${old}"`, `name = "${name}"\nversion = "${p.version}"`), s),
  )
  const changelog = existsSync(file('CHANGELOG.md')) ? readFileSync(file('CHANGELOG.md'), 'utf8') : ''
  writeFileSync(file('CHANGELOG.md'), updateChangelog(changelog, p.version, p.notes))
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const i = process.argv.indexOf('--write')
  if (i > 0) write(JSON.parse(readFileSync(process.argv[i + 1], 'utf8')))
  else console.log(JSON.stringify(plan()))
}

#!/usr/bin/env node
// Release plan: site/roadmap.json is the single source. This script
//   (default)  writes docs/ROADMAP.md from it,
//   --check    fails if docs/ROADMAP.md is out of date (scripts/check.sh),
//   --sync     makes the GitHub milestones v<version> match it: creates missing
//              milestones, updates their description and puts the listed
//              issues into them (needs GITHUB_TOKEN and GITHUB_REPOSITORY;
//              run by .github/workflows/roadmap.yml). It never closes a
//              milestone: release.yml does that when the release is published.
// Usage: node scripts/site/roadmap.mjs [--check|--sync]
import { readFileSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { readJson, root } from './lib.mjs'

const plan = readJson('site/roadmap.json')
const content = readJson('site/content.json')
const repoUrl = content.repo
const milestoneText = (r) => `${r.title}: ${r.summary}`

function markdown() {
  const lines = [
    '# Roadmap',
    '',
    '<!-- Generated from site/roadmap.json by scripts/site/roadmap.mjs. Edit the JSON, then run the script. -->',
    '',
    `${plan.cadence} How releases work: [docs/releasing.md](releasing.md).`,
    '',
    `Live progress: [milestones](${repoUrl}/milestones?direction=asc&sort=title) · ` +
      `downloads: [releases](${repoUrl}/releases) · website: [roadmap](https://philippsimon.github.io/ai-disco/#roadmap)`,
    '',
  ]
  for (const r of plan.releases) {
    const issues = r.issues.map((n) => `[#${n}](${repoUrl}/issues/${n})`).join(', ') || 'to be filed'
    lines.push(
      `## v${r.version}: ${r.title}`,
      '',
      r.summary,
      '',
      `- Issues: ${issues}`,
      `- Milestone: [v${r.version}](${repoUrl}/milestones?state=all&q=v${r.version})`,
      '',
    )
  }
  lines.push(`## ${plan.later.title}`, '', plan.later.summary, '')
  return lines.join('\n')
}

async function sync() {
  const token = process.env.GITHUB_TOKEN
  const repo = process.env.GITHUB_REPOSITORY
  if (!token || !repo) throw new Error('--sync needs GITHUB_TOKEN and GITHUB_REPOSITORY')
  const api = async (method, path, body) => {
    const res = await fetch(`https://api.github.com/repos/${repo}${path}`, {
      method,
      headers: {
        Authorization: `Bearer ${token}`,
        Accept: 'application/vnd.github+json',
        'X-GitHub-Api-Version': '2022-11-28',
      },
      body: body ? JSON.stringify(body) : undefined,
    })
    if (!res.ok) throw new Error(`${method} ${path}: ${res.status} ${await res.text()}`)
    return res.json()
  }
  const milestones = await api('GET', '/milestones?state=all&per_page=100')
  for (const r of plan.releases) {
    const title = `v${r.version}`
    let m = milestones.find((x) => x.title === title)
    if (!m) {
      m = await api('POST', '/milestones', { title, description: milestoneText(r) })
      console.log(`created milestone ${title}`)
    } else if (m.description !== milestoneText(r)) {
      await api('PATCH', `/milestones/${m.number}`, { description: milestoneText(r) })
      console.log(`updated milestone ${title}`)
    }
    for (const n of r.issues) {
      const issue = await api('GET', `/issues/${n}`)
      if (issue.milestone?.number === m.number) continue
      if (issue.milestone?.state === 'closed') {
        console.log(`#${n} already shipped in ${issue.milestone.title}; left there`)
        continue
      }
      await api('PATCH', `/issues/${n}`, { milestone: m.number })
      console.log(`#${n} -> ${title}`)
    }
  }
}

const file = join(root, 'docs/ROADMAP.md')
const next = markdown()
let current = ''
try {
  current = readFileSync(file, 'utf8')
} catch {
  // first run
}

if (process.argv.includes('--sync')) {
  await sync()
} else if (process.argv.includes('--check')) {
  if (next !== current) {
    console.error('docs/ROADMAP.md is out of date: run node scripts/site/roadmap.mjs')
    process.exit(1)
  }
} else if (next !== current) {
  writeFileSync(file, next)
  console.log('docs/ROADMAP.md updated')
}

// The change list of the current release, read from CHANGELOG.md (written by
// release-please) at build time. The website is only deployed for releases
// (pages.yml), so the built version is always a released one.

export interface Change {
  /** Change text without the PR and commit links; "scope: text" for scoped ones. */
  text: string
  /** Pull request (or issue) number from the first link, if any. */
  pr?: number
}

export interface ChangeSection {
  /** Section heading of release-please: "Features", "Bug fixes", ... */
  title: string
  changes: Change[]
}

export interface ReleaseNotes {
  version: string
  /** ISO date (YYYY-MM-DD) from the heading, if present. */
  date?: string
  sections: ChangeSection[]
}

/** Sections shown to users; docs, tests, CI and chores stay on GitHub. */
export const userSections = ['Features', 'Bug fixes', 'Performance']

const heading = /^## \[?(\d+\.\d+\.\d+)\]?(?:\([^)]*\))?\s*(?:\((\d{4}-\d{2}-\d{2})\))?/

/** Parses the section of `version` from a release-please CHANGELOG.md. */
export function releaseNotes(changelog: string, version: string): ReleaseNotes | undefined {
  const lines = changelog.split(/\r?\n/)
  const start = lines.findIndex((l) => heading.exec(l)?.[1] === version)
  if (start < 0) return undefined
  const date = heading.exec(lines[start] ?? '')?.[2]
  const sections: ChangeSection[] = []
  for (const line of lines.slice(start + 1)) {
    if (line.startsWith('## ')) break
    const h = /^### (.+)/.exec(line)?.[1]
    if (h) {
      sections.push({ title: h.trim(), changes: [] })
      continue
    }
    const raw = /^\* (.+)/.exec(line)?.[1]
    const section = sections.at(-1)
    if (!raw || !section) continue
    const cut = raw.search(/ \(\[/)
    const text = (cut < 0 ? raw : raw.slice(0, cut)).replace(/\*\*([^*]+):\*\*/, '$1:').trim()
    const pr = /\[#(\d+)\]/.exec(raw)?.[1]
    section.changes.push(pr ? { text, pr: Number(pr) } : { text })
  }
  return { version, date, sections: sections.filter((s) => userSections.includes(s.title) && s.changes.length) }
}

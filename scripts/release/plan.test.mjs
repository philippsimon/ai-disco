// @vitest-environment node
import { describe, expect, it } from 'vitest'
import { nextVersion, notes, parseCommit, updateChangelog } from './plan.mjs'

describe('release plan', () => {
  it('reads merge commits with the PR title as body', () => {
    expect(parseCommit('Merge pull request #48 from philippsimon/feature/40-x', 'feat(lights): preview scenes\n\nmore')).toEqual({
      type: 'feat', scope: 'lights', text: 'preview scenes', pr: 48, breaking: false,
    })
  })

  it('reads squash commits and ignores other subjects', () => {
    expect(parseCommit('fix: keep the title (#56)')).toMatchObject({ type: 'fix', text: 'keep the title', pr: 56 })
    expect(parseCommit('Merge branch main into x')).toBeNull()
  })

  it('bumps by the strongest change', () => {
    const c = (type, breaking = false) => ({ type, breaking })
    expect(nextVersion('0.1.0', [c('fix'), c('feat')])).toBe('0.2.0')
    expect(nextVersion('0.2.0', [c('fix')])).toBe('0.2.1')
    expect(nextVersion('0.2.1', [c('feat', true)])).toBe('0.3.0')
    expect(nextVersion('1.2.3', [c('feat', true)])).toBe('2.0.0')
    expect(nextVersion('0.2.0', [c('docs'), c('ci')])).toBeNull()
  })

  it('writes a section the website can read and replaces an older one', () => {
    const s = notes('0.2.0', '0.1.0', [{ type: 'feat', scope: 'ui', text: 'add x', pr: 1 }], '2026-12-18')
    expect(s).toContain('## [0.2.0](https://github.com/philippsimon/ai-disco/compare/v0.1.0...v0.2.0) (2026-12-18)')
    expect(s).toContain('* **ui:** add x ([#1](https://github.com/philippsimon/ai-disco/pull/1))')
    const old = '# Changelog\n\n## [0.2.0](u) (2026-12-17)\n\n* old\n\n## 0.1.0 (2026-12-18)\n\n* first\n'
    const out = updateChangelog(old, '0.2.0', s)
    expect(out.match(/## \[0\.2\.0\]/g)).toHaveLength(1)
    expect(out).not.toContain('* old')
    expect(out).toContain('## 0.1.0 (2026-12-18)')
    expect(out.startsWith('# Changelog\n\n## [0.2.0]')).toBe(true)
  })
})

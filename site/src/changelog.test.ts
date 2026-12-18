import { describe, expect, it } from 'vitest'
import { releaseNotes } from './changelog'

const md = `# Changelog

## [0.2.0](https://github.com/o/r/compare/v0.1.0...v0.2.0) (2027-01-05)


### Features

* **lights:** preview the show without DMX ([#40](https://github.com/o/r/issues/40)) ([abc1234](https://github.com/o/r/commit/abc1234))


### Bug fixes

* keep the crossfade smooth ([#41](https://github.com/o/r/issues/41)) ([def5678](https://github.com/o/r/commit/def5678))
* no link here

## 0.1.0 (2026-12-18)


### Features

* add guest wishes ([#20](https://github.com/o/r/issues/20)) ([0b10405](https://github.com/o/r/commit/0b10405))


### Documentation

* add website ([#16](https://github.com/o/r/issues/16)) ([daab762](https://github.com/o/r/commit/daab762))
`

describe('releaseNotes', () => {
  it('reads the sections of a linked heading', () => {
    expect(releaseNotes(md, '0.2.0')).toEqual({
      version: '0.2.0',
      date: '2027-01-05',
      sections: [
        { title: 'Features', changes: [{ text: 'lights: preview the show without DMX', pr: 40 }] },
        { title: 'Bug fixes', changes: [{ text: 'keep the crossfade smooth', pr: 41 }, { text: 'no link here' }] },
      ],
    })
  })

  it('reads the first release and hides sections that are not for users', () => {
    expect(releaseNotes(md, '0.1.0')).toEqual({
      version: '0.1.0',
      date: '2026-12-18',
      sections: [{ title: 'Features', changes: [{ text: 'add guest wishes', pr: 20 }] }],
    })
  })

  it('returns nothing for an unknown version or no changelog', () => {
    expect(releaseNotes(md, '0.3.0')).toBeUndefined()
    expect(releaseNotes('', '0.0.0')).toBeUndefined()
  })
})

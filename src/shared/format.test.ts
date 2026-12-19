import { entryKeys, formatTime, insertItem, isVideoFile, moveItem, trackLabel } from './format'

describe('formatTime', () => {
  it('formats minutes and hours', () => {
    expect(formatTime(0)).toBe('0:00')
    expect(formatTime(65.9)).toBe('1:05')
    expect(formatTime(3725)).toBe('1:02:05')
    expect(formatTime(-3)).toBe('0:00')
  })
})

describe('trackLabel', () => {
  it('joins artist and title', () => {
    expect(trackLabel({ title: 'Song', artist: 'Band' })).toBe('Band – Song')
    expect(trackLabel({ title: 'Song', artist: null })).toBe('Song')
  })
})

describe('moveItem', () => {
  it('moves without mutating', () => {
    const l = ['a', 'b', 'c']
    expect(moveItem(l, 0, 2)).toEqual(['b', 'c', 'a'])
    expect(l).toEqual(['a', 'b', 'c'])
    expect(moveItem(l, 0, 5)).toEqual(l)
  })
})

describe('isVideoFile', () => {
  it('recognises music video files by extension', () => {
    expect(isVideoFile('/music/Clip.MP4')).toBe(true)
    expect(isVideoFile('C:\\Videos\\Live.mkv')).toBe(true)
    expect(isVideoFile('/music/Song.mp3')).toBe(false)
    expect(isVideoFile('/music/noext')).toBe(false)
  })
})

describe('insertItem', () => {
  it('inserts at the index, clamps it and allows repeats', () => {
    expect(insertItem(['a', 'b'], 'x', 1)).toEqual(['a', 'x', 'b'])
    expect(insertItem(['a', 'b'], 'x', 9)).toEqual(['a', 'b', 'x'])
    expect(insertItem(['a', 'b'], 'a', 0)).toEqual(['a', 'a', 'b'])
  })
})

describe('entryKeys', () => {
  it('numbers repeated ids', () => {
    expect(entryKeys(['a', 'b', 'a'])).toEqual(['a#0', 'b#0', 'a#1'])
  })
})

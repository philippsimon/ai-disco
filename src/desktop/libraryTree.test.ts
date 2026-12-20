import { describe, expect, it } from 'vitest'
import type { Track } from '../shared/types'
import { buildTree, inFolder, placeOf, YOUTUBE_KEY } from './libraryTree'

const song = (id: string, path: string): Track => ({ id, path, title: id, artist: null, album: null, genre: null, year: null, durationSecs: 200 })
const tracks = [
  song('a', '/m/Music/Party/a.mp3'),
  song('b', '/m/Music/Party/80s/b.mp3'),
  song('c', '/m/Music/Wedding/c.flac'),
  song('d', 'D:\\Pool\\House\\d.mp3'),
  song('y', 'youtube:abc'),
]
const roots = ['/m/Music', 'D:\\Pool']

describe('library folder tree (#291)', () => {
  it('lists roots, sub-folders below their parent and YouTube last', () => {
    expect(buildTree(tracks, roots).map((n) => [n.name, n.depth, n.count])).toEqual([
      ['Music', 0, 3],
      ['Party', 1, 2],
      ['80s', 2, 1],
      ['Wedding', 1, 1],
      ['Pool', 0, 1],
      ['House', 1, 1],
      ['YouTube', 0, 1],
    ])
  })

  it('a folder shows the songs of all its sub-folders', () => {
    expect(tracks.filter((t) => inFolder(t, '/m/Music/Party')).map((t) => t.id)).toEqual(['a', 'b'])
    expect(tracks.filter((t) => inFolder(t, '/m/Music')).map((t) => t.id)).toEqual(['a', 'b', 'c'])
    expect(tracks.filter((t) => inFolder(t, YOUTUBE_KEY)).map((t) => t.id)).toEqual(['y'])
    expect(tracks.filter((t) => inFolder(t, null))).toHaveLength(5)
  })

  it('names the place of a song from its music folder on', () => {
    expect(placeOf(tracks[1]!, roots)).toBe('Music / Party / 80s')
    expect(placeOf(tracks[3]!, roots)).toBe('Pool / House')
    expect(placeOf(tracks[4]!, roots)).toBe('YouTube')
    // Outside every music folder: its own folder.
    expect(placeOf(song('x', '/tmp/x.mp3'), roots)).toBe('tmp')
  })
})

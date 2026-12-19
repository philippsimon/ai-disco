import { mount } from '@vue/test-utils'
import LibraryPanel from './LibraryPanel.vue'
import PlaylistPanel from './PlaylistPanel.vue'
import type { PlayerState, Track } from '../../shared/types'

const track = (id: string, title: string): Track => ({
  id, path: `${id}.mp3`, title, artist: 'Band', album: null, genre: null, year: null, durationSecs: 200,
})
const state: PlayerState = {
  playlist: [track('a', 'One'), track('b', 'Two')],
  current: 0, paused: false, positionSecs: 0, durationSecs: 200, crossfadeSecs: 8, fading: false, loading: null, upcoming: [], error: null,
}
const rect = (top: number, height: number, left = 0, width = 300) =>
  () => ({ top, bottom: top + height, height, left, right: left + width, width, x: left, y: top, toJSON: () => ({}) })
const pointer = (type: string, x: number, y: number, extra: Record<string, unknown> = {}) =>
  Object.assign(new Event(type, { bubbles: true, cancelable: true }), { clientX: x, clientY: y, pointerId: 7, button: 0, pointerType: 'mouse', ...extra })

function setup() {
  const lib = mount(LibraryPanel, { props: { tracks: [track('a', 'One'), track('n', 'New')], scanning: false, inPlaylist: new Set(['a', 'b']) }, attachTo: document.body })
  const pl = mount(PlaylistPanel, { props: { state }, attachTo: document.body })
  // Playlist panel at x 400-700, rows 40 px high from y 50.
  pl.element.getBoundingClientRect = rect(0, 400, 400)
  pl.findAll('li').forEach((li, j) => (li.element.getBoundingClientRect = rect(50 + j * 40, 40, 400)))
  return { lib, pl }
}

describe('dragging a library song into the playlist', () => {
  it('inserts the song where it is dropped and shows a ghost and a drop line', async () => {
    const { lib, pl } = setup()
    lib.findAll('li')[1]!.find('.label').element.dispatchEvent(pointer('pointerdown', 50, 50))
    window.dispatchEvent(pointer('pointermove', 60, 60))
    window.dispatchEvent(pointer('pointermove', 500, 80))
    await pl.vm.$nextTick()
    expect(document.querySelector('[data-testid=song-ghost]')?.textContent).toContain('Band – New')
    expect(pl.findAll('li')[1]!.classes()).toContain('drop-before')
    window.dispatchEvent(pointer('pointerup', 500, 80))
    expect(pl.emitted('insert')).toEqual([['n', 1]])
    await pl.vm.$nextTick()
    expect(document.querySelector('[data-testid=song-ghost]')).toBeNull()
    lib.unmount()
    pl.unmount()
  })

  it('does nothing when dropped outside the playlist', () => {
    const { lib, pl } = setup()
    lib.findAll('li')[1]!.find('.label').element.dispatchEvent(pointer('pointerdown', 50, 50))
    window.dispatchEvent(pointer('pointermove', 100, 100))
    window.dispatchEvent(pointer('pointerup', 100, 100))
    expect(pl.emitted('insert')).toBeUndefined()
    lib.unmount()
    pl.unmount()
  })

  it('drags a song that is already in the playlist in again (#228)', () => {
    const { lib, pl } = setup()
    lib.findAll('li')[0]!.find('.label').element.dispatchEvent(pointer('pointerdown', 50, 20))
    window.dispatchEvent(pointer('pointermove', 500, 80))
    window.dispatchEvent(pointer('pointerup', 500, 80))
    expect(pl.emitted('insert')).toEqual([['a', 1]])
    lib.unmount()
    pl.unmount()
  })
})

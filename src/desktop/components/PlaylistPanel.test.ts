import { flushPromises, mount } from '@vue/test-utils'
import PlaylistPanel from './PlaylistPanel.vue'
import type { PlayerState, Track } from '../../shared/types'

const track = (id: string, title: string): Track => ({
  id, path: `${id}.mp3`, title, artist: 'Band', album: null, genre: null, year: null, durationSecs: 200,
})

const state: PlayerState = {
  playlist: [track('a', 'One'), track('b', 'Two'), track('c', 'Three')],
  current: 0,
  paused: false,
  positionSecs: 50,
  durationSecs: 200,
  crossfadeSecs: 8,
  fading: false,
  loading: null,
  upcoming: [
    { index: 1, startsInSecs: 142 },
    { index: 2, startsInSecs: 334 },
  ],
  error: null,
}

describe('PlaylistPanel', () => {
  it('marks the current song and shows when the next ones start', () => {
    const w = mount(PlaylistPanel, { props: { state } })
    const items = w.findAll('li')
    expect(items[0]!.attributes('aria-current')).toBe('true')
    expect(items[1]!.text()).toContain('in 2:22')
    expect(items[2]!.text()).toContain('in 5:34')
  })

  it('shows the deck letter and a stripe as loud as the crossfader lets the deck be (#255)', () => {
    const w = mount(PlaylistPanel, {
      props: { state, decks: [{ trackId: 'a', key: 'a', level: 0.75 }, { trackId: 'b', key: 'b', level: 0.25 }] },
    })
    expect(w.get('[data-testid=row-deck-0]').text()).toBe('A')
    expect(w.get('[data-testid=row-deck-1]').text()).toBe('B')
    const stripes = w.findAll('.stripe')
    expect(stripes[0]!.attributes('style')).toContain('--deck-level: 0.75')
    expect(stripes[1]!.attributes('style')).toContain('--deck-level: 0.25')
    // Songs on no deck keep their number.
    expect(w.findAll('li')[2]!.get('.pos').text()).toBe('3')
  })

  it('scrolls to the songs on the players when the song changes (#258)', async () => {
    const many: PlayerState = { ...state, playlist: 'abcdefghij'.split('').map((c) => track(c, c.toUpperCase())), upcoming: [] }
    const w = mount(PlaylistPanel, { props: { state: many }, attachTo: document.body })
    const ol = w.get('ol').element as HTMLOListElement
    Object.defineProperty(ol, 'clientHeight', { value: 200 })
    const scrollTo = vi.fn((o: ScrollToOptions) => (ol.scrollTop = o.top ?? 0))
    ol.scrollTo = scrollTo as unknown as typeof ol.scrollTo
    ol.getBoundingClientRect = () => ({ top: -ol.scrollTop, bottom: 200 - ol.scrollTop }) as DOMRect
    w.findAll('li').forEach((li, i) => {
      li.element.getBoundingClientRect = () => ({ top: i * 40 - ol.scrollTop, bottom: i * 40 + 40 - ol.scrollTop }) as DOMRect
    })
    await flushPromises()
    await w.setProps({ state: { ...many, current: 6 } })
    await flushPromises()
    // Rows 6..8 (previous, playing, next) come into view.
    expect(scrollTo).toHaveBeenLastCalledWith({ top: 200, behavior: 'smooth' })
    w.unmount()
  })

  it('emits fadeTo with the song index', async () => {
    const w = mount(PlaylistPanel, { props: { state } })
    await w.get('[aria-label="Fade to Band – Three"]').trigger('click')
    expect(w.emitted('fadeTo')).toEqual([[2]])
  })

  it('hides the hold option for now (#208)', () => {
    const w = mount(PlaylistPanel, { props: { state } })
    expect(w.find('[data-testid=hold]').exists()).toBe(false)
  })

  it('sets a song to loop until the DJ continues', async () => {
    const w = mount(PlaylistPanel, { props: { state, showHold: true } })
    await w.findAll('[data-testid=hold]')[1]!.trigger('click')
    await w.get('[data-testid=hold-loop]').setValue(true)
    expect(w.emitted('hold')).toEqual([['b', { loopUntilContinue: true, fromChorus: false, playSecs: null }]])
  })

  describe('drag and drop', () => {
    const pointer = (type: string, y: number, extra: Record<string, unknown> = {}) =>
      Object.assign(new Event(type, { bubbles: true, cancelable: true }), { clientX: 10, clientY: y, pointerId: 1, button: 0, pointerType: 'mouse', ...extra })
    // Rows are 40 px high, starting at y = 0.
    function mountWithRows() {
      const w = mount(PlaylistPanel, { props: { state }, attachTo: document.body })
      w.findAll('li').forEach((li, j) => {
        li.element.getBoundingClientRect = () => ({ top: j * 40, bottom: j * 40 + 40, height: 40, left: 0, right: 300, width: 300, x: 0, y: j * 40, toJSON: () => ({}) })
      })
      return w
    }

    it('has no up/down arrow buttons', () => {
      const w = mount(PlaylistPanel, { props: { state } })
      expect(w.html()).not.toContain('Move Band – One up')
      expect(w.findAll('[data-testid=drag-handle]')).toHaveLength(3)
    })

    it('moves a song to where it is dropped and shows a drop line', async () => {
      const w = mountWithRows()
      w.findAll('li')[2]!.find('.label').element.dispatchEvent(pointer('pointerdown', 100))
      window.dispatchEvent(pointer('pointermove', 70))
      window.dispatchEvent(pointer('pointermove', 10))
      await w.vm.$nextTick()
      expect(w.findAll('li')[0]!.classes()).toContain('drop-before')
      expect(w.findAll('li')[2]!.classes()).toContain('dragged')
      window.dispatchEvent(pointer('pointerup', 10))
      expect(w.emitted('move')).toEqual([[2, 0]])
      w.unmount()
    })

    it('drops after the last song', () => {
      const w = mountWithRows()
      w.findAll('li')[0]!.find('.label').element.dispatchEvent(pointer('pointerdown', 20))
      window.dispatchEvent(pointer('pointermove', 115))
      window.dispatchEvent(pointer('pointerup', 115))
      expect(w.emitted('move')).toEqual([[0, 2]])
      w.unmount()
    })

    it('does not move on a click without movement or from a button', () => {
      const w = mountWithRows()
      w.findAll('li')[1]!.find('.label').element.dispatchEvent(pointer('pointerdown', 60))
      window.dispatchEvent(pointer('pointermove', 62))
      window.dispatchEvent(pointer('pointerup', 62))
      w.findAll('li')[1]!.find('.fade').element.dispatchEvent(pointer('pointerdown', 60))
      window.dispatchEvent(pointer('pointermove', 5))
      window.dispatchEvent(pointer('pointerup', 5))
      expect(w.emitted('move')).toBeUndefined()
      w.unmount()
    })

    it('on touch only the handle starts a drag', () => {
      const w = mountWithRows()
      w.findAll('li')[2]!.find('.label').element.dispatchEvent(pointer('pointerdown', 100, { pointerType: 'touch' }))
      window.dispatchEvent(pointer('pointermove', 10, { pointerType: 'touch' }))
      window.dispatchEvent(pointer('pointerup', 10, { pointerType: 'touch' }))
      expect(w.emitted('move')).toBeUndefined()
      w.findAll('[data-testid=drag-handle]')[2]!.element.dispatchEvent(pointer('pointerdown', 100, { pointerType: 'touch' }))
      window.dispatchEvent(pointer('pointermove', 10, { pointerType: 'touch' }))
      window.dispatchEvent(pointer('pointerup', 10, { pointerType: 'touch' }))
      expect(w.emitted('move')).toEqual([[2, 0]])
      w.unmount()
    })

    it('moves a song with the arrow keys on its handle', async () => {
      const w = mount(PlaylistPanel, { props: { state } })
      const grips = w.findAll('[data-testid=drag-handle]')
      await grips[2]!.trigger('keydown', { key: 'ArrowUp' })
      await grips[0]!.trigger('keydown', { key: 'ArrowUp' })
      await grips[0]!.trigger('keydown', { key: 'End' })
      expect(w.emitted('move')).toEqual([[2, 1], [0, 2]])
    })
  })

  it('hides fade, cut and pre-listen for the playing song', () => {
    const w = mount(PlaylistPanel, { props: { state } })
    const [now, next] = w.findAll('li')
    expect(now!.findAll('.actions .off')).toHaveLength(3)
    expect(now!.find('[data-testid=cue]').classes()).toContain('off')
    expect(next!.findAll('.actions .off')).toHaveLength(0)
  })
})

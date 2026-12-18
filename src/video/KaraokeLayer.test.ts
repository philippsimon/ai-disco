import { mount } from '@vue/test-utils'
import KaraokeLayer from './KaraokeLayer.vue'
import { timeLyrics } from './karaoke'
import type { LyricsStyle } from '../shared/types'

// Made-up lyrics (no copyrighted text in the repository).
const lines = timeLyrics({
  lines: [
    {
      time: 1,
      text: 'Oh my party heart',
      words: [
        { time: 1, text: 'Oh ' },
        { time: 1.4, text: 'my ' },
        { time: 1.8, text: 'party ' },
        { time: 2.4, text: 'heart' },
      ],
      end: 3,
    },
    { time: 4, text: 'Keep on dancing' },
  ],
})

const props = (style: LyricsStyle, pos = 1.9) => ({
  lines,
  pos,
  palette: [
    [1, 0, 0],
    [0, 0, 1],
  ] as [number, number, number][],
  pulse: 0.5,
  display: { style, highlight: 'underline' as const, overlay: false },
})

describe('KaraokeLayer', () => {
  it('marks sung, current and coming words in the classic style', () => {
    const w = mount(KaraokeLayer, { props: props('classic') })
    expect(w.findAll('.w.past').map((e) => e.text())).toEqual(['Oh', 'my'])
    expect(w.find('.w.now').text()).toBe('party')
    expect(w.find('.next').text()).toBe('Keep on dancing')
    expect(w.classes()).toContain('hl-underline')
  })

  it('shows only the words sung so far on the poster, each in a colour', () => {
    const w = mount(KaraokeLayer, { props: props('poster') })
    const words = w.findAll('.poster .w')
    expect(words.map((e) => e.text())).toEqual(['Oh', 'my', 'party'])
    expect(words[0]!.attributes('style')).not.toBe(words[1]!.attributes('style'))
  })

  it('shows the current word big in the kinetic style and previews the next line in pauses', async () => {
    const w = mount(KaraokeLayer, { props: props('kinetic') })
    expect(w.find('.big').text()).toBe('party')
    await w.setProps({ pos: 3.5 })
    expect(w.find('.big').text()).toBe('heart')
    await w.setProps({ pos: 0.5 })
    expect(w.find('.big').exists()).toBe(false)
    expect(w.text()).toContain('Oh my party heart')
  })

  it.each(['neon', 'flow'] as const)('renders the %s style', (style) => {
    const w = mount(KaraokeLayer, { props: props(style) })
    expect(w.find(`.${style}`).exists()).toBe(true)
    expect(w.find('.w.now').text()).toBe('party')
  })
})

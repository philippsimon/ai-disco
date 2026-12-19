import { mount } from '@vue/test-utils'
import OverlayLayer from './OverlayLayer.vue'
import type { Overlays, ShowDeck } from '../shared/types'

const deck: ShowDeck = {
  trackId: 't1',
  title: 'Night Drive',
  artist: 'The Testers',
  position: 3,
  gain: 1,
  hasVideo: false,
  hasLyrics: false,
  bpm: 120,
  lastBeat: 2.5,
  section: 'verse',
  energy: 0.5,
  palette: [[1, 0, 0.5]],
  paletteSource: 'lights',
}
const off: Overlays = { nowPlaying: false, wishQr: false, wifi: '', info: '', countdownTo: '', countdownLabel: '' }
const props = (o: Partial<Overlays>, pos = 3) => ({
  overlays: { ...off, ...o },
  deck,
  pos,
  playing: true,
  screenKey: 'k 1',
  now: new Date(2026, 11, 31, 23, 58, 0).getTime(),
})

describe('OverlayLayer', () => {
  it('shows nothing when all overlays are off', () => {
    expect(mount(OverlayLayer, { props: props({}) }).text()).toBe('')
  })

  it('shows title and artist at the song start only', () => {
    const w = mount(OverlayLayer, { props: props({ nowPlaying: true }) })
    expect(w.get('[data-testid=now-playing]').text()).toContain('Night Drive')
    expect(w.text()).toContain('The Testers')
    expect(mount(OverlayLayer, { props: props({ nowPlaying: true }, 30) }).find('[data-testid=now-playing]').exists()).toBe(false)
  })

  it('shows the text of a running announcement', () => {
    const w = mount(OverlayLayer, { props: { ...props({}), announcement: 'Dinner is served!' } })
    expect(w.get('[data-testid=announcement]').text()).toBe('Dinner is served!')
  })

  it('shows an approved dedication with the guest name', () => {
    const w = mount(OverlayLayer, { props: { ...props({}), dedication: { text: 'For Anna, happy birthday!', name: 'Max' } } })
    expect(w.get('[data-testid=dedication]').text()).toContain('For Anna, happy birthday!')
    expect(w.text()).toContain('from Max')
  })

  it('shows the wish QR code with Wi-Fi, info line and countdown', () => {
    const w = mount(OverlayLayer, {
      props: props({
        wishQr: true,
        wifi: 'Wi-Fi: Party',
        info: 'Buffet opens at 19:00',
        countdownTo: '2027-01-01T00:00',
        countdownLabel: 'Happy New Year!',
      }),
    })
    expect(w.get('[data-testid=wish-qr] img').attributes('src')).toBe('/api/show/guest-qr?key=k%201')
    expect(w.text()).toContain('Wish a song')
    expect(w.text()).toContain('Wi-Fi: Party')
    expect(w.get('[data-testid=info]').text()).toBe('Buffet opens at 19:00')
    expect(w.get('[data-testid=countdown]').text()).toContain('02:00')
  })
})

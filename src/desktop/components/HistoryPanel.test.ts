import { mount, flushPromises } from '@vue/test-utils'
import HistoryPanel from './HistoryPanel.vue'

const rec = (title: string, skipped: boolean, crowd: number | null) => ({
  trackId: title, path: `/${title}.mp3`, title, artist: 'Band', startedAt: 1766102400, playedSecs: skipped ? 20 : 200, durationSecs: 200, skipped, crowd, wished: !skipped,
})

vi.mock('../engine', () => ({
  historySettings: vi.fn(async () => ({ enabled: true, useInPlanning: true, avoidLastEvent: false })),
  setHistorySettings: vi.fn(async () => {}),
  historyEvents: vi.fn(async () => [{ id: '2026-12-19T19-00', startedAt: 1766102400, songs: 2, skipped: 1 }]),
  historyEvent: vi.fn(async () => [rec('Opener', false, 0.8), rec('Dud', true, null)]),
  exportHistory: vi.fn(async () => {}),
  pickSetListTarget: vi.fn(async () => '/tmp/set.csv'),
}))

const button = (w: ReturnType<typeof mount>, text: string) => w.findAll('button').find((b) => b.text() === text)!

describe('HistoryPanel', () => {
  it('shows an event set list and exports it', async () => {
    const eng = await import('../engine')
    const w = mount(HistoryPanel)
    await flushPromises()
    const ev = w.get('[data-testid="history-event"]')
    expect(ev.text()).toContain('2 songs, 1 skipped')
    await ev.get('button.link').trigger('click')
    await flushPromises()
    expect(ev.text()).toContain('Band – Opener')
    expect(ev.text()).toContain('💃 80%')
    expect(ev.get('li.skipped').text()).toContain('Dud')
    await button(w, 'Export set list').trigger('click')
    await flushPromises()
    expect(eng.exportHistory).toHaveBeenCalledWith('2026-12-19T19-00', '/tmp/set.csv')
  })

  it('saves the planning options', async () => {
    const eng = await import('../engine')
    const w = mount(HistoryPanel)
    await flushPromises()
    await w.get('[data-testid="avoid-last"] input').setValue(true)
    expect(eng.setHistorySettings).toHaveBeenCalledWith({ enabled: true, useInPlanning: true, avoidLastEvent: true })
  })
})

import { mount, flushPromises } from '@vue/test-utils'
import TimelinePanel from './TimelinePanel.vue'

const track = (id: string, title: string) => ({ id, path: id, title, artist: 'Band', album: null, genre: null, year: null, durationSecs: 180 })
const library = [track('a', 'Opener'), track('b', 'Our Song'), track('c', 'Peak')]

let view = { timeline: { phases: [] as object[], autoSwitch: false, plan: [] as string[][] }, current: null as number | null }

vi.mock('../engine', () => ({
  timeline: vi.fn(async () => JSON.parse(JSON.stringify(view))),
  setTimeline: vi.fn(async (tl) => {
    view = { ...view, timeline: JSON.parse(JSON.stringify(tl)) }
  }),
  planEvening: vi.fn(async () => ({
    title: 'Anna & Ben',
    summary: 'Calm dinner, big party.',
    plannedBy: 'Claude',
    phases: [
      { name: 'Dinner', tracks: [library[0]], reasons: ['warm start'], minutes: 3 },
      { name: 'Party', tracks: [library[1], library[2]], reasons: ['', 'peak'], minutes: 6 },
    ],
  })),
  useEvening: vi.fn(async () => {}),
  startPhase: vi.fn(async () => {}),
}))

const button = (w: ReturnType<typeof mount>, text: string) => w.findAll('button').find((b) => b.text() === text)!

describe('TimelinePanel', () => {
  it('fills a wedding example, adds a fixed song, plans and uses the evening', async () => {
    const eng = await import('../engine')
    const w = mount(TimelinePanel, { props: { library } })
    await flushPromises()
    await button(w, 'Start with a wedding example').trigger('click')
    await flushPromises()
    const phases = w.findAll('[data-testid="phase"]')
    expect(phases).toHaveLength(5)
    expect((phases[2]!.get('input').element as HTMLInputElement).value).toBe('First dance')

    const pick = phases[2]!.find('input[list="timeline-songs"]')
    await pick.setValue('Band – Our Song')
    await pick.trigger('change')
    await flushPromises()
    expect(eng.setTimeline).toHaveBeenLastCalledWith(expect.objectContaining({ phases: expect.arrayContaining([expect.objectContaining({ name: 'First dance', fixed: ['b'] })]) }))

    await button(w, 'Plan the evening').trigger('click')
    await flushPromises()
    expect(w.get('[data-testid="evening"]').text()).toContain('Party · 2 songs')
    await button(w, 'Use as playlist').trigger('click')
    expect(eng.useEvening).toHaveBeenCalledWith([['a'], ['b', 'c']])
  })
})

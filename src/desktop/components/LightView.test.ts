import { mount, flushPromises } from '@vue/test-utils'
import LightView from './LightView.vue'
import type { LightConfig, SceneInfo } from '../../shared/types'

const track = { id: 'a', path: 'a.flac', title: 'Golden Hour', artist: 'Lena', album: null, genre: null, year: null, durationSecs: 200 }
const scene = {
  rig: '1', rigFixtures: ['Laser'], status: 'draft' as const, origin: 'ai' as const, requests: [],
  sections: [{ section: 'chorus' as const, idea: 'Tunnels', changeEveryBars: 4, dark: [], cues: [] }],
}
let info: SceneInfo
const calls: string[] = []
const saved: LightConfig[] = []
const previews: string[] = []

const config = (): LightConfig => ({
  output: { kind: 'off' },
  show: { master: 1, strobeAllowed: false, presets: [], activePreset: null, aiPlans: true, look: '' },
  profiles: [],
  groups: [],
  lyrics: { enabled: false, cues: [] },
  palette: { fromVideo: false, fromLyrics: false },
  patch: [{ name: 'Laser', universe: 0, address: 1, profile: { name: 'L', channels: [{ type: 'pattern', ranges: [{ from: 0, to: 15, name: 'Tunnel', description: '' }] }] } }],
})

vi.mock('../engine', () => ({
  lightsConfig: vi.fn(async () => config()),
  setLightsConfig: vi.fn(async (c: LightConfig) => {
    saved.push(c)
  }),
  lightsStatus: vi.fn(async () => ({
    bpm: 124, section: 'chorus', analyzing: [], outputError: null, looks: [], figures: [], dark: [], live: [],
    hueLamps: [{ name: 'Sofa', kind: 'color', fast: true, look: { dimmer: 1, r: 1, g: 0, b: 0, w: 0, uv: 0, strobe: 0, pan: 0, tilt: 0 } }],
  })),
  lightsLive: vi.fn(),
  getLibrary: vi.fn(async () => [track]),
  playerState: vi.fn(async () => ({ playlist: [track], current: 0 })),
  sceneInfo: vi.fn(async () => info),
  scenePreview: vi.fn(async (_id: string, _t: number, look: string) => {
    previews.push(look)
    return {
      looks: [{ dimmer: 1, r: 0, g: 1, b: 0, w: 0, uv: 0, strobe: 0, pan: 0.5, tilt: 0.5, speed: 0.5, zoom: 0.5 }],
      figures: [{ index: 0, fixture: 'Laser', channel: 'Figure', figure: 'Tunnel' }],
      dark: [],
      section: 'chorus',
      idea: 'Tunnels',
      hue: [],
    }
  }),
  sceneApprove: vi.fn(async (_id: string, yes: boolean) => {
    calls.push(`approve ${yes}`)
  }),
  sceneRevise: vi.fn(async (_id: string, request: string) => {
    calls.push(`revise ${request}`)
  }),
  scenePlan: vi.fn(),
  sceneAdapt: vi.fn(),
}))

const draft = (): SceneInfo => ({
  track, analysing: false, bpm: 120, durationSecs: 200, sections: [{ start: 0, end: 200, kind: 'chorus', energy: 1 }],
  scene, ai: { state: 'planned' }, adaptableFrom: null, file: '/songs/lena-golden-hour.yaml',
})

beforeEach(() => {
  vi.useFakeTimers()
  saved.length = 0
  previews.length = 0
  calls.length = 0
  info = draft()
})
afterEach(() => vi.useRealTimers())

async function mountView() {
  const w = mount(LightView)
  await flushPromises()
  await vi.advanceTimersByTimeAsync(150)
  await flushPromises()
  return w
}

describe('LightView', () => {
  it('changes the live style with one click and shows the Hue lamps', async () => {
    const w = await mountView()
    expect(w.get('[data-testid=mode-live]').attributes('aria-selected')).toBe('true')
    expect(w.findAll('[data-testid=hue-lamp]')).toHaveLength(1)
    await w.get('[data-look="circles"]').trigger('click')
    expect(saved.at(-1)!.show.look).toBe('circles')
    expect(w.get('[data-look="circles"]').attributes('aria-pressed')).toBe('true')
    w.unmount()
  })

  it('tries styles in the preview without touching the lamps, then takes one live', async () => {
    const w = await mountView()
    await w.get('[data-testid=mode-preview]').trigger('click')
    await flushPromises()
    expect(w.text()).toContain('the lamps keep playing the live show')
    expect(w.get('[data-testid=preview-song] select').element).toBeTruthy()
    await w.get('[data-look="sunset"]').trigger('click')
    await flushPromises()
    expect(previews.at(-1)).toBe('sunset')
    expect(saved).toHaveLength(0)
    expect(w.find('svg text').text()).toBe('Tunnel')
    await w.get('[data-testid=take-live]').trigger('click')
    expect(saved.at(-1)!.show.look).toBe('sunset')
    w.unmount()
  })

  it('approves the scene of the playing song and sends a change request', async () => {
    const w = await mountView()
    await vi.advanceTimersByTimeAsync(1000)
    await flushPromises()
    expect(w.get('[data-testid="scene-status"]').text()).toContain('Draft')
    expect(w.text()).toContain('/songs/lena-golden-hour.yaml')
    await w.findAll('button').find((b) => b.text() === 'Approve scene')!.trigger('click')
    await w.get('[data-testid="scene-request"]').setValue('lasers off in the intro')
    await w.get('[data-testid=scene] form').trigger('submit')
    await flushPromises()
    expect(calls).toEqual(['approve true', 'revise lasers off in the intro'])
    w.unmount()
  })

  it('offers to adapt a scene approved for an earlier rig', async () => {
    info = { ...draft(), scene: null, ai: { state: 'auto' }, adaptableFrom: ['Old laser'], file: null }
    const w = await mountView()
    await vi.advanceTimersByTimeAsync(1000)
    await flushPromises()
    expect(w.text()).toContain('earlier rig (Old laser)')
    expect(w.findAll('button').some((b) => b.text() === 'Adapt to this rig with AI')).toBe(true)
    w.unmount()
  })
})

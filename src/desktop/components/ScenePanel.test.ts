import { mount, flushPromises } from '@vue/test-utils'
import ScenePanel from './ScenePanel.vue'
import type { LightConfig, SceneInfo } from '../../shared/types'

const track = { id: 'a', path: 'a.flac', title: 'Golden Hour', artist: 'Lena', album: null, genre: null, year: null, durationSecs: 200 }
const scene = {
  rig: '1', rigFixtures: ['Laser'], status: 'draft' as const, origin: 'ai' as const, requests: [],
  sections: [{ section: 'chorus' as const, idea: 'Tunnels', changeEveryBars: 4, dark: [], cues: [] }],
}
let info: SceneInfo
const calls: string[] = []

vi.mock('../engine', () => ({
  getLibrary: vi.fn(async () => [track]),
  playerState: vi.fn(async () => ({ playlist: [], current: null })),
  scenesToAdapt: vi.fn(async () => []),
  sceneInfo: vi.fn(async () => info),
  scenePreview: vi.fn(async () => ({
    looks: [{ dimmer: 1, r: 0, g: 1, b: 0, w: 0, uv: 0, strobe: 0, pan: 0.5, tilt: 0.5, speed: 0.5, zoom: 0.5 }],
    figures: [{ index: 0, fixture: 'Laser', channel: 'Figure', figure: 'Tunnel' }],
    dark: [],
    section: 'chorus',
    idea: 'Tunnels',
  })),
  sceneApprove: vi.fn(async (_id: string, yes: boolean) => {
    calls.push(`approve ${yes}`)
  }),
  sceneRevise: vi.fn(async (_id: string, request: string) => {
    calls.push(`revise ${request}`)
  }),
  scenePlan: vi.fn(),
  sceneAdapt: vi.fn(),
}))

const config: LightConfig = {
  output: { kind: 'off' },
  show: { master: 1, strobeAllowed: false, presets: [], activePreset: null, aiPlans: true },
  profiles: [],
  groups: [],
  lyrics: { enabled: false, cues: [] },
  palette: { fromVideo: false, fromLyrics: false },
  patch: [{ name: 'Laser', universe: 0, address: 1, profile: { name: 'L', channels: [{ type: 'pattern', ranges: [{ from: 0, to: 15, name: 'Tunnel', description: '' }] }] } }],
}

describe('ScenePanel', () => {
  it('previews a draft scene, approves it and sends a change request', async () => {
    info = { track, analysing: false, bpm: 120, durationSecs: 200, sections: [{ start: 0, end: 200, kind: 'chorus', energy: 1 }], scene, ai: { state: 'planned' }, adaptableFrom: null, file: '/songs/lena-golden-hour.yaml' }
    const w = mount(ScenePanel, { props: { config } })
    await flushPromises()
    await flushPromises()
    expect(w.get('[data-testid="scene-status"]').text()).toContain('Draft')
    expect(w.get('[data-testid="scene-now"]').text()).toContain('Laser: Tunnel')
    expect(w.find('svg text').text()).toBe('Tunnel')
    expect(w.text()).toContain('/songs/lena-golden-hour.yaml')
    await w.findAll('button').find((b) => b.text() === 'Approve scene')!.trigger('click')
    await w.get('[data-testid="scene-request"]').setValue('lasers off in the intro')
    await w.get('form').trigger('submit')
    await flushPromises()
    expect(calls).toEqual(['approve true', 'revise lasers off in the intro'])
    w.unmount()
  })

  it('offers to adapt a scene approved for an earlier rig', async () => {
    info = { track, analysing: false, bpm: 120, durationSecs: 200, sections: [], scene: null, ai: { state: 'auto' }, adaptableFrom: ['Old laser'], file: null }
    const w = mount(ScenePanel, { props: { config } })
    await flushPromises()
    await flushPromises()
    expect(w.text()).toContain('earlier rig (Old laser)')
    expect(w.findAll('button').some((b) => b.text() === 'Adapt to this rig with AI')).toBe(true)
    w.unmount()
  })
})

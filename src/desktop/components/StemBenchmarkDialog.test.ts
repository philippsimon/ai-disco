import { mount, flushPromises } from '@vue/test-utils'
import StemBenchmarkDialog from './StemBenchmarkDialog.vue'
import * as engine from '../engine'
import type { StemBenchmark, StemModelStatus } from '../../shared/types'

const bench: StemBenchmark = {
  trackId: 'b',
  title: 'Song B',
  songSecs: 240,
  running: true,
  runs: [
    { model: 'scnet', device: 'cpu', secs: 48.2, error: null },
    { model: 'scnet', device: 'gpu', secs: null, error: 'no device' },
    { model: 'stemFission', device: 'gpu', secs: null, error: null },
  ],
}

vi.mock('../engine', () => ({
  getLibrary: vi.fn(async () => [
    { id: 'a', title: 'Song A', path: '/a.mp3' },
    { id: 'b', title: 'Song B', path: '/b.mp3' },
    { id: 'y', title: 'Video', path: 'youtube:abc' },
  ]),
  stemBenchmark: vi.fn(async () => null),
  startStemBenchmark: vi.fn(async () => undefined),
  stopStemBenchmark: vi.fn(async () => undefined),
}))

const model = (id: StemModelStatus['id'], downloaded: boolean, available = true): StemModelStatus => ({
  id,
  downloaded,
  available,
  bytes: 45_100_000,
  sdr: [1, 1, 1, 1],
  licenceUnclear: false,
  needsGpu: id === 'stemFission',
})

const open = async () => {
  const w = mount(StemBenchmarkDialog, {
    props: { models: [model('scnet', true), model('scnetLarge', false), model('stemFission', true)] },
    global: { stubs: { teleport: true } },
  })
  await flushPromises()
  return w
}

describe('StemBenchmarkDialog', () => {
  it('starts with a local song and the downloaded models', async () => {
    const w = await open()
    expect(w.findAll('option').map((o) => o.text())).toEqual(['Song A', 'Song B'])
    expect(w.text()).toContain('45 MB')
    expect(w.find('[data-testid=bench-table]').exists()).toBe(false)
    await w.get('[data-testid=bench-start]').trigger('click')
    expect(engine.startStemBenchmark).toHaveBeenCalledWith('a', ['scnet', 'stemFission'])
    w.unmount()
  })

  it('shows times, failures and the running measurement, and stops', async () => {
    vi.mocked(engine.stemBenchmark).mockResolvedValue(bench)
    const w = await open()
    const cells = w.findAll('.cell').map((c) => c.text())
    expect(cells[0]).toContain('0:48')
    expect(cells).toHaveLength(3)
    expect(w.findAll('.cell')[1]!.attributes('title')).toBe('no device')
    expect((w.get('[data-testid=bench-song]').element as HTMLSelectElement).value).toBe('b')
    await w.get('[data-testid=bench-stop]').trigger('click')
    expect(engine.stopStemBenchmark).toHaveBeenCalled()
    w.unmount()
  })
})

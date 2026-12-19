import { announce, readingSecs } from './mc'
import * as engine from './engine'

vi.mock('./engine', () => ({
  mcStart: vi.fn(async () => undefined),
  mcEnd: vi.fn(async () => undefined),
}))

describe('mc', () => {
  it('estimates reading time from the words', () => {
    expect(readingSecs('one two three four five')).toBe(2)
    expect(readingSecs(Array(25).fill('word').join(' '))).toBe(10)
  })

  it('ducks, speaks and restores, marking a scheduled announcement done', async () => {
    vi.useFakeTimers()
    const done = announce('Dinner is served', 'a1', 'en', null)
    await vi.runAllTimersAsync()
    expect(await done).toBe(true)
    expect(engine.mcStart).toHaveBeenCalledWith('Dinner is served')
    expect(engine.mcEnd).toHaveBeenCalledWith('a1')
    vi.useRealTimers()
  })
})

import { backoffDelay, onWake, recall, remember } from './reconnect'

describe('reconnect helpers', () => {
  it('backs off exponentially up to 15 s', () => {
    expect([0, 1, 2, 3, 4, 5, 10].map(backoffDelay)).toEqual([1000, 2000, 4000, 8000, 15000, 15000, 15000])
  })

  it('wakes up when the network is back', () => {
    const cb = vi.fn()
    const stop = onWake(cb)
    dispatchEvent(new Event('online'))
    expect(cb).toHaveBeenCalledTimes(1)
    stop()
    dispatchEvent(new Event('online'))
    expect(cb).toHaveBeenCalledTimes(1)
  })

  it('remembers the last value', () => {
    localStorage.clear()
    expect(recall('x')).toBeNull()
    remember('x', { a: 1 })
    expect(recall('x')).toEqual({ a: 1 })
  })
})

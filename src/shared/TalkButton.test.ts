import { mount } from '@vue/test-utils'
import TalkButton from './TalkButton.vue'

describe('TalkButton', () => {
  it('ducks while held and releases on pointer up', async () => {
    vi.useFakeTimers()
    const send = vi.fn(async () => undefined)
    const w = mount(TalkButton, { props: { send } })
    await w.get('button').trigger('pointerdown')
    expect(send).toHaveBeenLastCalledWith(true)
    vi.advanceTimersByTime(1000)
    await w.get('button').trigger('pointerup')
    expect(send).toHaveBeenLastCalledWith(false)
    vi.useRealTimers()
  })

  it('toggles on a click without holding', async () => {
    const send = vi.fn(async () => undefined)
    const w = mount(TalkButton, { props: { send } })
    await w.get('button').trigger('click')
    expect(send).toHaveBeenLastCalledWith(true)
    expect(w.get('button').attributes('aria-pressed')).toBe('true')
    await w.get('button').trigger('click')
    expect(send).toHaveBeenLastCalledWith(false)
  })
})

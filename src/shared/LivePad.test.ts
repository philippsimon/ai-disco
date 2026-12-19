import { mount } from '@vue/test-utils'
import LivePad from './LivePad.vue'

describe('LivePad', () => {
  it('sends hits, holds the blackout and moves the colour fader', async () => {
    const send = vi.fn()
    const w = mount(LivePad, { props: { send, strobeAllowed: false, active: ['blinder'] } })
    const btn = (text: string) => w.findAll('button').find((b) => b.text() === text)!
    await btn('Blinder').trigger('click')
    expect(send).toHaveBeenLastCalledWith({ type: 'blinder' })
    expect(btn('Blinder').classes()).toContain('on')
    expect(btn('Strobe').attributes('disabled')).toBeDefined()
    await btn('Blackout').trigger('pointerdown')
    expect(send).toHaveBeenLastCalledWith({ type: 'blackout', on: true })
    await btn('Blackout').trigger('pointerup')
    expect(send).toHaveBeenLastCalledWith({ type: 'blackout', on: false })
    await w.find('input[type="color"]').setValue('#ff0000')
    await w.find('input[type="range"]').setValue('0.5')
    expect(send).toHaveBeenLastCalledWith({ type: 'colour', hue: 0, amount: 0.5 })
    await btn('Colour hit').trigger('click')
    expect(send).toHaveBeenLastCalledWith({ type: 'colourHit', hue: 0 })
  })
})

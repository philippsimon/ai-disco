import { comboOf, controlSettings, installShortcuts, isTyping, keyLabel, recording } from './shortcuts'

const key = (code: string, extra: Partial<KeyboardEventInit> = {}) => new KeyboardEvent('keydown', { code, bubbles: true, cancelable: true, ...extra })

describe('shortcuts', () => {
  afterEach(() => {
    controlSettings.value = null
    recording.value = false
  })

  it('names key combos', () => {
    expect(comboOf({ code: 'KeyB', ctrlKey: false, altKey: false, shiftKey: true, metaKey: false })).toBe('Shift+KeyB')
    expect(keyLabel('Shift+KeyB')).toBe('Shift+B')
    expect(keyLabel('Digit1')).toBe('1')
  })

  it('runs bound actions but not while typing or recording', () => {
    controlSettings.value = {
      midi: true,
      keys: true,
      bindings: [
        { action: { type: 'blackout' }, key: 'KeyB', midi: null },
        { action: { type: 'next' }, key: 'Shift+KeyN', midi: null },
      ],      pads: [],
    }
    const run = vi.fn()
    const stop = installShortcuts(run)
    window.dispatchEvent(key('KeyB'))
    window.dispatchEvent(key('KeyN', { shiftKey: true }))
    window.dispatchEvent(key('KeyN'))
    expect(run.mock.calls.map((c) => c[0].type)).toEqual(['blackout', 'next'])
    const input = document.createElement('input')
    document.body.appendChild(input)
    expect(isTyping(input)).toBe(true)
    input.dispatchEvent(key('KeyB'))
    recording.value = true
    window.dispatchEvent(key('KeyB'))
    recording.value = false
    controlSettings.value.keys = false
    window.dispatchEvent(key('KeyB'))
    expect(run).toHaveBeenCalledTimes(2)
    stop()
    input.remove()
  })
})

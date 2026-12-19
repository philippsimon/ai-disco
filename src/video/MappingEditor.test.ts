import { mount } from '@vue/test-utils'
import MappingEditor from './MappingEditor.vue'

describe('MappingEditor', () => {
  it('drags a corner and saves the mapping, R resets it', async () => {
    vi.stubGlobal('innerWidth', 1000)
    vi.stubGlobal('innerHeight', 500)
    const w = mount(MappingEditor, { props: { corners: null }, attachTo: document.body })
    expect(w.text()).toContain('Drag the corners')
    await w.findAll('button')[1]!.trigger('pointerdown')
    window.dispatchEvent(Object.assign(new Event('pointermove'), { clientX: 900, clientY: 50 }))
    window.dispatchEvent(new Event('pointerup'))
    const saved = w.emitted('save')!.at(-1)![0] as number[][]
    expect(saved[1]).toEqual([0.9, 0.1])
    expect(saved[0]).toEqual([0, 0])
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'r' }))
    expect(w.emitted('save')!.at(-1)![0]).toBeNull()
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'm' }))
    expect(w.emitted('close')).toBeTruthy()
    w.unmount()
    vi.unstubAllGlobals()
  })
})

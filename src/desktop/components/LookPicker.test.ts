import { mount } from '@vue/test-utils'
import { reactive } from 'vue'
import LookPicker from './LookPicker.vue'
import type { ShowSettings } from '../../shared/types'

describe('LookPicker', () => {
  it('lists the looks by kind and triggers one', async () => {
    const show: ShowSettings = reactive({ master: 1, strobeAllowed: false, aiPlans: true, presets: [], activePreset: null })
    const w = mount(LookPicker, { props: { show } })
    expect(w.findAll('optgroup').map((g) => g.attributes('label'))).toEqual(['Movement', 'Colour', 'Intensity', 'Moments'])
    expect(w.text()).toContain('Ballyhoo (figure 8)')
    await w.find('select').setValue('first-dance')
    expect(show.look).toBe('first-dance')
    await w.find('select').setValue('')
    expect(show.look).toBe('')
    expect(w.emitted('save')!.length).toBe(2)
  })
})

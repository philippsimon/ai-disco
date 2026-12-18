import { mount } from '@vue/test-utils'
import FixtureTypeEditor from './FixtureTypeEditor.vue'
import type { Profile } from '../../shared/types'

const laser: Profile = {
  name: 'Laser',
  channels: [{ type: 'pattern', description: 'Figure', default: 0, ranges: [{ from: 0, to: 15, name: 'Circle', description: '' }] }],
}

describe('FixtureTypeEditor', () => {
  it('adds a named figure range and saves the type', async () => {
    const w = mount(FixtureTypeEditor, { props: { profile: laser, usedBy: 2 } })
    expect(w.text()).toContain('Used by 2 fixtures')
    await w.findAll('button').find((b) => b.text() === 'Add range')!.trigger('click')
    const inputs = w.findAll('tbody tr')[1]!.findAll('input')
    expect((inputs[0]!.element as HTMLInputElement).value).toBe('16')
    await inputs[2]!.setValue('Tunnel')
    await inputs[3]!.setValue('Concentric circles, for choruses')
    await w.get('form').trigger('submit')
    const saved = w.emitted('save')![0]![0] as Profile
    expect(saved.channels[0]!.ranges![1]).toEqual({ from: 16, to: 31, name: 'Tunnel', description: 'Concentric circles, for choruses' })
    // The original stays untouched until the DJ saves.
    expect(laser.channels[0]!.ranges).toHaveLength(1)
  })

  it('does not save overlapping ranges', async () => {
    const w = mount(FixtureTypeEditor, { props: { profile: laser, usedBy: 0 } })
    await w.findAll('button').find((b) => b.text() === 'Add range')!.trigger('click')
    await w.findAll('tbody tr')[1]!.findAll('input')[0]!.setValue(10)
    expect(w.find('[role="alert"]').exists()).toBe(true)
    await w.get('form').trigger('submit')
    expect(w.emitted('save')).toBeUndefined()
  })
})

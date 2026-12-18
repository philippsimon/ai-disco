import { mount } from '@vue/test-utils'
import { reactive } from 'vue'
import GroupsEditor from './GroupsEditor.vue'
import type { LightConfig } from '../../shared/types'

const config = (): LightConfig =>
  reactive({
    output: { kind: 'off' },
    show: { master: 1, strobeAllowed: false, presets: [], activePreset: null, aiPlans: true },
    profiles: [],
    groups: [],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch: [
      { name: 'Head 1', profile: { name: 'Head', channels: [{ type: 'pan' }] }, universe: 0, address: 1 },
      { name: 'Head 2', profile: { name: 'Head', channels: [{ type: 'pan' }] }, universe: 0, address: 2 },
    ],
  })

describe('GroupsEditor', () => {
  it('adds a group, sets its motion and colours, and lists its lamps', async () => {
    const c = config()
    const w = mount(GroupsEditor, { props: { config: c } })
    await w.findAll('button').find((b) => b.text() === 'Add group')!.trigger('click')
    expect(c.groups).toEqual([{ name: 'Group 1', motion: 'together', colours: 'song' }])
    expect(w.text()).toContain('No lamps yet')
    c.patch.forEach((f) => (f.group = 'Group 1'))
    await w.vm.$nextTick()
    expect(w.text()).toContain('Head 1, Head 2')
    const [motion, colours] = w.findAll('select')
    await motion!.setValue('opposite')
    await colours!.setValue('cool')
    expect(c.groups[0]).toMatchObject({ motion: 'opposite', colours: 'cool' })
    expect(w.emitted('save')!.length).toBe(3)
  })

  it('renames a group with its lamps and refuses empty names', async () => {
    const c = config()
    c.groups.push({ name: 'Left', motion: 'together', colours: 'warm' })
    c.patch[0]!.group = 'Left'
    const w = mount(GroupsEditor, { props: { config: c } })
    const name = w.get('input')
    await name.setValue('Front')
    expect(c.patch[0]!.group).toBe('Front')
    await w.get('input').setValue(' ')
    expect(c.groups[0]!.name).toBe('Front')
    await w.get('button[aria-label="Remove group Front"]').trigger('click')
    expect(c.groups).toEqual([])
    expect(c.patch[0]!.group).toBe('')
  })
})

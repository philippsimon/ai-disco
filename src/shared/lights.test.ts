import { addFixtures, addGroup, feelOf, groupFeel, groupMembers, setGroupFeel, addPreset, linkTargets, MAX_PRESETS, presetHex, removePreset, setPausePreset, setPresetHex, aim, figureShape, FIGURE_SHAPES, hexToHue, hueToHex, lookColor, movesHead, nextAddress, nextRange, rangeProblems, removeGroup, renameGroup, saveProfile } from './lights'
import type { LightConfig, Profile } from './types'

const rgb: Profile = { name: 'RGB par (3 ch)', channels: [{ type: 'red' }, { type: 'green' }, { type: 'blue' }] }

describe('lights helpers', () => {
  it('packs fixtures one after another', () => {
    const patch = addFixtures([], rgb, 3)
    expect(patch.map((f) => f.address)).toEqual([1, 4, 7])
    expect(patch[2]!.name).toBe('RGB par 3')
    expect(nextAddress(patch, 0)).toBe(10)
    expect(nextAddress(patch, 1)).toBe(1)
  })

  it('previews colour with the dimmer', () => {
    expect(lookColor({ dimmer: 1, r: 1, g: 0, b: 0, w: 0, uv: 0, strobe: 0, pan: 0, tilt: 0 })).toBe('rgb(255, 0, 0)')
    expect(lookColor({ dimmer: 0, r: 1, g: 1, b: 1, w: 1, uv: 0, strobe: 0, pan: 0, tilt: 0 })).toBe('rgb(0, 0, 0)')
  })

  it('saves a fixture type and updates every fixture of that type', () => {
    const config: LightConfig = {
      output: { kind: 'off' },
      show: { master: 1, strobeAllowed: false, presets: [], activePreset: null, aiPlans: true },
      profiles: [],
      groups: [],
      lyrics: { enabled: false, cues: [] },
      palette: { fromVideo: true, fromLyrics: false },
      patch: addFixtures([], rgb, 2),
    }
    const laser: Profile = {
      name: 'My laser',
      description: 'Two lasers left and right',
      channels: [{ type: 'pattern', description: 'Figure', default: 0, ranges: [{ from: 0, to: 15, name: 'Circle', description: 'calm' }] }],
    }
    const renamed = saveProfile(config, rgb.name, { ...rgb, name: 'RGB wash' })
    expect(renamed.patch.every((f) => f.profile.name === 'RGB wash')).toBe(true)
    expect(config.patch[0]!.profile.name).toBe(rgb.name)
    const both = saveProfile(renamed, '', laser)
    expect(both.profiles.map((p) => p.name)).toEqual(['My laser', 'RGB wash'])
    // Saved copies do not share objects with the editor.
    laser.channels[0]!.ranges![0]!.name = 'changed'
    expect(both.profiles[0]!.channels[0]!.ranges![0]!.name).toBe('Circle')
  })

  it('checks and continues value ranges', () => {
    const r = (from: number, to: number) => ({ from, to, name: '', description: '' })
    expect(rangeProblems([r(0, 15), r(16, 31)])).toEqual([])
    expect(rangeProblems([r(0, 15), r(10, 31), r(40, 300), r(50, 45)])).toEqual([0, 1, 2, 3])
    expect(nextRange([r(0, 15), r(16, 31)])).toMatchObject({ from: 32, to: 47 })
    expect(nextRange([])).toMatchObject({ from: 0, to: 15 })
    expect(nextRange([r(0, 250)])).toMatchObject({ from: 251, to: 255 })
  })

  it('draws figures from their names in any language', () => {
    expect(figureShape('Tunnel')).toBe('tunnel')
    expect(figureShape('Kreis')).toBe('circle')
    expect(figureShape('Welle')).toBe('wave')
    expect(figureShape('#3', 'a star that sparkles')).toBe('star')
    const unknown = figureShape('Figure 17')
    expect(FIGURE_SHAPES).toContain(unknown)
    expect(figureShape('Figure 17')).toBe(unknown)
  })
})

describe('moving heads', () => {
  it('knows which fixtures can point', () => {
    const head: Profile = { name: 'Head', channels: [{ type: 'pan' }, { type: 'tilt' }, { type: 'dimmer' }] }
    expect(movesHead(addFixtures([], head, 1)[0]!)).toBe(true)
    expect(movesHead(addFixtures([], rgb, 1)[0]!)).toBe(false)
  })

  it('turns pan and tilt into a direction', () => {
    expect(aim({ pan: 0.5, tilt: 0.5 })).toEqual({ x: 0, y: 0.5 })
    expect(aim({ pan: 0, tilt: 1 })).toEqual({ x: -1, y: 1 })
    expect(aim({ pan: 1.4, tilt: -2 })).toEqual({ x: 1, y: 0 })
    expect(aim(undefined)).toEqual({ x: 0, y: 0.5 })
  })
})

describe('fixture groups', () => {
  const make = (): LightConfig => ({
    output: { kind: 'off' },
    show: { master: 1, strobeAllowed: false, presets: [], activePreset: null, aiPlans: true },
    profiles: [],
    groups: [],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch: addFixtures([], rgb, 3),
  })

  it('adds contrasting groups with free names', () => {
    const c = make()
    const name = (n: number) => `Group ${n}`
    expect(addGroup(c, name)).toEqual({ name: 'Group 1', motion: 'auto', colours: 'song' })
    expect(addGroup(c, name).colours).toBe('cool')
    c.groups[0]!.name = 'Group 3'
    expect(addGroup(c, name).name).toBe('Group 4')
  })

  it('renames and removes groups with their fixtures', () => {
    const c = make()
    addGroup(c, () => 'Left')
    c.patch[0]!.group = 'Left'
    c.patch[2]!.group = 'Left'
    expect(renameGroup(c, 'Left', '  ')).toBe(false)
    expect(renameGroup(c, 'Left', 'Front')).toBe(true)
    expect(c.patch.map((f) => f.group ?? '')).toEqual(['Front', '', 'Front'])
    addGroup(c, () => 'Right')
    c.groups[1]!.linkedTo = 'Front'
    renameGroup(c, 'Front', 'Left')
    expect(c.groups[1]!.linkedTo).toBe('Left')
    // A group cannot belong to a group that belongs to it.
    expect(linkTargets(c, 'Left').map((g) => g.name)).toEqual([])
    expect(linkTargets(c, 'Right').map((g) => g.name)).toEqual(['Left'])
    removeGroup(c, 'Left')
    expect(c.groups.map((g) => [g.name, g.linkedTo])).toEqual([['Right', '']])
    removeGroup(c, 'Right')
    expect(c.groups).toEqual([])
    expect(c.patch.map((f) => f.group ?? '')).toEqual(['', '', ''])
  })

  it('moves the feel of a whole group, Hue lamps included', () => {
    const c = make()
    c.hue = {
      bridge: '1.2.3.4',
      area: 'a',
      channels: [],
      lamps: [{ id: 'l1', name: 'Spot', kind: 'ambiance', mirek: [153, 454], entertainment: '', room: 'Living', group: 'Room' }],
    } as unknown as NonNullable<typeof c.hue>
    addGroup(c, () => 'Room')
    c.patch[0]!.group = 'Room'
    // In time (DMX) and a slow Hue lamp (wash) average out.
    expect(groupFeel(c, 'Room')).toBeCloseTo(0.4)
    expect(groupFeel(c, 'Nobody')).toBeUndefined()
    setGroupFeel(c, 'Room', 1)
    expect([feelOf(c, c.patch[0]!), feelOf(c, c.hue!.lamps![0]!), feelOf(c, c.patch[1]!)]).toEqual([1, 1, 0])
  })

  it('counts Hue lamps as group members and renames or clears their group', () => {
    const c = make()
    c.hue = {
      bridge: '1.2.3.4',
      area: 'a',
      channels: [{ id: 0, name: 'Spot', x: 0, y: 0, group: 'Room', lamp: 'l1' }],
      lamps: [{ id: 'l1', name: 'Spot', kind: 'ambiance', mirek: [153, 454], entertainment: false, room: 'Living', group: 'Room' }],
    } as unknown as NonNullable<typeof c.hue>
    addGroup(c, () => 'Room')
    c.patch[1]!.group = 'Room'
    expect(groupMembers(c, 'Room').map((m) => m.name)).toEqual([c.patch[1]!.name, 'Spot'])
    renameGroup(c, 'Room', 'Stage')
    expect([c.hue!.lamps![0]!.group, c.hue!.channels[0]!.group]).toEqual(['Stage', 'Stage'])
    removeGroup(c, 'Stage')
    expect([c.hue!.lamps![0]!.group, c.hue!.channels[0]!.group]).toEqual(['', ''])
  })
})

describe('light presets', () => {
  const make = (): LightConfig => ({
    output: { kind: 'off' },
    show: {
      master: 1,
      strobeAllowed: false,
      presets: [
        { name: 'Blackout', r: 0, g: 0, b: 0, w: 0, dimmer: 0, pan: 0.5, tilt: 0.5, pause: false },
        { name: 'White', r: 1, g: 1, b: 1, w: 1, dimmer: 1, pan: 0.5, tilt: 0.5, pause: false },
      ],
      activePreset: 1,
      aiPlans: true,
    },
    profiles: [],
    groups: [],
    lyrics: { enabled: false, cues: [] },
    palette: { fromVideo: true, fromLyrics: false },
    patch: [],
  })

  it('keeps at most four presets', () => {
    const c = make()
    expect(addPreset(c, 'Speech')?.name).toBe('Speech')
    expect(addPreset(c, 'Bar')).not.toBeNull()
    expect(addPreset(c, 'Too many')).toBeNull()
    expect(c.show.presets).toHaveLength(MAX_PRESETS)
  })

  it('keeps the picked preset when another one is removed', () => {
    const c = make()
    removePreset(c, 0)
    expect(c.show.activePreset).toBe(0)
    expect(c.show.presets[0]!.name).toBe('White')
    removePreset(c, 0)
    expect(c.show.activePreset).toBeNull()
  })

  it('marks only one preset for music pauses', () => {
    const c = make()
    setPausePreset(c, 0, true)
    setPausePreset(c, 1, true)
    expect(c.show.presets.map((p) => p.pause)).toEqual([false, true])
    setPausePreset(c, 1, false)
    expect(c.show.presets.some((p) => p.pause)).toBe(false)
  })

  it('converts colours', () => {
    const p = make().show.presets[0]!
    setPresetHex(p, '#ff8000')
    expect(presetHex(p)).toBe('#ff8000')
    setPresetHex(p, 'nonsense')
    expect(presetHex(p)).toBe('#ff8000')
  })
})

describe('hue colours', () => {
  it('converts both ways', () => {
    expect(hueToHex(0)).toBe('#ff0000')
    expect(hueToHex(1 / 3)).toBe('#00ff00')
    expect(hexToHue('#0000ff')).toBeCloseTo(2 / 3)
    expect(hexToHue(hueToHex(0.93))).toBeCloseTo(0.93, 2)
    expect(hexToHue('#808080')).toBe(0)
  })
})

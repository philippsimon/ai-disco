import type { FixtureGroup, FogSettings, GroupColours, HueLamp, LightConfig, LightPreset, Look, PatchedFixture, Profile, ValueRange } from './types'

/** CSS colour of a fixture look for the preview. */
export function lookColor(l: Look): string {
  const k = l.dimmer
  const c = (v: number) => Math.round(Math.min(1, (v + l.w * 0.8) * k) * 255)
  return `rgb(${c(l.r)}, ${c(l.g)}, ${c(l.b)})`
}

/** First free start address in a universe after the existing fixtures. */
export function nextAddress(patch: PatchedFixture[], universe: number): number {
  return patch
    .filter((f) => f.universe === universe)
    .reduce((max, f) => Math.max(max, f.address + f.profile.channels.length), 1)
}

/** Adds `count` fixtures of a profile, numbered and packed after the others. */
export function addFixtures(patch: PatchedFixture[], profile: Profile, count: number, universe = 0): PatchedFixture[] {
  const out = [...patch]
  for (let i = 0; i < count; i++) {
    out.push({
      name: `${profile.name.split(' (')[0]} ${out.length + 1}`,
      profile,
      universe,
      address: nextAddress(out, universe),
    })
  }
  return out
}

/** A deep copy, so edits in a form do not touch the saved fixture type. */
export const cloneProfile = (p: Profile): Profile => JSON.parse(JSON.stringify(p)) as Profile

/** An empty fixture type to start from. */
export function newProfile(name: string): Profile {
  return { name, description: '', channels: [{ type: 'dimmer', description: '', default: 0, ranges: [] }] }
}

/**
 * Saves a fixture type: replaces the own type called `oldName` (or adds it)
 * and updates every patched fixture of that type.
 */
export function saveProfile(config: LightConfig, oldName: string, profile: Profile): LightConfig {
  const own = config.profiles.filter((p) => p.name !== oldName && p.name !== profile.name)
  return {
    ...config,
    profiles: [...own, cloneProfile(profile)].sort((a, b) => a.name.localeCompare(b.name)),
    patch: config.patch.map((f) => (f.profile.name === oldName ? { ...f, profile: cloneProfile(profile) } : f)),
  }
}

/** Problems of a channel's ranges: out of 0..255, from > to, or overlapping. */
export function rangeProblems(ranges: ValueRange[]): number[] {
  const bad = new Set<number>()
  ranges.forEach((r, i) => {
    const ok = (v: number) => Number.isInteger(v) && v >= 0 && v <= 255
    if (!ok(r.from) || !ok(r.to) || r.from > r.to) bad.add(i)
    ranges.forEach((o, j) => {
      if (j !== i && r.from <= o.to && o.from <= r.to) bad.add(i)
    })
  })
  return [...bad].sort((a, b) => a - b)
}

/** The next free range after the last one, 16 values wide. */
export function nextRange(ranges: ValueRange[]): ValueRange {
  const from = Math.min(255, ranges.reduce((m, r) => Math.max(m, r.to + 1), 0))
  return { from, to: Math.min(255, from + 15), name: '', description: '' }
}

/** Shapes the stage preview can draw for a laser or effect figure. */
export const FIGURE_SHAPES = ['circle', 'tunnel', 'wave', 'star', 'lines', 'spiral', 'triangle', 'square', 'dots'] as const
export type FigureShape = (typeof FIGURE_SHAPES)[number]

const SHAPE_WORDS: [FigureShape, RegExp][] = [
  ['tunnel', /tunnel|tunel|concentric|konzentr|كهف|نفق/i],
  ['spiral', /spiral|espiral|حلزون/i],
  ['wave', /wave|welle|onda|vague|sine|sinus|موج/i],
  ['star', /star|stern|estrel|étoile|etoile|stella|نجم/i],
  ['triangle', /triang|dreieck|مثلث/i],
  ['square', /square|quadrat|viereck|carré|cuadrad|quadrad|مربع/i],
  ['lines', /line|linie|línea|ligne|beam|strahl|fan|fächer|scan|خط/i],
  ['dots', /dot|punkt|point|punto|ponto|nuage|cloud|wolke|نقط/i],
  ['circle', /circle|kreis|círculo|cercle|cerchio|ring|دائر/i],
]

/** Picks a preview shape from a figure's name and description; unknown
 * figures get a stable shape from their name. */
export function figureShape(name: string, description = ''): FigureShape {
  const text = `${name} ${description}`
  for (const [shape, re] of SHAPE_WORDS) if (re.test(text)) return shape
  let h = 0
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) >>> 0
  return FIGURE_SHAPES[h % FIGURE_SHAPES.length]!
}

/** True for fixtures that draw figures (they have a pattern channel). */
export const drawsFigures = (f: PatchedFixture) => f.profile.channels.some((c) => c.type === 'pattern')

/** Whether a fixture can point somewhere (a moving head or scanner). */
export const movesHead = (f: PatchedFixture) => f.profile.channels.some((c) => c.type === 'pan' || c.type === 'tilt')

/**
 * Where a moving head points, seen from the dance floor: `x` from -1 (fully
 * left) to 1 (fully right) from pan, `y` from 0 (down to the floor) to 1 (up)
 * from tilt. Missing values count as centred.
 */
export function aim(look: Pick<Look, 'pan' | 'tilt'> | undefined): { x: number; y: number } {
  const clamp = (v: number) => Math.min(1, Math.max(0, Number.isFinite(v) ? v : 0.5))
  return { x: (clamp(look?.pan ?? 0.5) - 0.5) * 2, y: clamp(look?.tilt ?? 0.5) }
}

/** Fully saturated colour of a hue 0..1 as #rrggbb. */
export function hueToHex(hue: number): string {
  const h = (((hue % 1) + 1) % 1) * 6
  const x = 1 - Math.abs((h % 2) - 1)
  const [r, g, b] =
    h < 1 ? [1, x, 0] : h < 2 ? [x, 1, 0] : h < 3 ? [0, 1, x] : h < 4 ? [0, x, 1] : h < 5 ? [x, 0, 1] : [1, 0, x]
  const hex = (v: number) => Math.round(v * 255).toString(16).padStart(2, '0')
  return `#${hex(r)}${hex(g)}${hex(b)}`
}

/** Hue 0..1 of a #rrggbb colour (grey gives 0). */
export function hexToHue(hex: string): number {
  const n = parseInt(hex.slice(1), 16)
  const [r, g, b] = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => v / 255) as [number, number, number]
  const max = Math.max(r, g, b)
  const d = max - Math.min(r, g, b)
  if (d === 0) return 0
  const h = max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4
  return h / 6
}

/**
 * Adds a group named like `base` (numbered if taken). New groups contrast
 * with the ones before: the second one gets cool colours, the third warm ...
 */
export function addGroup(config: LightConfig, base: (n: number) => string): FixtureGroup {
  let n = config.groups.length + 1
  while (config.groups.some((g) => g.name === base(n))) n++
  const cycle: GroupColours[] = ['song', 'cool', 'warm', 'contrast', 'neighbour']
  const group: FixtureGroup = { name: base(n), motion: 'auto', colours: cycle[config.groups.length % cycle.length]! }
  config.groups.push(group)
  return group
}

/** Renames a group and moves its fixtures along. False if the name is empty or taken. */
export function renameGroup(config: LightConfig, oldName: string, name: string): boolean {
  const clean = name.trim()
  if (!clean || config.groups.some((g) => g.name === clean && g.name !== oldName)) return false
  const g = config.groups.find((x) => x.name === oldName)
  if (!g) return false
  g.name = clean
  for (const f of groupables(config)) if (f.group === oldName) f.group = clean
  for (const o of config.groups) if (o.linkedTo === oldName) o.linkedTo = clean
  return true
}

/** Removes a group; its fixtures play on their own again. */
export function removeGroup(config: LightConfig, name: string) {
  config.groups = config.groups.filter((g) => g.name !== name)
  for (const f of groupables(config)) if (f.group === name) f.group = ''
  for (const o of config.groups) if (o.linkedTo === name) o.linkedTo = ''
}

/** Groups `name` may belong to: every other group that does not already belong to it. */
export function linkTargets(config: LightConfig, name: string): FixtureGroup[] {
  const belongsTo = (g: FixtureGroup, seen: string[] = []): boolean =>
    !!g.linkedTo &&
    !seen.includes(g.name) &&
    (g.linkedTo === name || belongsTo(config.groups.find((x) => x.name === g.linkedTo) ?? ({} as FixtureGroup), [...seen, g.name]))
  return config.groups.filter((g) => g.name !== name && !belongsTo(g))
}

/** Default feel (0 in time .. 1 ambience) as the engine uses it (lights/feel.rs). */
export const FEEL = { dmx: 0, hue: 0.5, hueSharp: 0.15, hueSlow: 0.8 }

const isLamp = (x: PatchedFixture | HueLamp): x is HueLamp => !('profile' in x)

/** How a DMX fixture or Hue lamp follows the music: 0 in time .. 1 ambience. */
export function feelOf(config: LightConfig, x: PatchedFixture | HueLamp): number {
  if (x.feel !== undefined) return x.feel
  if (!isLamp(x)) return FEEL.dmx
  const streams = (config.hue?.channels ?? []).some((c) => c.lamp === x.id)
  if (!streams) return FEEL.hueSlow
  return config.hue?.sharp ? FEEL.hueSharp : FEEL.hue
}

/** Word for a feel: like a spot, soft, or like a wash. */
export const feelKind = (f: number): 'spot' | 'soft' | 'wash' => (f < 0.25 ? 'spot' : f > 0.75 ? 'wash' : 'soft')

/** Average feel of a group's devices; undefined without members. */
export function groupFeel(config: LightConfig, name: string): number | undefined {
  const m = groupDevices(config, name)
  if (!m.length) return undefined
  return m.reduce((sum, x) => sum + feelOf(config, x), 0) / m.length
}

/** Sets the feel of every device in a group. */
export function setGroupFeel(config: LightConfig, name: string, feel: number) {
  for (const x of groupDevices(config, name)) x.feel = feel
}

function groupDevices(config: LightConfig, name: string): (PatchedFixture | HueLamp)[] {
  return [...config.patch.filter((f) => f.group === name), ...(config.hue?.lamps ?? []).filter((l) => l.group === name)]
}

/** Everything that can join a group: DMX fixtures, picked Hue lamps and their streaming channels. */
function groupables(config: LightConfig): { group?: string }[] {
  return [...config.patch, ...(config.hue?.lamps ?? []), ...(config.hue?.channels ?? [])]
}

/** Devices in group `name`: DMX fixtures and Hue lamps (by name). */
export const groupMembers = (config: LightConfig, name: string): { name: string }[] => [
  ...config.patch.filter((f) => f.group === name),
  ...(config.hue?.lamps ?? []).filter((l) => l.group === name),
]

/** Most presets the DJ can keep (as in the engine). */
export const MAX_PRESETS = 4

/** #rrggbb of a preset's colour. */
export function presetHex(p: Pick<LightPreset, 'r' | 'g' | 'b'>): string {
  const hex = (v: number) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, '0')
  return `#${hex(p.r)}${hex(p.g)}${hex(p.b)}`
}

/** Sets a preset's colour from #rrggbb. */
export function setPresetHex(p: LightPreset, hex: string) {
  const m = /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(hex)
  if (!m) return
  ;[p.r, p.g, p.b] = [m[1]!, m[2]!, m[3]!].map((x) => parseInt(x, 16) / 255) as [number, number, number]
}

/** Adds a preset (unless there are four already) and returns it. */
export function addPreset(config: LightConfig, name: string): LightPreset | null {
  const list = config.show.presets
  if (list.length >= MAX_PRESETS) return null
  const p: LightPreset = { name, r: 1, g: 0.6, b: 0.2, w: 0, dimmer: 0.6, pan: 0.5, tilt: 0.5, pause: false }
  list.push(p)
  return p
}

/** Removes a preset and keeps the picked one pointing at the same preset. */
export function removePreset(config: LightConfig, index: number) {
  const s = config.show
  s.presets.splice(index, 1)
  if (s.activePreset === index) s.activePreset = null
  else if (s.activePreset !== null && s.activePreset > index) s.activePreset--
}

/** Marks one preset for music pauses (or none when `on` is false). */
export function setPausePreset(config: LightConfig, index: number, on: boolean) {
  config.show.presets.forEach((p, i) => (p.pause = on && i === index))
}

/** Look of a preset for previews. */
export const presetLook = (p: LightPreset): Look => ({ dimmer: p.dimmer, r: p.r, g: p.g, b: p.b, w: p.w, uv: 0, strobe: 0, pan: p.pan, tilt: p.tilt })

/** Target names of the rig (crates/engine/src/lights/targets.rs `names`). */
export function targetNames(patch: PatchedFixture[]): string[] {
  const out: string[] = []
  for (const p of patch.flatMap((f) => f.positions ?? [])) {
    const n = p.target.trim()
    if (n && !out.some((o) => o.toLowerCase() === n.toLowerCase())) out.push(n)
  }
  return out
}

/** A head's stored position for a target. */
export const positionOf = (f: PatchedFixture, target: string) =>
  f.positions?.find((p) => p.target.trim().toLowerCase() === target.trim().toLowerCase())

/** Stores (or replaces) where a head points for a target. */
export function calibrate(f: PatchedFixture, target: string, pan: number, tilt: number) {
  const clamp = (v: number) => Math.min(1, Math.max(0, v))
  const pos = { target: target.trim(), pan: clamp(pan), tilt: clamp(tilt) }
  f.positions = [...(f.positions ?? []).filter((p) => p.target.trim().toLowerCase() !== pos.target.toLowerCase()), pos]
}

/** Forgets a target on every head. */
export function removeTarget(patch: PatchedFixture[], target: string) {
  for (const f of patch) f.positions = f.positions?.filter((p) => p.target.trim().toLowerCase() !== target.trim().toLowerCase())
}
/** Fog settings of a new rig (crates/engine/src/lights/fog.rs). */
export const defaultFog = (): FogSettings => ({ off: false, room: 'medium', ventilated: false, maxDuty: 0.3 })

/** Whether the rig has a fog or haze machine (a fixture with a fog channel). */
export const hasFogMachine = (patch: PatchedFixture[]) => patch.some((f) => f.profile.channels.some((c) => c.type === 'fog'))

/** Number of pixels of an LED bar, strip or matrix; 0 for other fixtures. */
export const pixelCount = (f: PatchedFixture) => Math.max(0, ...f.profile.channels.map((c) => c.cell ?? 0))

/** Colours that hint at each style of the look library (style list swatches). */
export const LOOK_SWATCH: Record<string, string[]> = {
  'ballyhoo': ['#c86bff', '#3fd0ff'],
  'fan': ['#ff4f9a', '#ffb347'],
  'crossing-beams': ['#3fd0ff', '#ffffff'],
  'circles': ['#7c4dff', '#ff4fd8'],
  'floor-sweep': ['#33e1a0', '#3fd0ff'],
  'ceiling-bounce': ['#5a7dff', '#c8d4ff'],
  'drop-beams': ['#ffffff', '#ff3d7f', '#3fd0ff'],
  'ballad-drift': ['#ff9f6b', '#7a3dff'],
  'build-up': ['#222222', '#ffffff'],
  'colour-chase': ['#ff4f4f', '#4fb8ff', '#ffd34f'],
  'rainbow-wave': ['#ff4f4f', '#ffd34f', '#4fff7a', '#4fb8ff', '#c84fff'],
  'two-colour': ['#ff3d7f', '#3d8bff'],
  'cool-uv': ['#3fa9ff', '#7c3dff'],
  'sunset': ['#ff7a3d', '#ff3d7f', '#7c3dff'],
  'white-hit': ['#ffffff', '#9a9a9a'],
  'blackout-drop': ['#000000', '#ffffff'],
  'outro-fade': ['#7c4dff', '#000000'],
  'reception': ['#ffd9a8', '#c86bff'],
  'first-dance': ['#ffc2d6', '#ffe9c2'],
  'entrance': ['#ffffff', '#ffd34f'],
  'party-peak': ['#ff3d7f', '#ffd34f', '#3fd0ff'],
  'last-song': ['#ffb36b', '#ff6b9a'],
  'speech': ['#ffb347', '#fff3e0'],
}

/** CSS gradient for a style's swatch. */
export function lookSwatch(id: string): string {
  const c = LOOK_SWATCH[id] ?? ['#c86bff', '#3fd0ff']
  return `linear-gradient(90deg, ${c.join(', ')})`
}

// What the deck area shows (#242): each part can be hidden with one click
// (a DJ with a hardware mixer in front of them hides the on-screen one),
// and the space bar makes the live waveforms small or large again.
import { ref, watch } from 'vue'
import { t } from '../shared/i18n'

export interface DeckView {
  /** Live waveforms of both decks on top. */
  waves: boolean
  /** Small live waveforms (space bar). */
  small: boolean
  /** Song overview with parts and hot cues under each deck. */
  overview: boolean
  /** Channel strips: gain, EQ, filter, fader, headphone button. */
  channels: boolean
  /** Hot cue pads (and stems, when they come, #244). */
  cues: boolean
}

export const VIEW_KEY = 'ai-disco.deckView'
export const DEFAULT_VIEW: DeckView = { waves: true, small: false, overview: true, channels: true, cues: true }

export function loadView(raw: string | null): DeckView {
  try {
    const v = JSON.parse(raw ?? '{}') as Partial<DeckView>
    const out = { ...DEFAULT_VIEW }
    for (const k of Object.keys(DEFAULT_VIEW) as (keyof DeckView)[]) if (typeof v[k] === 'boolean') out[k] = v[k]
    return out
  } catch {
    return { ...DEFAULT_VIEW }
  }
}

export const deckView = ref<DeckView>(loadView(typeof localStorage === 'undefined' ? null : localStorage.getItem(VIEW_KEY)))
watch(deckView, (v) => localStorage.setItem(VIEW_KEY, JSON.stringify(v)), { deep: true })

/** Space bar toggles small live waves, unless the DJ types or works a control. */
export function isSpaceToggle(e: Pick<KeyboardEvent, 'key' | 'code' | 'repeat' | 'ctrlKey' | 'metaKey' | 'altKey' | 'target'>): boolean {
  if (e.code !== 'Space' && e.key !== ' ') return false
  if (e.repeat || e.ctrlKey || e.metaKey || e.altKey) return false
  const el = e.target as HTMLElement | null
  if (!el || typeof el.closest !== 'function') return true
  return !el.closest('input, textarea, select, button, [contenteditable="true"], [role="slider"]')
}

/** Lit LEDs of a meter: `level` is linear (1 = full scale); −36 dB … 0 dB over `steps` LEDs. */
export function meterLeds(level: number, steps: number): number {
  if (!(level > 0)) return 0
  const db = 20 * Math.log10(level)
  const share = (db + 36) / 36
  return Math.max(0, Math.min(steps, Math.ceil(share * steps)))
}

/** Signed dB text like "+3,0 dB" for the locale. */
export function fmtDb(db: number, locale: string, digits = 1): string {
  const sign = db > 0.04 ? '+' : db < -0.04 ? '−' : ''
  return `${sign}${Math.abs(db).toLocaleString(locale, { minimumFractionDigits: digits, maximumFractionDigits: digits })} dB`
}

/** Filter knob text: "LP 60", "HP 20" (percent of the way) or "0". */
export function fmtFilter(f: number): string {
  if (Math.abs(f) < 0.03) return '0'
  return `${f < 0 ? 'LP' : 'HP'} ${Math.round(Math.abs(f) * 100)}`
}

/** Stem filter (#295): only the value, −100 % … +100 %. */
export function fmtStemFilter(f: number, lang: string): string {
  if (Math.abs(f) < 0.03) return '0'
  const n = new Intl.NumberFormat(lang, { maximumFractionDigits: 0 }).format(Math.round(Math.abs(f) * 100))
  return `${f < 0 ? '−' : '+'}${n}\u00a0%`
}

/** How loud each stem plays (vocals, melody, bass, drums), 0..1: muted
 * stems 0, and the stem filter turns vocals (left) or instruments (right)
 * down (#295). Same rule as the engine's mixer. */
export function stemLevels(on: readonly boolean[], strip: { filter: number; stem?: boolean } | undefined): number[] {
  const f = strip?.stem ? Math.max(-1, Math.min(1, strip.filter)) : 0
  const vocals = 1 + Math.min(f, 0)
  const inst = 1 - Math.max(f, 0)
  return [vocals, inst, inst, inst].map((g, i) => (on[i] ? g : 0))
}

/** EQ knob range (dB): left removes the band, right boosts. */
export const EQ_MIN_DB = -26
export const EQ_MAX_DB = 6
/** EQ text: "kill" at the left end, else a signed number. */
export function fmtEq(db: number, locale: string): string {
  if (db <= -25.5) return '−∞'
  return fmtDb(db, locale, 0).replace(' dB', '')
}

/** Knob position 0..1 of a value with its centre (0 dB / off) at the top. */
export function knobPos(value: number, min: number, max: number): number {
  if (value >= 0) return 0.5 + (max > 0 ? (value / max) * 0.5 : 0)
  return 0.5 - (min < 0 ? (value / min) * 0.5 : 0)
}

/** Value of a knob position 0..1 (inverse of [`knobPos`]). */
export function knobValue(pos: number, min: number, max: number): number {
  const p = Math.min(1, Math.max(0, pos))
  return p >= 0.5 ? ((p - 0.5) / 0.5) * max : ((0.5 - p) / 0.5) * min
}


/** The deck's CUE (back to the start point) is hidden for now (Philipp 2026-12-20). */
export const SHOW_CUE_POINT = false

/** Text for an error code of a deck or mixer command. */
export function deckError(e: unknown): string {
  const code = String(e)
  switch (code) {
    case 'youtube':
      return t('desktop.decks.errors.youtube')
    case 'noPartner':
      return t('desktop.decks.errors.noPartner')
    case 'noBeats':
      return t('desktop.decks.errors.noBeats')
    case 'tooFar':
      return t('desktop.decks.errors.tooFar')
    case 'nothingPlays':
      return t('desktop.decks.errors.nothingPlays')
    case 'notRunning':
      return t('desktop.decks.errors.notRunning')
    case 'noDevice':
      return t('desktop.decks.errors.noDevice')
    case 'onAir':
      return t('desktop.decks.errors.onAir')
    case 'noHotCue':
      return t('desktop.decks.errors.noHotCue')
    case 'youtubeJump':
      return t('desktop.decks.errors.youtubeJump')
    case 'fading':
      return t('desktop.decks.errors.fading')
    case 'noNext':
      return t('desktop.decks.errors.noNext')
    case 'noStems':
      return t('desktop.decks.errors.noStems')
    case 'youtubeStems':
      return t('desktop.decks.errors.youtubeStems')
    default:
      return t('desktop.decks.errors.generic', { error: code })
  }
}

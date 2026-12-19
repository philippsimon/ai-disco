import type { Crop, LyricsDisplay, Screen } from './types'
import { t } from './i18n'

/** Lyrics settings of a new screen. */
export const defaultLyrics = (): LyricsDisplay => ({ style: 'classic', highlight: 'glow', overlay: false })

/** URL of a screen page served by the engine at `base` (ends with /). */
export function screenUrl(base: string, screen: Screen, key: string): string {
  return `${base}video.html?screen=${encodeURIComponent(screen.id)}&key=${encodeURIComponent(key)}`
}

/** URL of the page that previews all screens, scaled, in one window. */
export function previewUrl(base: string, key: string): string {
  return `${base}video.html?preview&key=${encodeURIComponent(key)}`
}

/** Column `i` of `n` equal columns of the canvas. */
export function column(i: number, n: number): Crop {
  return { x: i / n, y: 0, w: 1 / n, h: 1 }
}

/** Next free numeric screen id. */
export function nextScreenId(screens: Screen[]): string {
  const used = new Set(screens.map((s) => s.id))
  let i = 1
  while (used.has(String(i))) i++
  return String(i)
}

/** Replaces the screens by a horizontal video wall of `n` screens. */
export function videoWall(n: number): Screen[] {
  return Array.from({ length: n }, (_, i) => ({
    id: String(i + 1),
    name: t('desktop.video.wallName', { k: i + 1, n }),
    crop: column(i, n),
    content: 'videoOrVisuals' as const,
    lyrics: defaultLyrics(),
  }))
}

/** Short description of a crop for the UI. */
export function cropLabel(c: Crop): string {
  if (c.x === 0 && c.y === 0 && c.w === 1 && c.h === 1) return t('desktop.video.fullPicture')
  const n = Math.round(1 / c.w)
  if (c.y === 0 && c.h === 1 && Math.abs(c.w * n - 1) < 1e-6) return t('desktop.video.partLabel', { k: Math.round(c.x * n) + 1, n })
  const p = (v: number) => `${Math.round(v * 100)}%`
  return `x ${p(c.x)}, y ${p(c.y)}, ${p(c.w)} × ${p(c.h)}`
}

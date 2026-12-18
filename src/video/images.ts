// Placement of event images (logos, photos) on the shared screen canvas.
// Percentages refer to the whole canvas, so an image spans a video wall
// like the generated visuals do.
import type { ImageCue } from '../shared/types'

/** Cues from this scale on are shown big in the centre. */
export const BIG_FROM = 0.6

export interface Placement {
  big: boolean
  style: Record<string, string>
}

/** Where and how big an image cue is drawn; `pulse` (0..1) follows the beat. */
export function placeImage(cue: ImageCue, pulse: number): Placement {
  const big = cue.scale >= BIG_FROM
  const k = 1 + (big ? 0.04 : 0.02) * pulse
  const size = big ? cue.scale * 100 : cue.scale * 45
  const style: Record<string, string> = {
    height: `${+size.toFixed(2)}%`,
    maxWidth: big ? '90%' : '35%',
    transform: `${big ? 'translate(-50%, -50%) ' : ''}scale(${k.toFixed(3)})`,
  }
  if (big) Object.assign(style, { left: '50%', top: '50%' })
  else Object.assign(style, { insetInlineEnd: '3%', insetBlockEnd: '4%' })
  return { big, style }
}

export const imageUrl = (id: string, key: string) =>
  `/media/image/${encodeURIComponent(id)}?key=${encodeURIComponent(key)}`

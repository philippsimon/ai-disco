// Live camera on screens (#116): when it shows and how its picture is laid
// out. Drawing happens in CameraLayer.vue.
import type { CameraSettings, SectionKind } from '../shared/types'

/** Whether the camera picture is visible in this song section. */
export function cameraVisible(c: CameraSettings, section: SectionKind | null): boolean {
  return c.enabled && (c.mode !== 'chorus' || section === 'chorus')
}

/** Source rectangle that fills `dw`×`dh` without distortion (CSS `cover`). */
export function coverRect(sw: number, sh: number, dw: number, dh: number) {
  if (!sw || !sh || !dw || !dh) return { x: 0, y: 0, w: sw, h: sh }
  const scale = Math.max(dw / sw, dh / sh)
  const w = dw / scale
  const h = dh / scale
  return { x: (sw - w) / 2, y: (sh - h) / 2, w, h }
}

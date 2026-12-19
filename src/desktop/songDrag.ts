import { ref } from 'vue'

/**
 * Dragging a library song into the playlist (#190). The library panel owns
 * the pointer; drop targets (the playlist) register here and get told where
 * the song is, so the two panels need no shared parent state.
 */
export interface SongDropTarget {
  /** The pointer moved; returns true when it is over this target. */
  over(x: number, y: number): boolean
  /** The pointer left all targets or the drag ended. */
  leave(): void
  /** The song was let go at (x, y); returns true when this target took it. */
  drop(x: number, y: number, trackId: string): boolean
}

export interface SongDrag {
  trackId: string
  label: string
  x: number
  y: number
  /** True while the pointer is over a target that accepts the song. */
  overTarget: boolean
}

export const songDrag = ref<SongDrag | null>(null)
const targets = new Set<SongDropTarget>()

export function registerDropTarget(target: SongDropTarget): () => void {
  targets.add(target)
  return () => targets.delete(target)
}

export function dragOver(x: number, y: number): boolean {
  let hit = false
  for (const t of targets) {
    if (!hit && t.over(x, y)) hit = true
    else if (hit) t.leave()
  }
  return hit
}

export function dragEnd(x: number | null, y: number | null, trackId: string | null): boolean {
  let taken = false
  for (const t of targets) {
    if (!taken && x !== null && y !== null && trackId !== null && t.drop(x, y, trackId)) taken = true
    t.leave()
  }
  return taken
}

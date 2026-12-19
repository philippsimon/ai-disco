/** Formats seconds as m:ss (or h:mm:ss from one hour). */
export function formatTime(secs: number): string {
  const s = Math.max(0, Math.floor(secs))
  const h = Math.floor(s / 3600)
  const m = Math.floor((s % 3600) / 60)
  const ss = String(s % 60).padStart(2, '0')
  return h > 0 ? `${h}:${String(m).padStart(2, '0')}:${ss}` : `${m}:${ss}`
}

/** "Artist – Title", or just the title. */
export function trackLabel(t: { title: string; artist: string | null }): string {
  return t.artist ? `${t.artist} – ${t.title}` : t.title
}

/** Inserts an item at `index` (clamped) in a copy of the list, unless it is already there. */
export function insertItem<T>(list: readonly T[], item: T, index: number): T[] {
  if (list.includes(item)) return [...list]
  const copy = [...list]
  copy.splice(Math.max(0, Math.min(index, copy.length)), 0, item)
  return copy
}

/** Moves an item in a copy of the list. */
export function moveItem<T>(list: readonly T[], from: number, to: number): T[] {
  const copy = [...list]
  if (from < 0 || from >= copy.length || to < 0 || to >= copy.length) return copy
  const [item] = copy.splice(from, 1)
  copy.splice(to, 0, item as T)
  return copy
}

/** Music video extensions; keep in sync with VIDEO_EXTENSIONS in crates/engine/src/library.rs. */
const VIDEO_EXTENSIONS = ['mp4', 'm4v', 'mov', 'mkv', 'webm']

/** True when a library file is a music video (it plays its own picture). */
export function isVideoFile(path: string): boolean {
  return VIDEO_EXTENSIONS.includes(path.split('.').pop()?.toLowerCase() ?? '')
}

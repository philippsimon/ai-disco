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

/** Moves an item in a copy of the list. */
export function moveItem<T>(list: readonly T[], from: number, to: number): T[] {
  const copy = [...list]
  if (from < 0 || from >= copy.length || to < 0 || to >= copy.length) return copy
  const [item] = copy.splice(from, 1)
  copy.splice(to, 0, item as T)
  return copy
}

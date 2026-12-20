// Folder tree of the library tab (#291): the music folders from the
// settings as roots, their sub-folders below, YouTube as a source of its own.
import type { Track } from '../shared/types'

export interface FolderNode {
  /** Normalised path with '/' ('youtube:' for the YouTube source). */
  key: string
  name: string
  /** 0 = a music folder, 1 = its sub-folder, ... */
  depth: number
  /** Songs in this folder and all folders below it. */
  count: number
  kind: 'folder' | 'youtube'
}

export const YOUTUBE_KEY = 'youtube:'
const isYouTube = (t: Track) => t.path.startsWith('youtube:')
const norm = (p: string) => p.replace(/\\/g, '/').replace(/\/+$/, '')
const lastPart = (p: string) => p.split('/').filter(Boolean).pop() ?? p

/** Folder of a song, normalised. */
export const folderOf = (t: Track) => norm(t.path).replace(/\/[^/]*$/, '')

/** The music folder a song lives in: the longest root that holds it, else its own folder. */
function rootOf(folder: string, roots: string[]): string {
  let best: string | null = null
  for (const r of roots) if ((folder === r || folder.startsWith(r + '/')) && (!best || r.length > best.length)) best = r
  return best ?? folder
}

/** Where a song sits, as shown in the folder column: "Music / Party". */
export function placeOf(t: Track, roots: string[]): string {
  if (isYouTube(t)) return 'YouTube'
  const folder = folderOf(t)
  const root = rootOf(folder, roots.map(norm))
  return [lastPart(root), ...folder.slice(root.length).split('/').filter(Boolean)].join(' / ')
}

/** Tree rows in display order: roots sorted by name, sub-folders below their parent. */
export function buildTree(tracks: Track[], roots: string[]): FolderNode[] {
  const rs = roots.map(norm)
  const counts = new Map<string, number>()
  const rootKeys = new Set<string>()
  let youtube = 0
  for (const t of tracks) {
    if (isYouTube(t)) {
      youtube++
      continue
    }
    const folder = folderOf(t)
    const root = rootOf(folder, rs)
    rootKeys.add(root)
    // Count the song in its folder and every folder up to the root.
    let key = folder
    for (;;) {
      counts.set(key, (counts.get(key) ?? 0) + 1)
      if (key === root || !key.includes('/')) break
      key = key.slice(0, key.lastIndexOf('/'))
    }
  }
  const out: FolderNode[] = []
  const byName = (a: string, b: string) => lastPart(a).localeCompare(lastPart(b))
  const children = (parent: string) =>
    [...counts.keys()].filter((k) => k.startsWith(parent + '/') && !k.slice(parent.length + 1).includes('/')).sort(byName)
  const walk = (key: string, depth: number) => {
    out.push({ key, name: lastPart(key), depth, count: counts.get(key) ?? 0, kind: 'folder' })
    for (const c of children(key)) walk(c, depth + 1)
  }
  for (const r of [...rootKeys].sort(byName)) walk(r, 0)
  if (youtube) out.push({ key: YOUTUBE_KEY, name: 'YouTube', depth: 0, count: youtube, kind: 'youtube' })
  return out
}

/** Songs in a folder and all its sub-folders (null = all songs). */
export function inFolder(t: Track, key: string | null): boolean {
  if (key === null) return true
  if (key === YOUTUBE_KEY) return isYouTube(t)
  if (isYouTube(t)) return false
  const folder = folderOf(t)
  return folder === key || folder.startsWith(key + '/')
}

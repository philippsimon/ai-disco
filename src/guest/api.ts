// Client for the engine's public guest API (crates/engine/src/remote/server.rs).
import type { GuestQueue, GuestVotes, GuestWish, Reaction, SongPick, WishKind } from '../shared/types'

const GUEST_KEY = 'ai-disco-guest-id'

/** Kiosk mode (`?kiosk=1`): a shared computer at the party, one guest after the other. */
export const kiosk = new URLSearchParams(location.search).has('kiosk')

/** Kiosk: the next guest starts with a fresh id, so earlier wishes do not count for them. */
export function newGuest(): void {
  localStorage.removeItem(GUEST_KEY)
}

/** Random id that groups this device's wishes. Not a secret. */
export function guestId(): string {
  let id = localStorage.getItem(GUEST_KEY)
  if (!id) {
    id = Array.from(crypto.getRandomValues(new Uint8Array(12)), (b) => b.toString(16).padStart(2, '0')).join('')
    localStorage.setItem(GUEST_KEY, id)
  }
  return id
}

export async function queue(): Promise<GuestQueue> {
  const r = await fetch('/api/guest/queue')
  if (!r.ok) throw new Error(await r.text())
  return r.json()
}

export async function myWishes(): Promise<GuestWish[]> {
  const r = await fetch(`/api/guest/wishes?guest=${encodeURIComponent(guestId())}`)
  if (!r.ok) throw new Error(await r.text())
  return r.json()
}

export async function wish(
  kind: WishKind,
  text: string,
  name: string,
  dedication = '',
  pick: SongPick | null = null,
): Promise<void> {
  const r = await fetch('/api/guest/wishes', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ guest: guestId(), kind, text, name, dedication, pick }),
  })
  if (!r.ok) throw new Error(await r.text())
}

export async function votes(): Promise<GuestVotes> {
  const r = await fetch(`/api/guest/votes?guest=${encodeURIComponent(guestId())}`)
  if (!r.ok) throw new Error(await r.text())
  return r.json()
}

export async function vote(trackId: string, up: boolean): Promise<void> {
  const r = await fetch('/api/guest/votes', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ guest: guestId(), trackId, up }),
  })
  if (!r.ok) throw new Error(await r.text())
}

export async function react(kind: Reaction): Promise<void> {
  const r = await fetch('/api/guest/react', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ guest: guestId(), kind }),
  })
  if (!r.ok) throw new Error(await r.text())
}

/** Song suggestions for a wish: library first, then YouTube or the iTunes catalogue. */
export async function search(q: string, signal?: AbortSignal): Promise<SongPick[]> {
  const r = await fetch(`/api/guest/search?q=${encodeURIComponent(q)}`, { signal })
  if (!r.ok) throw new Error(await r.text())
  return r.json()
}

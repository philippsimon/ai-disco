// Client for the engine's remote API (crates/engine/src/remote/server.rs).
import type { LiveFx, PlayerState, Transition, Wish } from '../shared/types'
import { backoffDelay, onWake, recall, remember } from '../shared/reconnect'

const TOKEN_KEY = 'ai-disco-dj-token'

export class Unauthorized extends Error {}

export const getToken = () => localStorage.getItem(TOKEN_KEY)
export const clearToken = () => localStorage.removeItem(TOKEN_KEY)

export interface ServerInfo {
  name: string
  version: string
  passwordSet: boolean
}

export async function serverInfo(): Promise<ServerInfo> {
  return (await fetch('/api/info')).json()
}

export async function login(password: string): Promise<void> {
  const r = await fetch('/api/login', {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ password }),
  })
  if (!r.ok) throw new Error(await r.text())
  const { token } = (await r.json()) as { token: string }
  localStorage.setItem(TOKEN_KEY, token)
}

async function call(path: string, body?: unknown): Promise<Response> {
  const r = await fetch(path, {
    method: body === undefined ? 'GET' : 'POST',
    headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${getToken() ?? ''}` },
    body: body === undefined ? undefined : JSON.stringify(body),
  })
  if (r.status === 401) {
    clearToken()
    throw new Unauthorized('Login required')
  }
  if (!r.ok) throw new Error(await r.text())
  return r
}

export const state = async () => (await call('/api/state')).json() as Promise<PlayerState>
export const switchTo = (index: number, transition: Transition) => call('/api/switch', { index, transition })
export const next = (transition: Transition) => call('/api/next', { transition })
export const continueHold = () => call('/api/continue', {})
export const talk = (on: boolean) => call('/api/talk', { on })
export const setPaused = (paused: boolean) => call('/api/pause', { paused })
/** Live light effects (blinder, strobe, colour, blackout). */
export const live = (fx: LiveFx) => call('/api/lights/live', fx)
export const liveState = async () => (await call('/api/lights/live')).json() as Promise<{ active: string[]; strobeAllowed: boolean }>
export const wishes = async () => (await call('/api/wishes')).json() as Promise<Wish[]>
/** Tempo to show per playlist song, by track id. */
export const tempos = async () => (await call('/api/tempos')).json() as Promise<Record<string, number>>
export const approveWish = (id: number) => call(`/api/wishes/${id}/approve`, {})
export const rejectWish = (id: number) => call(`/api/wishes/${id}/reject`, {})
export const decideDedication = (id: number, show: boolean) => call(`/api/wishes/${id}/dedication`, { show })

const STATE_KEY = 'ai-disco-dj-state'

/** Last player state seen, to show while the Wi-Fi is gone. */
export const lastState = () => recall<PlayerState>(STATE_KEY)

/**
 * Live player state; reconnects with back-off after network drops and at
 * once when the phone wakes up or is online again. `onStatus` tells whether
 * the live connection stands. Returns a stop function.
 */
export function subscribe(
  onState: (s: PlayerState) => void,
  onUnauthorized: () => void,
  onStatus: (connected: boolean) => void = () => undefined,
): () => void {
  let ws: WebSocket | null = null
  let stopped = false
  let attempt = 0
  let retry: ReturnType<typeof setTimeout> | undefined
  const connect = () => {
    clearTimeout(retry)
    if (stopped || (ws && ws.readyState <= WebSocket.OPEN)) return
    const proto = location.protocol === 'https:' ? 'wss' : 'ws'
    const socket = new WebSocket(`${proto}://${location.host}/api/ws?token=${encodeURIComponent(getToken() ?? '')}`)
    ws = socket
    socket.onopen = () => {
      attempt = 0
      onStatus(true)
    }
    socket.onmessage = (e) => {
      const s = JSON.parse(e.data as string) as PlayerState
      remember(STATE_KEY, s)
      onState(s)
    }
    socket.onclose = async () => {
      if (stopped || ws !== socket) return
      ws = null
      onStatus(false)
      // A closed socket right after connecting usually means the token expired.
      const r = await fetch('/api/state', { headers: { Authorization: `Bearer ${getToken() ?? ''}` } }).catch(() => null)
      if (r?.status === 401) {
        clearToken()
        onUnauthorized()
        return
      }
      retry = setTimeout(connect, backoffDelay(attempt++))
    }
  }
  const stopWake = onWake(() => {
    attempt = 0
    connect()
  })
  connect()
  return () => {
    stopped = true
    stopWake()
    clearTimeout(retry)
    ws?.close()
  }
}

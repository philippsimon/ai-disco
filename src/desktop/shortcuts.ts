// Keyboard shortcuts for live control. The bindings come from the engine's
// control settings (crates/engine/src/control.rs); MIDI runs in the engine.
import { ref } from 'vue'
import type { ControlSettings, MidiTrigger } from '../shared/types'

/** The control settings the shortcuts use (the settings panel updates them). */
export const controlSettings = ref<ControlSettings | null>(null)

/** A key press as stored in a binding: modifiers and `code`, e.g. "Shift+KeyB". */
export function comboOf(e: Pick<KeyboardEvent, 'code' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>): string {
  const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift', e.metaKey && 'Meta'].filter(Boolean)
  return [...mods, e.code].join('+')
}

/** Readable key name: "Shift+KeyB" -> "Shift+B", "Digit1" -> "1". */
export function keyLabel(combo: string): string {
  return combo
    .split('+')
    .map((k) => k.replace(/^Key/, '').replace(/^Digit/, '').replace(/^Numpad/, 'Num '))
    .join('+')
}

/** "Note 36 · Ch 1" style label of a MIDI control. */
export function midiLabel(m: MidiTrigger, note: string, cc: string): string {
  return `${m.cc ? cc : note} ${m.number} · ${m.channel + 1}`
}

/** True while the DJ types into a field (shortcuts must not fire then). */
export function isTyping(target: EventTarget | null): boolean {
  const el = target as HTMLElement | null
  if (!el || !el.tagName) return false
  if (el.isContentEditable) return true
  if (el.tagName === 'TEXTAREA' || el.tagName === 'SELECT') return true
  if (el.tagName !== 'INPUT') return false
  const type = (el as HTMLInputElement).type
  return !['checkbox', 'radio', 'range', 'button', 'color'].includes(type)
}

/** Set while the settings panel waits for a key to record. */
export const recording = ref(false)

/**
 * Listens for shortcut keys and runs the bound action. Returns a function
 * that removes the listener.
 */
export function installShortcuts(run: (action: ControlSettings['bindings'][number]['action']) => void): () => void {
  const onKey = (e: KeyboardEvent) => {
    const s = controlSettings.value
    if (!s?.keys || recording.value || e.repeat || isTyping(e.target)) return
    const combo = comboOf(e)
    const b = s.bindings.find((b) => b.key && b.key === combo)
    if (!b || b.action.type === 'master') return
    e.preventDefault()
    run(b.action)
  }
  window.addEventListener('keydown', onKey)
  return () => window.removeEventListener('keydown', onKey)
}

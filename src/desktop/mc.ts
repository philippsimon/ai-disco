// Speaks MC announcements with a system voice (Web Speech API in the app's
// webview) while the engine ducks the music, calms the lights and shows the
// text on the screens (#104).
import * as engine from './engine'

/** Seconds a text takes to read aloud, for systems without speech. */
export function readingSecs(text: string): number {
  const words = text.trim().split(/\s+/).filter(Boolean).length
  return Math.max(2, words / 2.5)
}

/** Voices of the system, best match for `lang` first. */
export function voicesFor(lang: string): SpeechSynthesisVoice[] {
  if (typeof speechSynthesis === 'undefined') return []
  const base = lang.split('-')[0] ?? lang
  return speechSynthesis
    .getVoices()
    .filter((v) => v.lang.toLowerCase().startsWith(base.toLowerCase()))
}

/** Reads `text` aloud; resolves when done. Without speech it waits as long as reading takes. */
export function speak(text: string, lang: string, voice: string | null): Promise<void> {
  if (typeof speechSynthesis === 'undefined' || typeof SpeechSynthesisUtterance === 'undefined') {
    return new Promise((r) => setTimeout(r, readingSecs(text) * 1000))
  }
  return new Promise((resolve) => {
    const u = new SpeechSynthesisUtterance(text)
    u.lang = lang
    const v = speechSynthesis.getVoices().find((x) => x.name === voice) ?? voicesFor(lang)[0]
    if (v) u.voice = v
    u.rate = 0.95
    // Some engines never fire `end`; do not keep the music ducked forever.
    const guard = setTimeout(resolve, (readingSecs(text) * 2 + 5) * 1000)
    u.onend = u.onerror = () => {
      clearTimeout(guard)
      resolve()
    }
    speechSynthesis.cancel()
    speechSynthesis.speak(u)
  })
}

let busy = false

/** Runs one announcement: duck, speak, restore. Ignored while another runs. */
export async function announce(text: string, id: string | null, lang: string, voice: string | null): Promise<boolean> {
  if (busy || !text.trim()) return false
  busy = true
  try {
    await engine.mcStart(text)
    // Let the music duck before the first word.
    await new Promise((r) => setTimeout(r, 400))
    await speak(text, lang, voice)
  } finally {
    await engine.mcEnd(id)
    busy = false
  }
  return true
}

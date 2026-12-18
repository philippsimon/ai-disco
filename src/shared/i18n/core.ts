// Small, dependency-free translation core shared by the apps and the website.
// See openspec/changes/add-i18n/design.md.
import { ref, type Ref } from 'vue'

/** Languages offered in the apps and on the website. English is the base. */
export const LOCALES = [
  { code: 'en', name: 'English', dir: 'ltr' },
  { code: 'de', name: 'Deutsch', dir: 'ltr' },
  { code: 'fr', name: 'Français', dir: 'ltr' },
  { code: 'es', name: 'Español', dir: 'ltr' },
  { code: 'pt-BR', name: 'Português (Brasil)', dir: 'ltr' },
  { code: 'it', name: 'Italiano', dir: 'ltr' },
  { code: 'ar', name: 'العربية', dir: 'rtl' },
] as const

export type Locale = (typeof LOCALES)[number]['code']
export const BASE_LOCALE: Locale = 'en'
export const STORAGE_KEY = 'ai-disco.locale'

/** A message with plural forms, selected with Intl.PluralRules. */
export type Plural = Partial<Record<Intl.LDMLPluralRule, string>> & { other: string }

/** The shape of a message tree with every text widened to string. */
export type MessageShape<T> = T extends string
  ? string
  : T extends { other: string }
    ? Plural
    : { [K in keyof T]: MessageShape<T[K]> }

type Join<P extends string, K extends string> = P extends '' ? K : `${P}.${K}`

/** Dotted keys of the plain (non-plural) messages. */
export type TextKey<T, P extends string = ''> = {
  [K in keyof T & string]: T[K] extends string ? Join<P, K> : T[K] extends { other: string } ? never : TextKey<T[K], Join<P, K>>
}[keyof T & string]

/** Dotted keys of the plural messages. */
export type PluralKey<T, P extends string = ''> = {
  [K in keyof T & string]: T[K] extends string ? never : T[K] extends { other: string } ? Join<P, K> : PluralKey<T[K], Join<P, K>>
}[keyof T & string]

export type Params = Record<string, string | number>

export const isLocale = (v: unknown): v is Locale => LOCALES.some((l) => l.code === v)
export const localeDir = (l: Locale) => LOCALES.find((x) => x.code === l)?.dir ?? 'ltr'

/**
 * Picks the best supported locale for a list of browser languages
 * (navigator.languages): exact match first, then the base language
 * (any Portuguese → pt-BR), otherwise English.
 */
export function matchLocale(preferred: readonly string[]): Locale {
  for (const tag of preferred) {
    const exact = LOCALES.find((l) => l.code.toLowerCase() === tag.toLowerCase())
    if (exact) return exact.code
    const base = tag.split('-')[0]!.toLowerCase()
    const byBase = LOCALES.find((l) => l.code.split('-')[0]!.toLowerCase() === base)
    if (byBase) return byBase.code
  }
  return BASE_LOCALE
}

function lookup(tree: unknown, key: string): unknown {
  return key.split('.').reduce<unknown>((node, part) => (node && typeof node === 'object' ? (node as Record<string, unknown>)[part] : undefined), tree)
}

/** Replaces {name} placeholders. Unknown placeholders stay visible. */
export function interpolate(text: string, params?: Params): string {
  if (!params) return text
  return text.replace(/\{(\w+)\}/g, (m, name: string) => (name in params ? String(params[name]) : m))
}

function readStored(): string | null {
  try {
    return globalThis.localStorage?.getItem(STORAGE_KEY) ?? null
  } catch {
    return null
  }
}

/** Saved choice first, then the browser languages, then English. */
export function initialLocale(): Locale {
  const stored = readStored()
  if (isLocale(stored)) return stored
  return matchLocale(globalThis.navigator?.languages ?? [globalThis.navigator?.language ?? BASE_LOCALE])
}

export interface I18n<M> {
  locale: Ref<Locale>
  setLocale: (l: Locale, remember?: boolean) => void
  t: (key: TextKey<M>, params?: Params) => string
  tn: (key: PluralKey<M>, count: number, params?: Params) => string
}

/**
 * Creates a translator over one message tree per locale. Missing messages
 * fall back to English, then to the key. Reading `locale` inside t/tn makes
 * templates re-render when the language changes.
 */
export function createI18n<M>(messages: { en: M } & Partial<Record<Locale, MessageShape<M>>>, start = initialLocale()): I18n<M> {
  const locale = ref<Locale>(start)
  const apply = () => {
    if (typeof document === 'undefined') return
    document.documentElement.lang = locale.value
    document.documentElement.dir = localeDir(locale.value)
  }
  apply()

  const find = (key: string) => lookup(messages[locale.value], key) ?? lookup(messages.en, key)

  return {
    locale,
    setLocale(l, remember = true) {
      locale.value = l
      apply()
      if (remember) {
        try {
          globalThis.localStorage?.setItem(STORAGE_KEY, l)
        } catch {
          // Storage can be blocked (private mode); the choice then lasts for this visit.
        }
      }
    },
    t(key, params) {
      const m = find(key)
      return typeof m === 'string' ? interpolate(m, params) : key
    },
    tn(key, count, params) {
      const m = find(key) as Plural | undefined
      if (!m || typeof m !== 'object') return key
      const form = m[new Intl.PluralRules(locale.value).select(count)] ?? m.other
      return interpolate(form, { count, ...params })
    },
  }
}

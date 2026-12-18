// Website translations: interface texts from ../i18n/<locale>.json, page
// texts (features, use cases, steps) from content.json and the release plan
// from roadmap.json, with the translated fields of ../i18n/<locale>.json laid
// over them. scripts/site/i18n.mjs checks
// that every language translates everything.
import { computed } from 'vue'
import { createI18n, initialLocale, isLocale, type Locale, type MessageShape } from '../../src/shared/i18n/core'
import { content, type Content } from './content'
import { roadmap, type Roadmap } from './roadmap'
import en from '../i18n/en.json'
import de from '../i18n/de.json'
import fr from '../i18n/fr.json'
import es from '../i18n/es.json'
import ptBR from '../i18n/pt-BR.json'
import it from '../i18n/it.json'
import ar from '../i18n/ar.json'

type Ui = typeof en.ui
interface Text {
  title: string
  text: string
}
interface ContentTranslation {
  tagline: string
  pitch: string
  features: Record<string, Text>
  useCases: Text[]
  steps: Text[]
  /** Release plan, by version; `later` is the section after the releases. */
  releases: Record<string, { title: string; summary: string }>
  later: { title: string; summary: string }
}
interface SiteLocale {
  ui: MessageShape<Ui>
  content: ContentTranslation
}

// Typed here so a missing interface text fails the type check.
const translations: Record<Exclude<Locale, 'en'>, SiteLocale> = { de, fr, es, 'pt-BR': ptBR, it, ar }

/** ?lang=xx wins over the saved choice and the browser languages. */
function startLocale(): Locale {
  const param = new URLSearchParams(globalThis.location?.search ?? '').get('lang')
  return isLocale(param) ? param : initialLocale()
}

export const { t, locale, setLocale: applyLocale } = createI18n<Ui>(
  { en: en.ui, ...Object.fromEntries(Object.entries(translations).map(([k, v]) => [k, v.ui])) },
  startLocale(),
)

function updatePage() {
  document.title = t('pageTitle')
  document.querySelector('meta[name="description"]')?.setAttribute('content', t('pageDescription'))
}
updatePage()

export function setLocale(l: Locale) {
  applyLocale(l)
  const url = new URL(location.href)
  if (l === 'en') url.searchParams.delete('lang')
  else url.searchParams.set('lang', l)
  history.replaceState(null, '', url)
  updatePage()
}

/** content.json in the current language; untranslated fields stay English. */
export const localContent = computed<Content>(() => {
  const tr = locale.value === 'en' ? undefined : translations[locale.value].content
  if (!tr) return content
  return {
    ...content,
    tagline: tr.tagline || content.tagline,
    pitch: tr.pitch || content.pitch,
    features: content.features.map((f) => ({ ...f, ...tr.features[f.id] })),
    useCases: content.useCases.map((u, i) => ({ ...u, ...tr.useCases[i] })),
    steps: content.steps.map((s, i) => ({ ...s, ...tr.steps[i] })),
  }
})

/** roadmap.json in the current language; untranslated fields stay English. */
export const localRoadmap = computed<Roadmap>(() => {
  const tr = locale.value === 'en' ? undefined : translations[locale.value].content
  if (!tr) return roadmap
  return {
    ...roadmap,
    releases: roadmap.releases.map((r) => ({ ...r, ...tr.releases[r.version] })),
    later: { ...roadmap.later, ...tr.later },
  }
})

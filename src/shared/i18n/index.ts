// The app translator: desktop window and phone remote share one message tree.
import { createI18n, type MessageShape } from './core'
import en from './locales/en'
import de from './locales/de'
import fr from './locales/fr'
import es from './locales/es'
import ptBR from './locales/pt-BR'
import it from './locales/it'
import ar from './locales/ar'

export type { Locale } from './core'
export { LOCALES } from './core'
export type AppMessages = MessageShape<typeof en>

export const messages = { en, de, fr, es, 'pt-BR': ptBR, it, ar }
export const i18n = createI18n<typeof en>(messages)
export const { t, tn, locale, setLocale } = i18n

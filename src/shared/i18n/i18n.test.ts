import { createI18n, interpolate, LOCALES, matchLocale, type Plural } from './core'
import { messages } from '.'

const placeholders = (s: string) => new Set([...s.matchAll(/\{(\w+)\}/g)].map((m) => m[1]))

/** Flattens a message tree to dotted keys. */
function flatten(tree: object, prefix = ''): Map<string, string | Plural> {
  const out = new Map<string, string | Plural>()
  for (const [k, v] of Object.entries(tree)) {
    const key = prefix ? `${prefix}.${k}` : k
    if (typeof v === 'string' || 'other' in v) out.set(key, v as string | Plural)
    else for (const [kk, vv] of flatten(v as object, key)) out.set(kk, vv)
  }
  return out
}

describe('matchLocale', () => {
  it('prefers exact matches, then the base language, then English', () => {
    expect(matchLocale(['de-AT', 'en'])).toBe('de')
    expect(matchLocale(['pt-PT'])).toBe('pt-BR')
    expect(matchLocale(['ar-EG'])).toBe('ar')
    expect(matchLocale(['ja', 'fr-CA'])).toBe('fr')
    expect(matchLocale(['ja'])).toBe('en')
  })
})

describe('createI18n', () => {
  const i = createI18n({ en: { hi: 'Hi {name}', n: { one: '{count} song', other: '{count} songs' } }, ar: { hi: 'مرحبا {name}', n: { other: '{count}' } } }, 'en')

  it('interpolates, pluralises and sets lang and dir on <html>', () => {
    expect(i.t('hi', { name: 'Ana' })).toBe('Hi Ana')
    expect(i.tn('n', 1)).toBe('1 song')
    expect(i.tn('n', 3)).toBe('3 songs')
    i.setLocale('ar', false)
    expect(i.t('hi', { name: 'Ana' })).toBe('مرحبا Ana')
    expect(document.documentElement.dir).toBe('rtl')
    expect(document.documentElement.lang).toBe('ar')
    i.setLocale('de', false)
    expect(i.t('hi', { name: 'Ana' })).toBe('Hi Ana') // falls back to English
    expect(document.documentElement.dir).toBe('ltr')
  })

  it('keeps unknown placeholders visible', () => {
    expect(interpolate('a {b} {c}', { b: 1 })).toBe('a 1 {c}')
  })
})

describe('app messages', () => {
  const base = flatten(messages.en)

  it('exist for every offered language', () => {
    expect(Object.keys(messages).sort()).toEqual(LOCALES.map((l) => l.code).sort())
  })

  for (const { code } of LOCALES) {
    it(`${code} has every text, not empty, with the English placeholders`, () => {
      const local = flatten(messages[code])
      expect([...local.keys()].sort()).toEqual([...base.keys()].sort())
      for (const [key, en] of base) {
        const v = local.get(key)!
        if (typeof en === 'string') {
          expect(typeof v, key).toBe('string')
          expect((v as string).trim(), key).not.toBe('')
          expect(placeholders(v as string), key).toEqual(placeholders(en))
        } else {
          const p = v as Plural
          const allowed = new Set([...placeholders(en.other), 'count'])
          expect(p.other.trim(), key).not.toBe('')
          for (const form of Object.values(p)) for (const name of placeholders(form!)) expect(allowed.has(name), `${key}: {${name}}`).toBe(true)
        }
      }
    })
  }
})

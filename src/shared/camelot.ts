/**
 * Camelot wheel helpers (#81). Codes are "1A".."12B": the same code, one
 * number up or down with the same letter, or the same number with the other
 * letter mix without a key clash.
 */
export function parseCamelot(code: string): { n: number; minor: boolean } | null {
  const m = /^(1[0-2]|[1-9])([AB])$/.exec(code)
  return m ? { n: Number(m[1]), minor: m[2] === 'A' } : null
}

export function camelotCompatible(a: string, b: string): boolean {
  const x = parseCamelot(a)
  const y = parseCamelot(b)
  if (!x || !y) return true
  const step = (((x.n - y.n) % 12) + 12) % 12
  return x.minor === y.minor ? step === 0 || step === 1 || step === 11 : step === 0
}

import { previewLayout } from './preview'

describe('previewLayout', () => {
  it('puts up to four screens side by side', () => {
    expect(previewLayout(0)).toEqual({ cols: 1, rows: 1 })
    expect(previewLayout(3)).toEqual({ cols: 3, rows: 1 })
    expect(previewLayout(4)).toEqual({ cols: 4, rows: 1 })
  })

  it('uses a grid for more screens', () => {
    expect(previewLayout(6)).toEqual({ cols: 3, rows: 2 })
    expect(previewLayout(9)).toEqual({ cols: 4, rows: 3 })
  })
})

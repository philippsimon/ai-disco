import { placeImage, imageUrl } from './images'

describe('placeImage', () => {
  it('centres big images and pulses them with the beat', () => {
    const p = placeImage({ id: 'a', scale: 0.85 }, 1)
    expect(p.big).toBe(true)
    expect(p.style).toMatchObject({ left: '50%', top: '50%', height: '85%' })
    expect(p.style.transform).toBe('translate(-50%, -50%) scale(1.040)')
  })

  it('puts small images in a corner', () => {
    const p = placeImage({ id: 'a', scale: 0.4 }, 0)
    expect(p.big).toBe(false)
    expect(p.style).toMatchObject({ insetInlineEnd: '3%', insetBlockEnd: '4%', height: '18%' })
  })

  it('builds keyed image URLs', () => {
    expect(imageUrl('a b', 'k&1')).toBe('/media/image/a%20b?key=k%261')
  })
})

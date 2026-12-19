import { cropLabel, nextScreenId, screenUrl, videoWall, previewUrl } from './screens'

describe('screens', () => {
  it('builds walls and labels crops', () => {
    const wall = videoWall(3)
    expect(wall.map((s) => s.id)).toEqual(['1', '2', '3'])
    expect(cropLabel(wall[2]!.crop)).toBe('Part 3 of 3 (left to right)')
    expect(cropLabel({ x: 0, y: 0, w: 1, h: 1 })).toBe('Full picture')
    expect(cropLabel({ x: 0.1, y: 0.2, w: 0.5, h: 0.4 })).toBe('x 10%, y 20%, 50% × 40%')
  })

  it('makes ids and URLs', () => {
    expect(nextScreenId(videoWall(2))).toBe('3')
    expect(screenUrl('http://10.0.0.2:8787/', videoWall(1)[0]!, 'ab c')).toBe(
      'http://10.0.0.2:8787/video.html?screen=1&key=ab%20c',
    )
  })
})

describe('previewUrl', () => {
  it('points at the preview page with the key', () => {
    expect(previewUrl('http://127.0.0.1:8787/', 'a b')).toBe('http://127.0.0.1:8787/video.html?preview&key=a%20b')
  })
})

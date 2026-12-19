import { describe, expect, it } from 'vitest'
import { looksLikeYouTube } from './youtube'

describe('looksLikeYouTube', () => {
  it('accepts links and bare video ids', () => {
    for (const s of [
      'dQw4w9WgXcQ',
      'https://www.youtube.com/watch?v=dQw4w9WgXcQ',
      'https://youtu.be/dQw4w9WgXcQ',
      'youtu.be/dQw4w9WgXcQ',
      'https://music.youtube.com/watch?v=dQw4w9WgXcQ',
      ' https://m.youtube.com/shorts/dQw4w9WgXcQ ',
    ]) {
      expect(looksLikeYouTube(s), s).toBe(true)
    }
  })
  it('rejects other text', () => {
    for (const s of ['', 'hello', 'https://vimeo.com/123', 'https://notyoutube.com.evil/x']) {
      expect(looksLikeYouTube(s), s).toBe(false)
    }
  })
})

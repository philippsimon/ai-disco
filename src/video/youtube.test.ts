import { describe, expect, it } from 'vitest'
import { command, embedUrl, reportedTime, seekTo } from './youtube'

describe('youtube on screens', () => {
  it('embeds muted without controls from the song position', () => {
    const u = new URL(embedUrl('dQw4w9WgXcQ', 12.7, 'http://192.168.1.5:7878'))
    expect(u.origin).toBe('https://www.youtube-nocookie.com')
    expect(u.pathname).toBe('/embed/dQw4w9WgXcQ')
    expect(u.searchParams.get('mute')).toBe('1')
    expect(u.searchParams.get('controls')).toBe('0')
    expect(u.searchParams.get('enablejsapi')).toBe('1')
    expect(u.searchParams.get('start')).toBe('12')
    expect(u.searchParams.get('origin')).toBe('http://192.168.1.5:7878')
  })

  it('builds player commands', () => {
    expect(JSON.parse(command('seekTo', [30, true]))).toEqual({ event: 'command', func: 'seekTo', args: [30, true] })
  })

  it('reads the reported video time', () => {
    expect(reportedTime('{"event":"infoDelivery","info":{"currentTime":42.5}}')).toBe(42.5)
    expect(reportedTime({ event: 'infoDelivery', info: { playerState: 1 } })).toBeNull()
    expect(reportedTime('not json')).toBeNull()
    expect(reportedTime(null)).toBeNull()
  })

  it('seeks only on drift over a second', () => {
    expect(seekTo(undefined, 10)).toBeNull()
    expect(seekTo(9.5, 10)).toBeNull()
    expect(seekTo(7, 10)).toBe(10)
  })
})

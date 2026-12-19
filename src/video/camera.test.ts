import { cameraVisible, coverRect } from './camera'

describe('live camera', () => {
  it('shows in every section, or only in the chorus', () => {
    const c = { enabled: true, mode: 'pip', effect: 'mirror' } as const
    expect(cameraVisible(c, 'verse')).toBe(true)
    expect(cameraVisible({ ...c, mode: 'chorus' }, 'verse')).toBe(false)
    expect(cameraVisible({ ...c, mode: 'chorus' }, 'chorus')).toBe(true)
    expect(cameraVisible({ ...c, enabled: false }, 'chorus')).toBe(false)
  })

  it('crops the camera picture to fill the screen', () => {
    expect(coverRect(1280, 720, 100, 100)).toEqual({ x: 280, y: 0, w: 720, h: 720 })
    expect(coverRect(640, 480, 1920, 1080)).toEqual({ x: 0, y: 60, w: 640, h: 360 })
  })
})

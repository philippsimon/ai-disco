import { FULL, isFull, project, quadMatrix, toPixels, type Corners } from './mapping'

const close = (a: number[], b: number[]) => a.forEach((v, i) => expect(v).toBeCloseTo(b[i]!, 6))

describe('projection mapping', () => {
  it('keeps the full screen as it is', () => {
    expect(quadMatrix(1920, 1080, toPixels(FULL, 1920, 1080))).toBe('matrix3d(1,0,0,0,0,1,0,0,0,0,1,0,0,0,0,1)')
    expect(isFull(null)).toBe(true)
    expect(isFull(FULL)).toBe(true)
  })

  it('puts every corner of the picture on its point', () => {
    const quad: Corners = [
      [100, 50],
      [1800, 120],
      [1700, 1000],
      [200, 1060],
    ]
    close(project(1920, 1080, quad, 0, 0), quad[0])
    close(project(1920, 1080, quad, 1920, 0), quad[1])
    close(project(1920, 1080, quad, 1920, 1080), quad[2])
    close(project(1920, 1080, quad, 0, 1080), quad[3])
    expect(isFull([[0.1, 0], [1, 0], [1, 1], [0, 1]])).toBe(false)
  })
})

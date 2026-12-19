// Projection mapping (#117): the screen picture is warped so that its
// corners land on four points, e.g. the corners of a wall or a box hit by a
// projector. Corners are fractions of the screen: top-left, top-right,
// bottom-right, bottom-left.

export type Point = [number, number]
export type Corners = [Point, Point, Point, Point]

export const FULL: Corners = [
  [0, 0],
  [1, 0],
  [1, 1],
  [0, 1],
]

/**
 * CSS `matrix3d` that maps a `w`×`h` element (transform origin top left)
 * onto the quad `corners` given in pixels. Square-to-quad projective
 * mapping after Heckbert (1989).
 */
export function quadMatrix(w: number, h: number, corners: Corners): string {
  const [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = corners
  const sx = x0 - x1 + x2 - x3
  const sy = y0 - y1 + y2 - y3
  const dx1 = x1 - x2
  const dx2 = x3 - x2
  const dy1 = y1 - y2
  const dy2 = y3 - y2
  const den = dx1 * dy2 - dx2 * dy1 || 1e-9
  const g = (sx * dy2 - dx2 * sy) / den
  const hh = (dx1 * sy - sx * dy1) / den
  const a = x1 - x0 + g * x1
  const b = x3 - x0 + hh * x3
  const d = y1 - y0 + g * y1
  const e = y3 - y0 + hh * y3
  // Element pixels → unit square: divide the u terms by w and the v terms by h.
  const m = [a / w, d / w, 0, g / w, b / h, e / h, 0, hh / h, 0, 0, 1, 0, x0, y0, 0, 1]
  return `matrix3d(${m.map((v) => +v.toPrecision(12)).join(',')})`
}

/** Applies the matrix (as `quadMatrix` builds it) to an element point. */
export function project(w: number, h: number, corners: Corners, x: number, y: number): Point {
  const m = quadMatrix(w, h, corners)
    .slice(9, -1)
    .split(',')
    .map(Number)
  const X = m[0]! * x + m[4]! * y + m[12]!
  const Y = m[1]! * x + m[5]! * y + m[13]!
  const W = m[3]! * x + m[7]! * y + m[15]!
  return [X / W, Y / W]
}

/** Corners as fractions → pixels of a `w`×`h` screen. */
export const toPixels = (c: Corners, w: number, h: number): Corners => c.map(([x, y]) => [x * w, y * h]) as Corners

/** True when the corners are the plain full screen. */
export const isFull = (c: Corners | null | undefined) =>
  !c || c.every((p, i) => Math.abs(p[0] - FULL[i]![0]) < 1e-6 && Math.abs(p[1] - FULL[i]![1]) < 1e-6)

/** Size each screen page is rendered at in the preview before scaling (a 1080p screen). */
export const PREVIEW_WIDTH = 1920
export const PREVIEW_HEIGHT = 1080

/**
 * Columns for `n` screens: side by side up to 4 (a video wall reads as one
 * picture), then a grid that stays roughly 16:9 overall.
 */
export function previewLayout(n: number): { cols: number; rows: number } {
  if (n <= 4) return { cols: Math.max(1, n), rows: 1 }
  const cols = Math.ceil(Math.sqrt(n * 1.2))
  return { cols, rows: Math.ceil(n / cols) }
}

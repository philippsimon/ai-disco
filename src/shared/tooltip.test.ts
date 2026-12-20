// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from 'vitest'
import { installTooltips, placeTip } from './tooltip'

const view = { width: 1000, height: 600 }
const tip = { width: 200, height: 30 }

describe('placeTip', () => {
  it('centres the tooltip above the control', () => {
    expect(placeTip({ left: 450, top: 300, width: 100, height: 40 }, tip, view)).toEqual({ left: 400, top: 264 })
  })

  it('keeps it inside the window at the left and right edge (#279)', () => {
    expect(placeTip({ left: 10, top: 300, width: 50, height: 40 }, tip, view).left).toBe(6)
    expect(placeTip({ left: 960, top: 300, width: 30, height: 40 }, tip, view).left).toBe(794)
  })

  it('goes below when asked or when there is no room above', () => {
    expect(placeTip({ left: 450, top: 300, width: 100, height: 40 }, tip, view, true).top).toBe(346)
    expect(placeTip({ left: 450, top: 10, width: 100, height: 30 }, tip, view).top).toBe(46)
  })

  it('stays above when asked below but there is no room below', () => {
    expect(placeTip({ left: 450, top: 560, width: 100, height: 30 }, tip, view, true).top).toBe(524)
  })
})

describe('installTooltips', () => {
  afterEach(() => {
    vi.useRealTimers()
    document.body.innerHTML = ''
  })

  it('shows the data-tip text after a short rest and hides it when the pointer leaves', () => {
    vi.useFakeTimers()
    document.body.innerHTML = '<button data-tip="Sync the tempo"><span>SYNC</span></button><p>other</p>'
    installTooltips()
    const floating = document.querySelector('.floating-tip')!
    const span = document.querySelector('span')!
    span.dispatchEvent(new PointerEvent('pointerover', { bubbles: true, pointerType: 'mouse' }))
    expect(floating.classList.contains('shown')).toBe(false)
    vi.advanceTimersByTime(400)
    expect(floating.classList.contains('shown')).toBe(true)
    expect(floating.textContent).toBe('Sync the tempo')
    span.dispatchEvent(new PointerEvent('pointerout', { bubbles: true, relatedTarget: document.querySelector('p') }))
    expect(floating.classList.contains('shown')).toBe(false)
  })

  it('ignores touch', () => {
    vi.useFakeTimers()
    document.body.innerHTML = '<button data-tip="Play">▶</button>'
    installTooltips()
    document.querySelector('button')!.dispatchEvent(new PointerEvent('pointerover', { bubbles: true, pointerType: 'touch' }))
    vi.advanceTimersByTime(400)
    expect(document.querySelector('.floating-tip')!.classList.contains('shown')).toBe(false)
  })
})

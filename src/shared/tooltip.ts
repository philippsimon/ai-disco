// Hover tooltips (#242, #212, #279): the description in an element's data-tip,
// shown in one floating element that is kept inside the window. CSS
// pseudo-elements centred on their control were cut off at the window edge
// and by containers with overflow: hidden.

/** Gap between the control and its tooltip, and the minimum gap to the window edge (px). */
const GAP = 6
const EDGE = 6

export interface Box { left: number; top: number; width: number; height: number }

/**
 * Where the tooltip goes: centred on the control, above it (below with
 * `below`, or when there is no room above), shifted so it stays inside the
 * viewport.
 */
export function placeTip(target: Box, tip: { width: number; height: number }, view: { width: number; height: number }, below = false) {
  const maxLeft = Math.max(EDGE, view.width - EDGE - tip.width)
  const left = Math.min(Math.max(target.left + target.width / 2 - tip.width / 2, EDGE), maxLeft)
  const above = target.top - GAP - tip.height
  const under = target.top + target.height + GAP
  const fitsAbove = above >= EDGE
  const fitsUnder = under + tip.height <= view.height - EDGE
  const top = (below ? fitsUnder || !fitsAbove : !fitsAbove && fitsUnder) ? under : above
  return { left: Math.round(left), top: Math.round(Math.max(EDGE, top)) }
}

/** Shows data-tip texts of the document while the mouse rests on (or keyboard focus is on) their element. */
export function installTooltips(doc: Document = document) {
  const tip = doc.createElement('div')
  tip.className = 'floating-tip'
  tip.setAttribute('aria-hidden', 'true')
  doc.body.appendChild(tip)

  let current: HTMLElement | null = null
  let timer: ReturnType<typeof setTimeout> | undefined
  const observer = new MutationObserver(() => {
    if (!current) return
    if (!current.isConnected || !current.dataset.tip) hide()
    else if (tip.textContent !== current.dataset.tip) place()
  })

  function place() {
    if (!current) return
    tip.textContent = current.dataset.tip ?? ''
    const r = current.getBoundingClientRect()
    const view = doc.documentElement
    const pos = placeTip(r, tip.getBoundingClientRect(), { width: view.clientWidth, height: view.clientHeight }, current.hasAttribute('data-tip-below'))
    tip.style.left = `${pos.left}px`
    tip.style.top = `${pos.top}px`
  }

  function show(el: HTMLElement) {
    if (el === current) return
    hide()
    current = el
    // Tab names come quicker than the control descriptions (as before).
    timer = setTimeout(() => {
      if (current !== el) return
      place()
      tip.classList.add('shown')
      observer.observe(doc.body, { subtree: true, childList: true, attributes: true, attributeFilter: ['data-tip'] })
    }, el.hasAttribute('data-tip-below') ? 150 : 350)
  }

  function hide() {
    clearTimeout(timer)
    current = null
    tip.classList.remove('shown')
    observer.disconnect()
  }

  const focusVisible = (el: Element) => {
    try {
      return el.matches(':focus-visible')
    } catch {
      return false
    }
  }
  const tipOf = (t: EventTarget | null) => (t instanceof Element ? t.closest<HTMLElement>('[data-tip]') : null)

  doc.addEventListener('pointerover', (e) => {
    if (e.pointerType === 'touch') return
    const el = tipOf(e.target)
    if (el) show(el)
    else if (current) hide()
  })
  doc.addEventListener('pointerout', (e) => {
    if (current && !current.contains(e.relatedTarget as Node | null)) hide()
  })
  doc.addEventListener('focusin', (e) => {
    const el = tipOf(e.target)
    if (el && focusVisible(e.target as Element)) show(el)
  })
  doc.addEventListener('focusout', () => hide())
  // A fixed tooltip would stay behind when the page scrolls away under it.
  doc.addEventListener('scroll', () => hide(), true)
  doc.defaultView?.addEventListener('resize', () => hide())
  doc.defaultView?.addEventListener('blur', () => hide())
}

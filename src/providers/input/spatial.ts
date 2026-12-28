export type SpatialDirection = 'up' | 'down' | 'left' | 'right'

const FOCUSABLE_SELECTOR = [
  'a[href]',
  'button:not(:disabled)',
  'input:not(:disabled):not([type="hidden"])',
  'select:not(:disabled)',
  'textarea:not(:disabled)',
  '[tabindex]:not([tabindex="-1"])',
].join(', ')

const MODAL_SCOPE_SELECTOR = '[role="dialog"], [aria-modal="true"]'

function isElementVisible(element: HTMLElement): boolean {
  const style = window.getComputedStyle(element)
  if (style.display === 'none' || style.visibility === 'hidden') return false
  if (parseFloat(style.opacity) === 0) return false
  const rect = element.getBoundingClientRect()
  return rect.width > 0 && rect.height > 0
}

function getActiveScope(): ParentNode {
  const modals = document.querySelectorAll<HTMLElement>(MODAL_SCOPE_SELECTOR)
  for (let i = modals.length - 1; i >= 0; i -= 1) {
    const modal = modals[i]
    if (modal && isElementVisible(modal)) {
      return modal
    }
  }
  return document.body
}

/** Returns visible, enabled focusable elements within the topmost active scope. */
export function getFocusableElements(scope: ParentNode = getActiveScope()): HTMLElement[] {
  const nodes = scope.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)
  const result: HTMLElement[] = []
  for (let i = 0; i < nodes.length; i += 1) {
    const el = nodes[i]
    if (!el || el.hasAttribute('disabled') || el.getAttribute('aria-hidden') === 'true') continue
    if (!isElementVisible(el)) continue
    result.push(el)
  }
  return result
}

function defaultFocusElement(element: HTMLElement): void {
  element.focus({ preventScroll: true })
  if (typeof element.scrollIntoView === 'function') {
    element.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'auto' })
  }
}

/** Returns the first available focusable element in the active scope without focusing it. */
export function findFirstFocusable(scope: ParentNode = getActiveScope()): HTMLElement | null {
  const candidates = getFocusableElements(scope)
  return candidates.find((el) => el.hasAttribute('autofocus')) ?? candidates[0] ?? null
}

/** Moves focus to the first available focusable element in the active scope. */
export function focusFirstInScope(
  scope: ParentNode = getActiveScope(),
  applyFocus: (element: HTMLElement) => void = defaultFocusElement,
): boolean {
  const preferred = findFirstFocusable(scope)
  if (!preferred) return false
  applyFocus(preferred)
  return true
}

function scoreCandidate(
  origin: DOMRect,
  target: DOMRect,
  direction: SpatialDirection,
): number | null {
  const originCx = origin.left + origin.width / 2
  const originCy = origin.top + origin.height / 2
  const targetCx = target.left + target.width / 2
  const targetCy = target.top + target.height / 2

  const dx = targetCx - originCx
  const dy = targetCy - originCy

  let primary = 0
  let cross = 0
  let overlaps = false

  switch (direction) {
    case 'up':
      if (dy >= -4) return null
      primary = -dy
      cross = Math.abs(dx)
      overlaps = target.right > origin.left && target.left < origin.right
      break
    case 'down':
      if (dy <= 4) return null
      primary = dy
      cross = Math.abs(dx)
      overlaps = target.right > origin.left && target.left < origin.right
      break
    case 'left':
      if (dx >= -4) return null
      primary = -dx
      cross = Math.abs(dy)
      overlaps = target.bottom > origin.top && target.top < origin.bottom
      break
    case 'right':
      if (dx <= 4) return null
      primary = dx
      cross = Math.abs(dy)
      overlaps = target.bottom > origin.top && target.top < origin.bottom
      break
  }

  const crossWeight = overlaps ? 0.5 : 2.5
  return primary + cross * crossWeight
}

/** Finds the best spatial focus target from an origin element in the given direction. */
export function findNextSpatialCandidate(
  direction: SpatialDirection,
  origin: HTMLElement | null = document.activeElement instanceof HTMLElement ? document.activeElement : null,
): HTMLElement | null {
  const scope = getActiveScope()
  const candidates = getFocusableElements(scope)
  if (candidates.length === 0) return null

  if (!origin || !candidates.includes(origin)) {
    return findFirstFocusable(scope)
  }

  const originRect = origin.getBoundingClientRect()
  let best: HTMLElement | null = null
  let bestScore = Number.POSITIVE_INFINITY

  for (const candidate of candidates) {
    if (candidate === origin) continue
    const score = scoreCandidate(originRect, candidate.getBoundingClientRect(), direction)
    if (score !== null && score < bestScore) {
      bestScore = score
      best = candidate
    }
  }

  return best
}

/** Moves DOM focus spatially in the given cardinal direction within the active scope. */
export function moveSpatialFocus(
  direction: SpatialDirection,
  origin?: HTMLElement | null,
  applyFocus: (element: HTMLElement) => void = defaultFocusElement,
): boolean {
  const next = findNextSpatialCandidate(direction, origin)
  if (!next) return false
  applyFocus(next)
  return true
}

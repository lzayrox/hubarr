import {
  findFirstFocusable,
  findNextSpatialCandidate,
  type SpatialDirection,
} from './spatial'
import {
  InputProvider,
  type InputAction,
  type InputProviderCallbacks,
} from './types'

interface TizenTvInputDevice {
  registerKey?: (keyName: string) => void
  unregisterKey?: (keyName: string) => void
}

interface TizenApplication {
  exit?: () => void
}

interface TizenGlobal {
  tvinputdevice?: TizenTvInputDevice
  application?: {
    getCurrentApplication?: () => TizenApplication
  }
}

const TIZEN_REGISTER_KEYS = [
  'MediaPlayPause',
  'MediaPlay',
  'MediaPause',
  'MediaStop',
  'MediaRewind',
  'MediaFastForward',
  'ColorF0Red',
  'ColorF1Green',
  'ColorF2Yellow',
  'ColorF3Blue',
  'Info',
  'Menu',
] as const

const TIZEN_KEY_MAP: Readonly<Record<number, InputAction>> = {
  37: 'left',
  38: 'up',
  39: 'right',
  40: 'down',
  13: 'select',
  10009: 'back',
  10182: 'exit',
  65376: 'done',
  65385: 'cancel',
  10252: 'playPause',
  415: 'play',
  19: 'pause',
  413: 'stop',
  412: 'rewind',
  417: 'fastForward',
  10133: 'menu',
  18: 'menu',
}

function getTizenGlobal(): TizenGlobal | undefined {
  return (window as { tizen?: TizenGlobal }).tizen
}

function registerTizenKeys(): () => void {
  const inputDevice = getTizenGlobal()?.tvinputdevice
  if (!inputDevice?.registerKey) return () => undefined

  const registered: string[] = []
  for (const keyName of TIZEN_REGISTER_KEYS) {
    try {
      inputDevice.registerKey(keyName)
      registered.push(keyName)
    } catch {
      continue
    }
  }

  return () => {
    if (!inputDevice.unregisterKey) return
    for (const keyName of registered) {
      try {
        inputDevice.unregisterKey(keyName)
      } catch {
        continue
      }
    }
  }
}

function resolveAction(event: KeyboardEvent): InputAction | null {
  const mapped = TIZEN_KEY_MAP[event.keyCode]
  if (mapped) return mapped
  switch (event.key) {
    case 'ArrowLeft':
      return 'left'
    case 'ArrowRight':
      return 'right'
    case 'ArrowUp':
      return 'up'
    case 'ArrowDown':
      return 'down'
    case 'Enter':
      return 'select'
    case 'Escape':
      return 'back'
    default:
      return null
  }
}

function setHighlight(element: HTMLElement | null, active: boolean): void {
  if (!element) return
  const wrapper = element.closest<HTMLElement>('.input-wrap')
  if (active) {
    element.dataset.tvFocused = 'true'
    if (wrapper) wrapper.dataset.tvFocused = 'true'
    return
  }
  delete element.dataset.tvFocused
  if (wrapper) delete wrapper.dataset.tvFocused
}

function scrollIntoViewNearest(element: HTMLElement): void {
  if (typeof element.scrollIntoView === 'function') {
    element.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: 'auto' })
  }
}

/** Samsung Tizen Smart TV input adapter with explicit Enter-to-edit focus for text inputs. */
export class TizenInputProvider extends InputProvider {
  readonly usesSpatialNavigation = true
  readonly closesActiveViewOnBack = true

  private virtualFocused: HTMLElement | null = null
  private editingInput: HTMLElement | null = null
  private suppressFocusIn = false
  private routeFocusTimer: number | null = null

  exitApp(): void {
    getTizenGlobal()?.application?.getCurrentApplication?.().exit?.()
  }

  override focusInitial(): void {
    this.ensureInitialFocus()
  }

  override onRouteChanged(): void {
    if (this.routeFocusTimer !== null) {
      window.clearTimeout(this.routeFocusTimer)
    }
    this.routeFocusTimer = window.setTimeout(() => {
      this.routeFocusTimer = null
      this.ensureInitialFocus()
    }, 60)
  }

  private clearVirtualFocus(): void {
    if (this.virtualFocused) {
      setHighlight(this.virtualFocused, false)
      this.virtualFocused = null
    }
  }

  private applyRemoteFocus(element: HTMLElement): void {
    this.clearVirtualFocus()

    if (this.isTextEditing(element)) {
      const active = document.activeElement
      if (active instanceof HTMLElement && active !== document.body) {
        this.suppressFocusIn = true
        active.blur()
        this.suppressFocusIn = false
      }
      this.editingInput = null
      this.virtualFocused = element
      setHighlight(element, true)
      scrollIntoViewNearest(element)
      return
    }

    this.editingInput = null
    element.focus({ preventScroll: true })
    scrollIntoViewNearest(element)
  }

  private enterTextEditing(input: HTMLElement): void {
    this.clearVirtualFocus()
    this.editingInput = input
    this.suppressFocusIn = true
    input.focus({ preventScroll: true })
    this.suppressFocusIn = false
    scrollIntoViewNearest(input)
  }

  private exitTextEditing(input: HTMLElement, moveDirection?: SpatialDirection): void {
    this.editingInput = null
    this.suppressFocusIn = true
    input.blur()
    this.suppressFocusIn = false

    if (moveDirection) {
      const next = findNextSpatialCandidate(moveDirection, input)
      if (next) {
        this.applyRemoteFocus(next)
        return
      }
    }
    this.applyRemoteFocus(input)
  }

  private getCurrentOrigin(): HTMLElement | null {
    if (this.virtualFocused && document.body.contains(this.virtualFocused)) {
      return this.virtualFocused
    }
    const active = document.activeElement
    return active instanceof HTMLElement && active !== document.body ? active : null
  }

  private ensureInitialFocus(): void {
    const origin = this.getCurrentOrigin()
    if (origin) return
    const first = findFirstFocusable()
    if (first) {
      this.applyRemoteFocus(first)
    }
  }

  start(callbacks?: InputProviderCallbacks): () => void {
    document.documentElement.dataset.inputMode = 'remote'
    const unregisterKeys = registerTizenKeys()

    const handleFocusIn = (event: FocusEvent) => {
      if (this.suppressFocusIn) return
      const target = event.target
      if (!(target instanceof HTMLElement)) return
      if (!this.isTextEditing(target)) {
        this.clearVirtualFocus()
        return
      }
      if (this.editingInput === target) return
      this.suppressFocusIn = true
      target.blur()
      this.suppressFocusIn = false
      this.clearVirtualFocus()
      this.virtualFocused = target
      setHighlight(target, true)
    }

    const handleFocusOut = (event: FocusEvent) => {
      if (this.suppressFocusIn) return
      const target = event.target
      if (target instanceof HTMLElement && this.editingInput === target) {
        this.editingInput = null
        this.applyRemoteFocus(target)
      }
    }

    const handleKeyDown = (nativeEvent: KeyboardEvent) => {
      const action = resolveAction(nativeEvent)
      if (!action) return

      const handled = this.dispatch({
        action,
        repeat: nativeEvent.repeat,
        source: 'tizen',
      })
      if (handled) {
        nativeEvent.preventDefault()
        return
      }

      const editing = this.editingInput

      if (action === 'exit') {
        nativeEvent.preventDefault()
        callbacks?.onExit?.()
        return
      }

      if (action === 'done') {
        if (editing) {
          nativeEvent.preventDefault()
          this.exitTextEditing(editing, 'down')
        }
        return
      }

      if (action === 'cancel') {
        if (editing) {
          nativeEvent.preventDefault()
          this.exitTextEditing(editing)
        }
        return
      }

      if (action === 'back') {
        if (editing) {
          nativeEvent.preventDefault()
          this.exitTextEditing(editing)
          return
        }
        nativeEvent.preventDefault()
        callbacks?.onBack?.()
        return
      }

      if (action === 'up' || action === 'down') {
        nativeEvent.preventDefault()
        if (editing) {
          this.exitTextEditing(editing, action)
          return
        }
        const origin = this.getCurrentOrigin()
        const next = findNextSpatialCandidate(action, origin)
        if (next) this.applyRemoteFocus(next)
        return
      }

      if (action === 'left' || action === 'right') {
        if (editing) {
          return
        }
        nativeEvent.preventDefault()
        const origin = this.getCurrentOrigin()
        const next = findNextSpatialCandidate(action, origin)
        if (next) this.applyRemoteFocus(next)
        return
      }

      if (action === 'select') {
        if (editing) {
          nativeEvent.preventDefault()
          this.exitTextEditing(editing, 'down')
          return
        }

        if (this.virtualFocused && this.isTextEditing(this.virtualFocused)) {
          nativeEvent.preventDefault()
          this.enterTextEditing(this.virtualFocused)
          return
        }

        const origin = this.getCurrentOrigin()
        if (!origin) {
          nativeEvent.preventDefault()
          this.ensureInitialFocus()
          return
        }

        if (this.isTextEditing(origin)) {
          nativeEvent.preventDefault()
          this.enterTextEditing(origin)
          return
        }

        if (origin.tagName !== 'BUTTON' && origin.tagName !== 'A') {
          nativeEvent.preventDefault()
          origin.click()
        }
      }
    }

    document.addEventListener('focusin', handleFocusIn, true)
    document.addEventListener('focusout', handleFocusOut, true)
    window.addEventListener('keydown', handleKeyDown)
    window.setTimeout(() => this.ensureInitialFocus(), 80)

    return () => {
      if (this.routeFocusTimer !== null) {
        window.clearTimeout(this.routeFocusTimer)
        this.routeFocusTimer = null
      }
      document.removeEventListener('focusin', handleFocusIn, true)
      document.removeEventListener('focusout', handleFocusOut, true)
      window.removeEventListener('keydown', handleKeyDown)
      this.clearVirtualFocus()
      this.editingInput = null
      unregisterKeys()
      delete document.documentElement.dataset.inputMode
    }
  }
}

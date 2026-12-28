/** High-level navigation and media control actions emitted by an input provider. */
export type InputAction =
  | 'up'
  | 'down'
  | 'left'
  | 'right'
  | 'select'
  | 'back'
  | 'exit'
  | 'done'
  | 'cancel'
  | 'playPause'
  | 'play'
  | 'pause'
  | 'stop'
  | 'rewind'
  | 'fastForward'
  | 'toggleMute'
  | 'toggleFullscreen'
  | 'menu'

export type InputSource = 'tizen' | 'keyboard'

/** Normalized input event dispatched across platform control adapters. */
export interface NormalizedInputEvent {
  readonly action: InputAction
  readonly repeat: boolean
  readonly source: InputSource
}

export type InputHandler = (event: NormalizedInputEvent) => boolean | void

export interface InputProviderCallbacks {
  onBack?: () => void
  onExit?: () => void
}

/** Abstract contract for platform input handling (Tizen remote vs desktop/web keyboard & mouse). */
export abstract class InputProvider {
  abstract readonly usesSpatialNavigation: boolean
  abstract readonly closesActiveViewOnBack: boolean

  protected readonly handlers = new Set<InputHandler>()

  /** Starts listening for platform input events and returns a teardown callback. */
  abstract start(callbacks?: InputProviderCallbacks): () => void

  /** Exits the host application when supported by the target runtime. */
  abstract exitApp(): void

  /** Focuses the initial interactive element in the active view when required by the platform. */
  focusInitial(): void {
    return
  }

  /** Hook invoked after route transitions so platforms with spatial focus can re-anchor. */
  onRouteChanged(): void {
    return
  }

  /** Subscribes a view-level handler invoked before default navigation behavior. */
  subscribe(handler: InputHandler): () => void {
    this.handlers.add(handler)
    return () => {
      this.handlers.delete(handler)
    }
  }

  /** Returns true when the given element is an editable text field. */
  isTextEditing(target: EventTarget | null = document.activeElement): boolean {
    if (!(target instanceof HTMLElement)) return false
    const tag = target.tagName
    if (tag === 'TEXTAREA') return true
    if (tag === 'INPUT') {
      const input = target as HTMLInputElement
      const nonTextTypes = ['button', 'checkbox', 'radio', 'submit', 'reset', 'range', 'file']
      return !nonTextTypes.includes(input.type)
    }
    return target.isContentEditable
  }

  protected dispatch(event: NormalizedInputEvent): boolean {
    const ordered = Array.from(this.handlers).reverse()
    for (const handler of ordered) {
      if (handler(event) === true) {
        return true
      }
    }
    return false
  }
}

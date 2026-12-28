import {
  InputProvider,
  type InputAction,
  type InputProviderCallbacks,
} from './types'

function resolveKeyboardAction(event: KeyboardEvent): InputAction | null {
  if (event.ctrlKey || event.metaKey || event.altKey) {
    return null
  }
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
    case ' ':
    case 'k':
    case 'K':
      return 'playPause'
    case 'm':
    case 'M':
      return 'toggleMute'
    case 'f':
    case 'F':
      return 'toggleFullscreen'
    case 'MediaPlayPause':
      return 'playPause'
    case 'MediaPlay':
      return 'play'
    case 'MediaPause':
      return 'pause'
    case 'MediaStop':
      return 'stop'
    case 'MediaTrackPrevious':
    case 'MediaRewind':
      return 'rewind'
    case 'MediaTrackNext':
    case 'MediaFastForward':
      return 'fastForward'
    default:
      return null
  }
}

/** Desktop and web input adapter preserving native mouse, hover, and keyboard ergonomics. */
export class WebInputProvider extends InputProvider {
  readonly usesSpatialNavigation = false
  readonly closesActiveViewOnBack = false

  exitApp(): void {
    return
  }

  start(_callbacks?: InputProviderCallbacks): () => void {
    document.documentElement.dataset.inputMode = 'pointer'

    const handleKeyDown = (nativeEvent: KeyboardEvent) => {
      const action = resolveKeyboardAction(nativeEvent)
      if (!action) return
      if (action !== 'back' && this.isTextEditing(nativeEvent.target)) return

      const handled = this.dispatch({
        action,
        repeat: nativeEvent.repeat,
        source: 'keyboard',
      })
      if (handled) {
        nativeEvent.preventDefault()
      }
    }

    window.addEventListener('keydown', handleKeyDown)
    return () => {
      window.removeEventListener('keydown', handleKeyDown)
      delete document.documentElement.dataset.inputMode
    }
  }
}

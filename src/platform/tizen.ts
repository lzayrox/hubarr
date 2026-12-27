import type { PlatformAdapter } from './types'

const TIZEN_BACK_KEY_CODE = 10009

/** Samsung Tizen Smart TV adapter tuned for remote-control navigation and hardware playback. */
export const tizenPlatform: PlatformAdapter = {
  target: 'tizen',
  capabilities: {
    supportsHover: false,
    supportsServerSettings: true,
    supportsFullscreenToggle: false,
    supportsPiP: false,
    supportsAssWasm: false,
    supportsExternalLinks: false,
    requiresSpatialFocus: true,
  },
  attachInputListeners(onBack?: () => void): () => void {
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.keyCode === TIZEN_BACK_KEY_CODE || event.key === 'Escape') {
        event.preventDefault()
        onBack?.()
      }
    }
    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  },
}

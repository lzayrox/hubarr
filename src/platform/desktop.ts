import type { PlatformAdapter } from './types'

/** Desktop Tauri platform adapter connecting to a configurable remote hubarr server. */
export const desktopPlatform: PlatformAdapter = {
  target: 'desktop',
  capabilities: {
    supportsHover: true,
    supportsServerSettings: true,
    supportsFullscreenToggle: true,
    supportsPiP: false,
    supportsAssWasm: true,
    supportsExternalLinks: true,
    requiresSpatialFocus: false,
  },
}

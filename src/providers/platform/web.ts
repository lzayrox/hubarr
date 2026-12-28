import type { PlatformAdapter } from './types'

/** Browser platform adapter served by the hubarr container over same-origin HTTP. */
export const webPlatform: PlatformAdapter = {
  target: 'web',
  capabilities: {
    supportsHover: true,
    supportsServerSettings: false,
    supportsFullscreenToggle: true,
    supportsPiP: true,
    supportsAssWasm: true,
    supportsExternalLinks: true,
    requiresSpatialFocus: false,
  },
}

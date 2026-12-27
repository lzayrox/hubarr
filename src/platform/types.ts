/** Supported build and runtime targets sharing the hubarr frontend. */
export type PlatformTarget = 'web' | 'desktop' | 'tizen'

/** Feature flags driving conditional UI controls and interaction styles per target. */
export interface PlatformCapabilities {
  supportsHover: boolean
  supportsServerSettings: boolean
  supportsFullscreenToggle: boolean
  supportsPiP: boolean
  supportsAssWasm: boolean
  supportsExternalLinks: boolean
  requiresSpatialFocus: boolean
}

/** Platform adapter exposing runtime capabilities and optional input wiring. */
export interface PlatformAdapter {
  readonly target: PlatformTarget
  readonly capabilities: PlatformCapabilities
  attachInputListeners?(onBack?: () => void): () => void
}

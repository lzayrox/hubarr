import { desktopPlatform } from './desktop'
import { tizenPlatform } from './tizen'
import type { PlatformAdapter, PlatformTarget } from './types'
import { webPlatform } from './web'

const VALID_TARGETS: ReadonlySet<string> = new Set<PlatformTarget>(['web', 'desktop', 'tizen'])

/** Returns true when executing inside a Tauri or QtWebEngine desktop host. */
export function isDesktopRuntime(): boolean {
  if (typeof window === 'undefined') return false
  return '__TAURI_INTERNALS__' in window || '__HUBARR_QT__' in window || 'qt' in window
}

/** Returns true when executing inside a Samsung Tizen TV runtime. */
export function isTizenRuntime(): boolean {
  return typeof window !== 'undefined' && ('tizen' in window || 'webapis' in window)
}

/** Resolves the active platform target from `VITE_TARGET` or runtime globals. */
export function resolvePlatformTarget(): PlatformTarget {
  const configured = import.meta.env.VITE_TARGET?.trim().toLowerCase()
  if (configured && VALID_TARGETS.has(configured)) {
    return configured as PlatformTarget
  }
  if (isDesktopRuntime()) return 'desktop'
  if (isTizenRuntime()) return 'tizen'
  return 'web'
}

/** Selects the matching platform adapter for the resolved target. */
export function createPlatformAdapter(target: PlatformTarget = resolvePlatformTarget()): PlatformAdapter {
  switch (target) {
    case 'desktop':
      return desktopPlatform
    case 'tizen':
      return tizenPlatform
    default:
      return webPlatform
  }
}

export const platform: PlatformAdapter = createPlatformAdapter()

export type { PlatformAdapter, PlatformCapabilities, PlatformTarget } from './types'

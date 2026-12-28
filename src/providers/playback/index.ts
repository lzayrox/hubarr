import { isDesktopRuntime, platform } from '../platform'
import { DesktopPlaybackProvider } from './desktop'
import type { PlaybackProvider } from './provider'
import { TizenPlaybackProvider } from './tizen'
import { WebPlaybackProvider } from './web'

/** Instantiates the playback provider matching the current runtime environment. */
export function createPlaybackProvider(): PlaybackProvider {
  if (platform.target === 'tizen') {
    return new TizenPlaybackProvider()
  }
  if (isDesktopRuntime()) {
    return new DesktopPlaybackProvider()
  }
  return new WebPlaybackProvider()
}

export const playbackProvider = createPlaybackProvider()

export { isDesktopRuntime } from '../platform'
export { DesktopPlaybackProvider } from './desktop'
export { PlaybackProvider, type PlaybackTarget } from './provider'
export { TizenPlaybackProvider } from './tizen'
export { WebPlaybackProvider } from './web'

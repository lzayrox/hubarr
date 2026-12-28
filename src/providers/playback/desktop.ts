import { appState } from '../../state'
import { PlaybackProvider, type PlaybackTarget } from './provider'

/** Desktop Tauri playback adapter using the embedded hls.js player until native mpv is wired. */
export class DesktopPlaybackProvider extends PlaybackProvider {
  readonly kind = 'desktop' as const

  override canPlayEmbedded(): boolean {
    return true
  }

  play(target: PlaybackTarget): Promise<void> {
    return appState.playback.open(target)
  }
}

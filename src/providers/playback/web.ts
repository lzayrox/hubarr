import { appState } from '../../state'
import { PlaybackProvider, type PlaybackTarget } from './provider'

/** Web browser playback adapter backed by the embedded hls.js player. */
export class WebPlaybackProvider extends PlaybackProvider {
  readonly kind = 'web' as const

  override canPlayEmbedded(): boolean {
    return true
  }

  play(target: PlaybackTarget): Promise<void> {
    return appState.playback.open(target)
  }
}

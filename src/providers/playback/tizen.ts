import { appState } from '../../state'
import { PlaybackProvider, type PlaybackTarget } from './provider'

/** Samsung Tizen Smart TV playback adapter backed by native `webapis.avplay`. */
export class TizenPlaybackProvider extends PlaybackProvider {
  readonly kind = 'tizen' as const

  override canPlayEmbedded(): boolean {
    return true
  }

  play(target: PlaybackTarget): Promise<void> {
    return appState.playback.open(target)
  }
}

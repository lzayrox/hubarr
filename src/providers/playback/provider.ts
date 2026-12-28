import type { MediaType } from '../../api'

export interface PlaybackTarget {
  jellyfinId: string
  title: string
  mediaType: MediaType
  tmdbId?: number
  episodeId?: string
  audioStreamIndex?: number
  maxBitrate?: number
}

/** Abstract contract implemented per runtime target (web browser vs desktop Tauri client). */
export abstract class PlaybackProvider {
  abstract readonly kind: 'web' | 'desktop' | 'tizen'

  abstract play(target: PlaybackTarget): Promise<void> | void

  canPlayEmbedded(): boolean {
    return false
  }
}

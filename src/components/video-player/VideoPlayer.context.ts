import { inject, type InjectionKey } from 'vue'
import type { useVideoPlayer } from './VideoPlayer.controller'

export type VideoPlayerContext = ReturnType<typeof useVideoPlayer>

export const VIDEO_PLAYER_KEY: InjectionKey<VideoPlayerContext> = Symbol('video-player')

export function useVideoPlayerContext(): VideoPlayerContext {
  const ctx = inject(VIDEO_PLAYER_KEY)
  if (!ctx) {
    throw new Error('useVideoPlayerContext must be used inside VideoPlayer')
  }
  return ctx
}

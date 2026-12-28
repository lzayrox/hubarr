import { getApiBaseUrl, getAuthorizationHeader, request } from './http'
import type { PlaybackInfo, PlaybackOptions, PlaybackProgressPayload, ResumeItem } from './types'

export const playbackApi = {
  info: (mediaId: string, options?: PlaybackOptions) => {
    const params = new URLSearchParams()
    if (options?.episodeId) params.set('episode_id', options.episodeId)
    if (options?.audioStreamIndex !== undefined) {
      params.set('audio_stream_index', String(options.audioStreamIndex))
    }
    if (options?.maxBitrate !== undefined) {
      params.set('max_bitrate', String(options.maxBitrate))
    }
    const query = params.toString()
    return request<PlaybackInfo>(
      `/api/v1/playback/${encodeURIComponent(mediaId)}${query ? `?${query}` : ''}`,
    )
  },

  resume: () => request<ResumeItem[]>('/api/v1/playback/resume'),

  progress: (payload: PlaybackProgressPayload) =>
    fetch(`${getApiBaseUrl()}/api/v1/playback/progress`, {
      method: 'POST',
      credentials: 'same-origin',
      keepalive: payload.event === 'stopped',
      headers: {
        'Content-Type': 'application/json',
        ...getAuthorizationHeader(),
      },
      body: JSON.stringify(payload),
    }).catch(() => undefined),

  stopSession: (sessionId: string) =>
    fetch(`${getApiBaseUrl()}/api/v1/playback/session/${encodeURIComponent(sessionId)}`, {
      method: 'DELETE',
      credentials: 'same-origin',
      keepalive: true,
      headers: getAuthorizationHeader(),
    }).catch(() => undefined),
}

import { appendMediaToken, getApiBaseUrl } from './http'

/** Returns the proxied image URL for a library media item. */
export function mediaImageUrl(mediaId: string, kind: 'primary' | 'backdrop' = 'primary'): string {
  return appendMediaToken(`${getApiBaseUrl()}/api/v1/images/jellyfin/${encodeURIComponent(mediaId)}/${kind}`)
}

/** Returns the proxied WebVTT subtitle URL for a media source stream index. */
export function mediaSubtitleUrl(
  mediaId: string,
  sourceId: string,
  streamIndex: number,
): string {
  return appendMediaToken(
    `${getApiBaseUrl()}/api/v1/subtitles/jellyfin/${encodeURIComponent(mediaId)}/${encodeURIComponent(sourceId)}/${streamIndex}.vtt`,
  )
}

/** Returns the proxied raw ASS/SSA subtitle URL for `jassub` styled rendering. */
export function mediaSubtitleAssUrl(
  mediaId: string,
  sourceId: string,
  streamIndex: number,
): string {
  return appendMediaToken(
    `${getApiBaseUrl()}/api/v1/subtitles/jellyfin/${encodeURIComponent(mediaId)}/${encodeURIComponent(sourceId)}/${streamIndex}/raw`,
  )
}

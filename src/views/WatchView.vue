<script setup lang="ts">
import { onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api, type MediaType, type PlaybackInfo, type PlaybackProgressEvent } from '../api'
import VideoPlayer from '../components/video-player/VideoPlayer.vue'
import { playbackProvider } from '../providers/playback'
import { appState } from '../state'

const route = useRoute()
const router = useRouter()

const resolving = ref(false)
const resolveError = ref<string | null>(null)
const currentJellyfinId = ref<string | null>(null)
const currentTitle = ref<string>('Player')
const currentMediaType = ref<MediaType>('movie')
const currentTmdbId = ref<number | undefined>(undefined)

let resolveVersion = 0

async function loadTarget(rawType: string, rawId: string, rawEpisodeId?: string) {
  const version = ++resolveVersion
  resolving.value = true
  resolveError.value = null

  const tmdbId = Number(rawId)
  if (!Number.isFinite(tmdbId)) {
    resolveError.value = 'Invalid media identifier'
    resolving.value = false
    return
  }

  const mediaType: MediaType = rawType === 'tv' ? 'series' : 'movie'
  currentMediaType.value = mediaType
  currentTmdbId.value = tmdbId

  if (!appState.library.items.length) {
    await appState.library.load()
    if (version !== resolveVersion) return
  }

  const match = appState.library.items.find(
    (item) => item.media_type === mediaType && item.tmdb_id === tmdbId && item.jellyfin_id,
  )

  let jellyfinId = match?.jellyfin_id ?? null
  let title = match?.title ?? null

  if (!jellyfinId) {
    const details = await appState.catalog.loadDetails(mediaType, tmdbId)
    if (version !== resolveVersion) return
    jellyfinId = details?.jellyfin_id ?? null
    title = details?.details.item.title ?? null
  }

  if (!jellyfinId) {
    resolveError.value = 'This title is not available in your library'
    resolving.value = false
    return
  }

  currentJellyfinId.value = jellyfinId
  currentTitle.value = title ?? 'Playing'
  resolving.value = false

  await playbackProvider.play({
    jellyfinId,
    title: currentTitle.value,
    mediaType,
    tmdbId,
    episodeId: rawEpisodeId,
  })
}

function reloadCurrentStream(overrides: { audioStreamIndex?: number; maxBitrate?: number }) {
  const info = appState.playback.info
  const jellyfinId = currentJellyfinId.value
  if (!info || !jellyfinId) return

  const episodeId =
    currentMediaType.value === 'series' ? info.jellyfin_id : undefined

  void appState.playback.open(
    {
      jellyfinId,
      title: info.title ?? currentTitle.value,
      mediaType: currentMediaType.value,
      tmdbId: currentTmdbId.value,
      episodeId,
      audioStreamIndex:
        overrides.audioStreamIndex ?? info.selected_audio_index ?? undefined,
      maxBitrate: overrides.maxBitrate ?? info.max_bitrate,
    },
    true,
  )
}

function handleSelectEpisode(episodeId: string) {
  void router.replace({
    name: 'watch',
    params: route.params,
    query: { ep: episodeId },
  })
}

function handleNextEpisode() {
  const nextId = appState.playback.info?.next_episode_id
  if (!nextId) return
  handleSelectEpisode(nextId)
}

function handleToggleAutoplay(next: boolean) {
  appState.playback.setAutoplayNext(next)
}

function handleVolumeChange(volume: number, muted: boolean) {
  appState.playback.setVolume(volume, muted)
}

function handleSpeedChange(rate: number) {
  appState.playback.setPlaybackRate(rate)
}

function handlePlaybackProgress(payload: {
  info: PlaybackInfo
  event: PlaybackProgressEvent
  positionSeconds: number
  isPaused: boolean
}) {
  void api.playback.progress({
    item_id: payload.info.jellyfin_id,
    media_source_id: payload.info.media_source_id,
    play_session_id: payload.info.play_session_id,
    position_seconds: payload.positionSeconds,
    is_paused: payload.isPaused,
    event: payload.event,
  })
}

function handleClose() {
  if (window.history.state?.back) {
    router.back()
    return
  }
  void router.push({ name: 'discover' })
}

watch(
  () => [route.params.type, route.params.id, route.query.ep] as const,
  ([rawType, rawId, rawEp]) => {
    const episodeId = typeof rawEp === 'string' && rawEp.length > 0 ? rawEp : undefined
    void loadTarget(String(rawType ?? ''), String(rawId ?? ''), episodeId)
  },
  { immediate: true },
)

onUnmounted(() => {
  resolveVersion += 1
  appState.playback.close()
})
</script>

<template>
  <VideoPlayer
    :title="appState.playback.info?.title ?? appState.playback.target?.title ?? currentTitle"
    :info="appState.playback.info"
    :loading="resolving || appState.playback.loading"
    :error="resolveError ?? appState.playback.error"
    :autoplay-next="appState.playback.autoplayNext"
    :initial-volume="appState.playback.volume"
    :initial-muted="appState.playback.muted"
    :initial-playback-rate="appState.playback.playbackRate"
    @close="handleClose"
    @next-episode="handleNextEpisode"
    @select-episode="handleSelectEpisode"
    @select-audio="(index) => reloadCurrentStream({ audioStreamIndex: index })"
    @select-quality="(bitrate) => reloadCurrentStream({ maxBitrate: bitrate })"
    @toggle-autoplay="handleToggleAutoplay"
    @volume-change="handleVolumeChange"
    @speed-change="handleSpeedChange"
    @progress="handlePlaybackProgress"
  />
</template>

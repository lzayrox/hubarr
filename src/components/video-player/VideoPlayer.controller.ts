import Hls from 'hls.js'
import type JASSUB from 'jassub'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import {
  getApiBaseUrl,
  getAuthHeaders,
  mediaSubtitleAssUrl,
  mediaSubtitleUrl,
  resolveApiUrl,
  type AudioTrack,
  type EpisodeDescriptor,
  type PlaybackInfo,
  type PlaybackProgressEvent,
  type SubtitleTrack,
} from '../../api'
import {
  hasNativeMpv,
  isDockedNativeMpv,
  listenMpvActivity,
  listenMpvState,
  mpvLoad,
  mpvSeek,
  mpvSetAudioTrack,
  mpvSetControlsHeight,
  mpvSetMuted,
  mpvSetPaused,
  mpvSetSpeed,
  mpvSetSubtitleTrack,
  mpvSetVolume,
  mpvStop,
  mpvToggleFullscreen,
  type MpvStateSnapshot,
  type MpvTrackInfo,
} from '../../providers/playback/native-mpv'
import { inputProvider } from '../../providers/input'
import { uiState } from '../../state'
import { platform } from '../../providers/platform'
import {
  avplayLoad,
  avplaySeek,
  avplaySetAudioTrack,
  avplaySetPaused,
  avplaySetSpeed,
  avplaySetSubtitleTrack,
  avplayStop,
  hasTizenAvplay,
  type AvplayStateSnapshot,
  type AvplayTrackInfo,
} from '../../providers/playback/tizen-avplay'

export type ActiveMenu = 'episodes' | 'tracks' | 'speed' | 'settings' | null
export type PlaybackEngine = 'mpv' | 'avplay' | 'hls'

export interface QualityOption {
  label: string
  description: string
  bitrate: number
  icon: 'high' | 'medium' | 'low'
}

export const SPEED_OPTIONS = [0.5, 0.75, 1, 1.25, 1.5, 2]

export const QUALITY_OPTIONS: QualityOption[] = [
  {
    label: 'Highest Available',
    description: 'Streams at the highest quality available.',
    bitrate: 120_000_000,
    icon: 'high',
  },
  {
    label: 'Moderate',
    description: 'Use less data by streaming at a standard quality.',
    bitrate: 8_000_000,
    icon: 'medium',
  },
  {
    label: 'Data Saver',
    description: 'Uses the least amount of data. Good for slower connections.',
    bitrate: 3_000_000,
    icon: 'low',
  },
]

export interface VideoPlayerProps {
  title: string | null
  info: PlaybackInfo | null
  loading?: boolean
  error?: string | null
  autoplayNext?: boolean
  initialVolume?: number
  initialMuted?: boolean
  initialPlaybackRate?: number
}

export type VideoPlayerEmit = {
  (e: 'close'): void
  (e: 'nextEpisode'): void
  (e: 'selectEpisode', episodeId: string): void
  (e: 'selectAudio', index: number): void
  (e: 'selectQuality', bitrate: number): void
  (e: 'toggleAutoplay', enabled: boolean): void
  (e: 'volumeChange', volume: number, muted: boolean): void
  (e: 'speedChange', rate: number): void
  (
    e: 'progress',
    payload: {
      info: PlaybackInfo
      event: PlaybackProgressEvent
      positionSeconds: number
      isPaused: boolean
    },
  ): void
}

/** Controller composable managing VideoPlayer engines (libmpv, AVPlay, hls.js, jassub), menus, and controls. */
export function useVideoPlayer(props: VideoPlayerProps, emit: VideoPlayerEmit) {

const playerRef = ref<HTMLElement | null>(null)
const videoRef = ref<HTMLVideoElement | null>(null)
const seekBarRef = ref<HTMLElement | null>(null)
const menusContainerRef = ref<HTMLElement | null>(null)

const playerError = ref<string | null>(null)
const isPlaying = ref(false)
const isBuffering = ref(false)
const currentTime = ref(0)
const duration = ref(0)
const bufferedEnd = ref(0)
const volume = ref(props.initialVolume ?? 1)
const isMuted = ref(props.initialMuted ?? false)
const isFullscreen = ref(false)
const playbackRate = ref(props.initialPlaybackRate ?? 1)
const selectedSubtitleIndex = ref<number | null>(null)

const controlsVisible = ref(true)
const hoveringControls = ref(false)
const isScrubbing = ref(false)
const hoverRatio = ref<number | null>(null)
const PLAYER_MENU_MAP: Record<Exclude<ActiveMenu, null>, 'player-episodes' | 'player-tracks' | 'player-speed' | 'player-settings'> = {
  episodes: 'player-episodes',
  tracks: 'player-tracks',
  speed: 'player-speed',
  settings: 'player-settings',
}

const activeMenu = computed<ActiveMenu>(() => {
  switch (uiState.menu.active?.kind) {
    case 'player-episodes':
      return 'episodes'
    case 'player-tracks':
      return 'tracks'
    case 'player-speed':
      return 'speed'
    case 'player-settings':
      return 'settings'
    default:
      return null
  }
})

const usingNativeMpv = hasNativeMpv()
const usingDockedMpv = isDockedNativeMpv()
const usingTizenAvplay = hasTizenAvplay()
const mpvTracks = ref<MpvTrackInfo[]>([])
const mpvActiveAudioId = ref<number | null>(null)
const avplayTracks = ref<AvplayTrackInfo[]>([])
const avplayActiveAudioId = ref<number | null>(null)
const avplaySubtitleText = ref<string | null>(null)

let hls: Hls | null = null
let jassub: JASSUB | null = null
let mpvUnlisten: (() => void) | null = null
let mpvActivityUnlisten: (() => void) | null = null
let inputUnsubscribe: (() => void) | null = null
let mpvEndedHandled = false
let avplayEndedHandled = false
let subtitleApplyVersion = 0
let hideTimer: number | null = null
let clickTimer: number | null = null
let pendingResumeTime: number | null = null
let lastLoadedStreamUrl: string | null = null
let hasReportedStart = false
let lastProgressReportMs = 0
let activeSessionInfo: PlaybackInfo | null = null

function emitProgress(event: PlaybackProgressEvent, isPaused: boolean, positionSeconds?: number) {
  const target = activeSessionInfo ?? props.info
  if (!target) return
  const pos = positionSeconds ?? currentTime.value
  lastProgressReportMs = Date.now()
  if (event === 'started') hasReportedStart = true
  emit('progress', {
    info: target,
    event,
    positionSeconds: Number.isFinite(pos) && pos > 0 ? pos : 0,
    isPaused,
  })
}

const effectiveDuration = computed(() =>
  duration.value > 0 ? duration.value : (props.info?.duration_seconds ?? 0),
)

const playedPercent = computed(() => {
  if (effectiveDuration.value <= 0) return 0
  return Math.min(100, Math.max(0, (currentTime.value / effectiveDuration.value) * 100))
})

const bufferedPercent = computed(() => {
  if (effectiveDuration.value <= 0) return 0
  return Math.min(100, Math.max(0, (bufferedEnd.value / effectiveDuration.value) * 100))
})

const hoverTime = computed(() => {
  if (hoverRatio.value === null || effectiveDuration.value <= 0) return null
  return hoverRatio.value * effectiveDuration.value
})

const hoverPercent = computed(() =>
  hoverRatio.value === null ? 0 : hoverRatio.value * 100,
)

const showControls = computed(
  () =>
    controlsVisible.value ||
    !isPlaying.value ||
    hoveringControls.value ||
    isScrubbing.value ||
    activeMenu.value !== null ||
    Boolean(props.loading || props.error || playerError.value),
)

const effectiveVolume = computed(() => (isMuted.value ? 0 : volume.value))

const textSubtitles = computed<SubtitleTrack[]>(() => {
  if (usingNativeMpv) {
    return mpvTracks.value
      .filter((track) => track.kind === 'sub')
      .map((track) => ({
        index: track.id,
        language: track.lang,
        title: track.title,
        codec: track.codec,
        is_default: track.selected,
        is_forced: false,
        is_text: true,
      }))
  }
  if (usingTizenAvplay) {
    return avplayTracks.value
      .filter((track) => track.kind === 'sub')
      .map((track) => ({
        index: track.id,
        language: track.lang,
        title: track.title,
        codec: track.codec,
        is_default: track.selected,
        is_forced: false,
        is_text: true,
      }))
  }
  return (props.info?.subtitle_tracks ?? []).filter((track) => track.is_text)
})

const audioTracks = computed<AudioTrack[]>(() => {
  if (usingNativeMpv) {
    return mpvTracks.value
      .filter((track) => track.kind === 'audio')
      .map((track) => ({
        index: track.id,
        language: track.lang,
        title: track.title,
        codec: track.codec,
        channels: null,
        is_default: track.selected,
      }))
  }
  if (usingTizenAvplay) {
    return avplayTracks.value
      .filter((track) => track.kind === 'audio')
      .map((track) => ({
        index: track.id,
        language: track.lang,
        title: track.title,
        codec: track.codec,
        channels: null,
        is_default: track.selected,
      }))
  }
  return props.info?.audio_tracks ?? []
})

const activeAudioIndex = computed<number | null>(() => {
  if (usingNativeMpv) return mpvActiveAudioId.value
  if (usingTizenAvplay) return avplayActiveAudioId.value
  return props.info?.selected_audio_index ?? null
})

const episodes = computed<EpisodeDescriptor[]>(() => props.info?.episodes ?? [])

const hasEpisodesList = computed(() => episodes.value.length > 1)

const hasNextEpisode = computed(() => Boolean(props.info?.next_episode_id))

const activeQualityBitrate = computed(() => props.info?.max_bitrate ?? 120_000_000)

function isAssTrack(track: SubtitleTrack): boolean {
  const codec = (track.codec ?? '').toLowerCase()
  return codec === 'ass' || codec === 'ssa'
}

function formatTrackLabel(track: { title: string | null; language: string | null; index: number }): string {
  if (track.title && track.title.trim()) return track.title
  if (track.language && track.language.trim()) return track.language.toUpperCase()
  return `Track ${track.index}`
}

function formatEpisodeLabel(ep: EpisodeDescriptor): string {
  const code =
    ep.season_number != null && ep.episode_number != null
      ? `S${String(ep.season_number).padStart(2, '0')}E${String(ep.episode_number).padStart(2, '0')}`
      : ''
  if (code && ep.name) return `${code} · ${ep.name}`
  return code || ep.name || 'Episode'
}

function subtitleUrl(track: SubtitleTrack): string {
  const info = props.info
  if (!info) return ''
  return mediaSubtitleUrl(info.jellyfin_id, info.media_source_id, track.index)
}

function formatTime(totalSeconds: number): string {
  if (!Number.isFinite(totalSeconds) || totalSeconds < 0) return '0:00'
  const rounded = Math.floor(totalSeconds)
  const hours = Math.floor(rounded / 3600)
  const minutes = Math.floor((rounded % 3600) / 60)
  const seconds = rounded % 60
  const paddedSeconds = String(seconds).padStart(2, '0')
  if (hours > 0) {
    return `${hours}:${String(minutes).padStart(2, '0')}:${paddedSeconds}`
  }
  return `${minutes}:${paddedSeconds}`
}

function formatSpeed(rate: number): string {
  return `${rate}x`
}

function clearHideTimer() {
  if (hideTimer !== null) {
    window.clearTimeout(hideTimer)
    hideTimer = null
  }
}

function revealControls() {
  controlsVisible.value = true
  clearHideTimer()
  if (
    isPlaying.value &&
    !hoveringControls.value &&
    !isScrubbing.value &&
    activeMenu.value === null
  ) {
    hideTimer = window.setTimeout(() => {
      controlsVisible.value = false
    }, 2800)
  }
}

function toggleMenu(menu: Exclude<ActiveMenu, null>) {
  uiState.menu.toggle(PLAYER_MENU_MAP[menu])
  revealControls()
}

function closeMenus() {
  if (activeMenu.value !== null) {
    uiState.menu.close()
  }
  revealControls()
}

function setNativeSubtitleMode(activeIndex: number | null) {
  const video = videoRef.value
  if (!video) return
  const tracks = textSubtitles.value
  const list = video.textTracks
  for (let i = 0; i < list.length; i += 1) {
    const track = tracks[i]
    list[i].mode = track && activeIndex === track.index ? 'showing' : 'disabled'
  }
}

function destroyJassub() {
  if (jassub) {
    const instance = jassub
    jassub = null
    void instance.destroy().catch(() => undefined)
  }
}

async function applySubtitleSelection() {
  const version = ++subtitleApplyVersion
  destroyJassub()

  const video = videoRef.value
  const info = props.info
  if (!video || !info) return

  const activeTrack = textSubtitles.value.find(
    (track) => track.index === selectedSubtitleIndex.value,
  )

  if (!activeTrack) {
    setNativeSubtitleMode(null)
    return
  }

  if (isAssTrack(activeTrack)) {
    if (!platform.capabilities.supportsAssWasm) {
      setNativeSubtitleMode(activeTrack.index)
      return
    }
    setNativeSubtitleMode(null)
    try {
      const assUrl = mediaSubtitleAssUrl(info.jellyfin_id, info.media_source_id, activeTrack.index)
      const probe = await fetch(assUrl, { method: 'HEAD' }).catch(() => null)
      if (version !== subtitleApplyVersion) return
      if (!probe || !probe.ok) {
        setNativeSubtitleMode(activeTrack.index)
        return
      }
      const { default: JassubRenderer } = await import('jassub')
      if (version !== subtitleApplyVersion) return
      jassub = new JassubRenderer({
        video,
        subUrl: assUrl,
        queryFonts: 'local',
      })
      return
    } catch {
      if (version === subtitleApplyVersion) {
        setNativeSubtitleMode(activeTrack.index)
      }
      return
    }
  }

  setNativeSubtitleMode(activeTrack.index)
}

function selectSubtitle(index: number | null) {
  selectedSubtitleIndex.value = index
  if (usingNativeMpv) {
    void mpvSetSubtitleTrack(index)
    revealControls()
    return
  }
  if (usingTizenAvplay) {
    avplaySetSubtitleTrack(index)
    revealControls()
    return
  }
  void applySubtitleSelection()
  revealControls()
}

function selectEpisode(episodeId: string) {
  if (props.info?.jellyfin_id === episodeId) {
    closeMenus()
    return
  }
  emit('selectEpisode', episodeId)
  closeMenus()
}

function selectAudio(index: number) {
  if (usingNativeMpv) {
    mpvActiveAudioId.value = index
    void mpvSetAudioTrack(index)
    closeMenus()
    return
  }
  if (usingTizenAvplay) {
    avplayActiveAudioId.value = index
    avplaySetAudioTrack(index)
    closeMenus()
    return
  }
  if (props.info?.selected_audio_index === index) return
  pendingResumeTime = videoRef.value?.currentTime ?? currentTime.value
  emit('selectAudio', index)
  closeMenus()
}

function selectQuality(bitrate: number) {
  if (activeQualityBitrate.value === bitrate) return
  pendingResumeTime = videoRef.value?.currentTime ?? currentTime.value
  emit('selectQuality', bitrate)
  closeMenus()
}

function setSpeed(rate: number) {
  playbackRate.value = rate
  if (usingNativeMpv) {
    void mpvSetSpeed(rate)
  } else if (usingTizenAvplay) {
    avplaySetSpeed(rate)
  } else if (videoRef.value) {
    videoRef.value.playbackRate = rate
  }
  emit('speedChange', rate)
  closeMenus()
}

function applyAvplaySnapshot(snapshot: AvplayStateSnapshot) {
  if (!snapshot.active) return
  const wasPlaying = isPlaying.value
  isPlaying.value = !snapshot.paused
  isBuffering.value = snapshot.buffering
  avplaySubtitleText.value = snapshot.subtitleText
  if (snapshot.error) {
    playerError.value = snapshot.error
  }
  if (!isScrubbing.value) {
    currentTime.value = snapshot.position
  }
  if (snapshot.duration > 0) {
    duration.value = snapshot.duration
  }
  if (snapshot.tracks.length > 0) {
    avplayTracks.value = snapshot.tracks
    const selectedAudio = snapshot.tracks.find((track) => track.kind === 'audio' && track.selected)
    if (selectedAudio) {
      avplayActiveAudioId.value = selectedAudio.id
    }
  }

  if (!hasReportedStart && isPlaying.value) {
    emitProgress('started', false, snapshot.position)
  } else if (hasReportedStart && isPlaying.value !== wasPlaying) {
    emitProgress('progress', !isPlaying.value, snapshot.position)
  } else if (hasReportedStart && Date.now() - lastProgressReportMs >= 10_000) {
    emitProgress('progress', !isPlaying.value, snapshot.position)
  }

  if (snapshot.eof && !avplayEndedHandled) {
    avplayEndedHandled = true
    emitProgress('stopped', true, duration.value || snapshot.position)
    if (props.autoplayNext && props.info?.next_episode_id) {
      emit('nextEpisode')
    }
  }
}

function applyMpvSnapshot(snapshot: MpvStateSnapshot) {
  if (!snapshot.active) return
  const wasPlaying = isPlaying.value
  isPlaying.value = !snapshot.paused
  isBuffering.value = snapshot.buffering
  if (!isScrubbing.value) {
    currentTime.value = snapshot.position
  }
  if (snapshot.duration > 0) {
    duration.value = snapshot.duration
  }
  mpvTracks.value = snapshot.tracks
  isFullscreen.value = snapshot.fullscreen
  const selectedAudio = snapshot.tracks.find((track) => track.kind === 'audio' && track.selected)
  mpvActiveAudioId.value = selectedAudio ? selectedAudio.id : null
  const selectedSub = snapshot.tracks.find((track) => track.kind === 'sub' && track.selected)
  selectedSubtitleIndex.value = selectedSub ? selectedSub.id : null

  if (!wasPlaying && isPlaying.value) {
    emitProgress(hasReportedStart ? 'progress' : 'started', false, snapshot.position)
    revealControls()
  } else if (wasPlaying && !isPlaying.value) {
    emitProgress('progress', true, snapshot.position)
    clearHideTimer()
    controlsVisible.value = true
  } else if (hasReportedStart && Date.now() - lastProgressReportMs >= 10_000) {
    emitProgress('progress', snapshot.paused, snapshot.position)
  }

  if (snapshot.eof && !mpvEndedHandled) {
    mpvEndedHandled = true
    onEnded()
  } else if (!snapshot.eof) {
    mpvEndedHandled = false
  }
}

function destroyPlayer() {
  subtitleApplyVersion += 1
  destroyJassub()
  if (mpvUnlisten) {
    mpvUnlisten()
    mpvUnlisten = null
  }
  if (mpvActivityUnlisten) {
    mpvActivityUnlisten()
    mpvActivityUnlisten = null
  }
  if (usingNativeMpv) {
    void mpvStop().catch(() => undefined)
    if (!usingDockedMpv) {
      document.documentElement.classList.remove('mpv-overlay')
    }
    mpvTracks.value = []
    mpvActiveAudioId.value = null
    mpvEndedHandled = false
  }
  if (usingTizenAvplay) {
    avplayStop()
    document.documentElement.classList.remove('avplay-overlay')
    avplayTracks.value = []
    avplayActiveAudioId.value = null
    avplaySubtitleText.value = null
    avplayEndedHandled = false
  }
  if (hls) {
    hls.destroy()
    hls = null
  }
  if (videoRef.value) {
    videoRef.value.pause()
    videoRef.value.removeAttribute('src')
    videoRef.value.load()
  }
  isPlaying.value = false
  isBuffering.value = false
  currentTime.value = 0
  duration.value = 0
  bufferedEnd.value = 0
  lastLoadedStreamUrl = null
}

async function attachStream(info: PlaybackInfo) {
  if (usingNativeMpv) {
    const directUrl = /^https?:\/\//i.test(info.direct_url)
      ? info.direct_url
      : `${getApiBaseUrl()}${info.direct_url}`
    if (directUrl === lastLoadedStreamUrl) return

    playerError.value = null
    if (activeSessionInfo && activeSessionInfo.jellyfin_id !== info.jellyfin_id) {
      emitProgress('stopped', true)
    }
    const resumeAt = pendingResumeTime ?? info.resume_seconds ?? null
    pendingResumeTime = null
    hasReportedStart = false
    lastProgressReportMs = 0
    activeSessionInfo = info

    destroyPlayer()
    lastLoadedStreamUrl = directUrl
    if (!usingDockedMpv) {
      document.documentElement.classList.add('mpv-overlay')
    }
    isBuffering.value = true

    try {
      mpvUnlisten = await listenMpvState(applyMpvSnapshot)
      mpvActivityUnlisten = await listenMpvActivity(() => revealControls())
      await mpvSetVolume(Math.round(volume.value * 100))
      await mpvSetMuted(isMuted.value)
      await mpvSetSpeed(playbackRate.value)
      await mpvLoad({
        url: directUrl,
        headers: getAuthHeaders(),
        start_seconds: resumeAt,
      })
      revealControls()
    } catch (err) {
      playerError.value = err instanceof Error ? err.message : 'Failed to start libmpv playback'
      isBuffering.value = false
    }
    return
  }

  if (usingTizenAvplay) {
    const targetUrl = resolveApiUrl(info.direct_url || info.hls_url)
    if (targetUrl === lastLoadedStreamUrl) return

    playerError.value = null
    if (activeSessionInfo && activeSessionInfo.jellyfin_id !== info.jellyfin_id) {
      emitProgress('stopped', true)
    }
    const resumeAt = pendingResumeTime ?? info.resume_seconds ?? null
    pendingResumeTime = null
    hasReportedStart = false
    lastProgressReportMs = 0
    activeSessionInfo = info

    destroyPlayer()
    lastLoadedStreamUrl = targetUrl
    document.documentElement.classList.add('avplay-overlay')
    isBuffering.value = true

    try {
      avplayLoad(targetUrl, resumeAt, applyAvplaySnapshot)
      revealControls()
    } catch (err) {
      playerError.value = err instanceof Error ? err.message : 'Failed to start AVPlay playback'
      isBuffering.value = false
    }
    return
  }

  const streamUrl = resolveApiUrl(info.hls_url)
  if (streamUrl === lastLoadedStreamUrl) return

  playerError.value = null
  if (activeSessionInfo && activeSessionInfo.jellyfin_id !== info.jellyfin_id) {
    emitProgress('stopped', true)
  }
  const resumeAt = pendingResumeTime ?? info.resume_seconds ?? null
  pendingResumeTime = null
  hasReportedStart = false
  lastProgressReportMs = 0
  activeSessionInfo = info

  destroyPlayer()
  lastLoadedStreamUrl = streamUrl
  await nextTick()

  const video = videoRef.value
  if (!video) return

  video.volume = volume.value
  video.muted = isMuted.value
  video.playbackRate = playbackRate.value
  void applySubtitleSelection()

  const applyResume = () => {
    if (resumeAt !== null && resumeAt > 0.5) {
      video.currentTime = resumeAt
      currentTime.value = resumeAt
    }
    video.playbackRate = playbackRate.value
    void applySubtitleSelection()
    void video.play().catch((err: unknown) => {
      console.warn('[hubarr-player] autoplay rejected:', err)
      isBuffering.value = false
    })
  }

  if (Hls.isSupported()) {
    const instance = new Hls({
      enableWorker: true,
      lowLatencyMode: false,
    })
    let networkRetries = 0
    let mediaRetries = 0
    hls = instance
    instance.loadSource(streamUrl)
    instance.attachMedia(video)
    instance.on(Hls.Events.MANIFEST_PARSED, applyResume)
    instance.on(Hls.Events.FRAG_LOADED, () => {
      networkRetries = 0
      mediaRetries = 0
    })
    instance.on(Hls.Events.ERROR, (_event, data) => {
      console.warn('[hubarr-player] hls error:', data.type, data.details, data.fatal, data.response?.code)
      if (data.fatal) {
        if (data.type === Hls.ErrorTypes.NETWORK_ERROR && networkRetries < 2) {
          networkRetries += 1
          instance.startLoad()
        } else if (data.type === Hls.ErrorTypes.MEDIA_ERROR && mediaRetries < 2) {
          mediaRetries += 1
          instance.recoverMediaError()
        } else {
          const status = data.response?.code
          playerError.value = status
            ? `Playback error (HTTP ${status}: ${data.details})`
            : `Playback error (${data.details})`
          destroyPlayer()
        }
      }
    })
    return
  }

  if (video.canPlayType('application/vnd.apple.mpegurl')) {
    video.src = streamUrl
    video.addEventListener('loadedmetadata', applyResume, { once: true })
    return
  }

  playerError.value = 'This browser does not support HLS playback'
}

function togglePlay() {
  if (props.loading || props.error || playerError.value) return
  if (usingNativeMpv) {
    const nextPaused = isPlaying.value
    isPlaying.value = !nextPaused
    void mpvSetPaused(nextPaused)
    revealControls()
    return
  }
  if (usingTizenAvplay) {
    const nextPaused = isPlaying.value
    isPlaying.value = !nextPaused
    avplaySetPaused(nextPaused)
    revealControls()
    return
  }
  const video = videoRef.value
  if (!video) return
  if (video.paused) {
    void video.play().catch((err: unknown) => {
      console.warn('[hubarr-player] video.play() rejected:', err)
      isBuffering.value = false
    })
  } else {
    video.pause()
  }
  revealControls()
}

function seekTo(seconds: number) {
  if (effectiveDuration.value <= 0) return
  const clamped = Math.min(effectiveDuration.value, Math.max(0, seconds))
  currentTime.value = clamped
  if (usingNativeMpv) {
    void mpvSeek(clamped)
    if (!isScrubbing.value) {
      emitProgress('progress', !isPlaying.value, clamped)
    }
    revealControls()
    return
  }
  if (usingTizenAvplay) {
    avplaySeek(clamped)
    if (!isScrubbing.value) {
      emitProgress('progress', !isPlaying.value, clamped)
    }
    revealControls()
    return
  }
  const video = videoRef.value
  if (!video) return
  video.currentTime = clamped
  if (!isScrubbing.value) {
    emitProgress('progress', video.paused, clamped)
  }
  revealControls()
}

function skip(deltaSeconds: number) {
  seekTo(currentTime.value + deltaSeconds)
}

function toggleMute() {
  if (isMuted.value || volume.value === 0) {
    isMuted.value = false
    if (volume.value === 0) {
      volume.value = 0.5
    }
  } else {
    isMuted.value = true
  }
  if (usingNativeMpv) {
    void mpvSetMuted(isMuted.value)
    void mpvSetVolume(Math.round(volume.value * 100))
  } else if (videoRef.value) {
    videoRef.value.muted = isMuted.value
    videoRef.value.volume = volume.value
  }
  emit('volumeChange', volume.value, isMuted.value)
  revealControls()
}

function setVolume(next: number) {
  const clamped = Math.min(1, Math.max(0, next))
  volume.value = clamped
  isMuted.value = clamped === 0
  if (usingNativeMpv) {
    void mpvSetVolume(Math.round(clamped * 100))
    void mpvSetMuted(isMuted.value)
  } else if (videoRef.value) {
    videoRef.value.volume = clamped
    videoRef.value.muted = isMuted.value
  }
  emit('volumeChange', clamped, isMuted.value)
  revealControls()
}

function onVolumeInput(event: Event) {
  const input = event.target as HTMLInputElement
  setVolume(Number(input.value))
}

async function toggleFullscreen() {
  if (usingNativeMpv) {
    await mpvToggleFullscreen().catch(() => undefined)
    revealControls()
    return
  }
  const container = playerRef.value
  if (!container) return
  if (document.fullscreenElement) {
    await document.exitFullscreen().catch(() => undefined)
  } else {
    await container.requestFullscreen().catch(() => undefined)
  }
  revealControls()
}

function syncFullscreen() {
  isFullscreen.value = Boolean(document.fullscreenElement)
}

function ratioFromPointer(event: PointerEvent | MouseEvent): number {
  const bar = seekBarRef.value
  if (!bar) return 0
  const rect = bar.getBoundingClientRect()
  if (rect.width <= 0) return 0
  return Math.min(1, Math.max(0, (event.clientX - rect.left) / rect.width))
}

function onSeekPointerDown(event: PointerEvent) {
  if (effectiveDuration.value <= 0) return
  const bar = seekBarRef.value
  bar?.setPointerCapture(event.pointerId)
  isScrubbing.value = true
  const ratio = ratioFromPointer(event)
  hoverRatio.value = ratio
  seekTo(ratio * effectiveDuration.value)
}

function onSeekPointerMove(event: PointerEvent) {
  const ratio = ratioFromPointer(event)
  hoverRatio.value = ratio
  if (isScrubbing.value && effectiveDuration.value > 0) {
    seekTo(ratio * effectiveDuration.value)
  }
}

function onSeekPointerUp(event: PointerEvent) {
  if (!isScrubbing.value) return
  isScrubbing.value = false
  seekBarRef.value?.releasePointerCapture(event.pointerId)
  emitProgress('progress', !isPlaying.value, currentTime.value)
  revealControls()
}

function onSeekPointerLeave() {
  if (!isScrubbing.value) {
    hoverRatio.value = null
  }
}

function onStageClick() {
  if (activeMenu.value !== null) {
    closeMenus()
    return
  }
  if (!usingNativeMpv && !usingTizenAvplay && videoRef.value?.paused) {
    togglePlay()
    return
  }
  if (clickTimer !== null) {
    window.clearTimeout(clickTimer)
    clickTimer = null
    return
  }
  clickTimer = window.setTimeout(() => {
    clickTimer = null
    togglePlay()
  }, 180)
}

function onStageDoubleClick() {
  if (clickTimer !== null) {
    window.clearTimeout(clickTimer)
    clickTimer = null
  }
  void toggleFullscreen()
}

function onPlay() {
  isPlaying.value = true
  emitProgress(hasReportedStart ? 'progress' : 'started', false)
  revealControls()
}

function onPause() {
  isPlaying.value = false
  emitProgress('progress', true)
  clearHideTimer()
  controlsVisible.value = true
}

function onEnded() {
  emitProgress('stopped', true, effectiveDuration.value || currentTime.value)
  if (props.autoplayNext && hasNextEpisode.value) {
    emit('nextEpisode')
  }
}

function onWaiting() {
  isBuffering.value = true
}

function onCanPlay() {
  isBuffering.value = false
}

function onTimeUpdate() {
  const video = videoRef.value
  if (!video || isScrubbing.value) return
  currentTime.value = video.currentTime
  updateBuffered(video)
  if (hasReportedStart && Date.now() - lastProgressReportMs >= 10_000) {
    emitProgress('progress', video.paused, video.currentTime)
  }
}

function onDurationChange() {
  const video = videoRef.value
  if (!video) return
  if (Number.isFinite(video.duration) && video.duration > 0) {
    duration.value = video.duration
  }
}

function onProgress() {
  const video = videoRef.value
  if (!video) return
  updateBuffered(video)
}

function updateBuffered(video: HTMLVideoElement) {
  const { buffered, currentTime: now } = video
  let end = 0
  for (let i = 0; i < buffered.length; i += 1) {
    if (buffered.start(i) <= now + 1 && buffered.end(i) > end) {
      end = buffered.end(i)
    }
  }
  bufferedEnd.value = end
}

function onDocumentPointerDown(event: PointerEvent) {
  if (activeMenu.value === null) return
  const target = event.target as Node | null
  if (menusContainerRef.value && target && !menusContainerRef.value.contains(target)) {
    closeMenus()
  }
}

watch(
  () => props.info?.jellyfin_id,
  (nextId, prevId) => {
    if (nextId !== prevId) {
      const defaultSub = textSubtitles.value.find((t) => t.is_default)
      selectedSubtitleIndex.value = defaultSub ? defaultSub.index : null
    }
  },
  { immediate: true },
)

watch(
  () => props.info,
  (next) => {
    if (next) {
      void attachStream(next)
    } else {
      destroyPlayer()
    }
  },
  { immediate: true },
)

watch(
  [showControls, activeMenu],
  ([visible, menu]) => {
    if (!usingDockedMpv) return
    if (menu !== null) {
      void mpvSetControlsHeight(380).catch(() => undefined)
    } else if (visible) {
      void mpvSetControlsHeight(96).catch(() => undefined)
    } else {
      void mpvSetControlsHeight(0).catch(() => undefined)
    }
  },
)

onMounted(() => {
  inputUnsubscribe = inputProvider.subscribe((event) => {
    switch (event.action) {
      case 'playPause':
        togglePlay()
        return true
      case 'play':
        if (!isPlaying.value) togglePlay()
        return true
      case 'pause':
        if (isPlaying.value) togglePlay()
        return true
      case 'stop':
        emit('close')
        return true
      case 'rewind':
        skip(-10)
        return true
      case 'fastForward':
        skip(10)
        return true
      case 'toggleMute':
        toggleMute()
        return true
      case 'toggleFullscreen':
        void toggleFullscreen()
        return true
      case 'back':
        if (activeMenu.value !== null) {
          return false
        }
        if (inputProvider.closesActiveViewOnBack) {
          emit('close')
          return true
        }
        return false
      case 'left':
        if (!inputProvider.usesSpatialNavigation || !showControls.value) {
          skip(-10)
          return true
        }
        revealControls()
        return false
      case 'right':
        if (!inputProvider.usesSpatialNavigation || !showControls.value) {
          skip(10)
          return true
        }
        revealControls()
        return false
      case 'up':
        if (!inputProvider.usesSpatialNavigation) {
          setVolume(effectiveVolume.value + 0.05)
          return true
        }
        if (!showControls.value) {
          revealControls()
          return true
        }
        revealControls()
        return false
      case 'down':
        if (!inputProvider.usesSpatialNavigation) {
          setVolume(effectiveVolume.value - 0.05)
          return true
        }
        if (!showControls.value) {
          revealControls()
          return true
        }
        revealControls()
        return false
      case 'select':
        if (inputProvider.usesSpatialNavigation && !showControls.value) {
          togglePlay()
          return true
        }
        return false
      default:
        return false
    }
  })
  document.addEventListener('fullscreenchange', syncFullscreen)
  document.addEventListener('pointerdown', onDocumentPointerDown)
})

onUnmounted(() => {
  clearHideTimer()
  if (clickTimer !== null) {
    window.clearTimeout(clickTimer)
  }
  if (hasReportedStart && activeSessionInfo) {
    emitProgress('stopped', true, currentTime.value)
  }
  closeMenus()
  destroyPlayer()
  inputUnsubscribe?.()
  inputUnsubscribe = null
  document.removeEventListener('fullscreenchange', syncFullscreen)
  document.removeEventListener('pointerdown', onDocumentPointerDown)
})

const videoEvents = {
  play: onPlay,
  pause: onPause,
  ended: onEnded,
  waiting: onWaiting,
  playing: onCanPlay,
  canplay: onCanPlay,
  timeupdate: onTimeUpdate,
  durationchange: onDurationChange,
  progress: onProgress,
}

const engine: PlaybackEngine = usingNativeMpv ? 'mpv' : usingTizenAvplay ? 'avplay' : 'hls'
const activeError = computed(() => props.error || playerError.value)
const canRenderVideo = computed(() => !props.loading && !activeError.value)
const isReady = computed(() => canRenderVideo.value && Boolean(props.info))
const showSpinner = computed(() => props.loading || (isBuffering.value && !activeError.value))
const playerClasses = computed(() => [
  'player-page',
  {
    'hide-cursor': !showControls.value && !usingDockedMpv,
    'mpv-dock': usingDockedMpv,
    'mpv-overlay': usingNativeMpv && !usingDockedMpv,
    'avplay-overlay': usingTizenAvplay,
  },
])

const activeMediaId = computed(() => props.info?.jellyfin_id ?? '')
const autoplayEnabled = computed(() => props.autoplayNext ?? true)

function requestNextEpisode() {
  emit('nextEpisode')
}

function toggleAutoplayNext() {
  emit('toggleAutoplay', !autoplayEnabled.value)
}

  return {
    playerRef, videoRef, seekBarRef, menusContainerRef, playerError, isPlaying, isBuffering, currentTime, volume, isMuted, isFullscreen, playbackRate, selectedSubtitleIndex, controlsVisible, hoveringControls, activeMenu, engine, activeError, canRenderVideo, isReady, showSpinner, playerClasses, usingNativeMpv, usingDockedMpv, usingTizenAvplay, avplaySubtitleText, effectiveDuration, playedPercent, bufferedPercent, hoverTime, hoverPercent, showControls, effectiveVolume, textSubtitles, audioTracks, activeAudioIndex, episodes, hasEpisodesList, hasNextEpisode, activeQualityBitrate, activeMediaId, autoplayEnabled, isAssTrack, formatTrackLabel, formatEpisodeLabel, subtitleUrl, formatTime, formatSpeed, revealControls, toggleMenu, selectSubtitle, selectEpisode, selectAudio, selectQuality, setSpeed, togglePlay, skip, toggleMute, onVolumeInput, toggleFullscreen, requestNextEpisode, toggleAutoplayNext, onSeekPointerDown, onSeekPointerMove, onSeekPointerUp, onSeekPointerLeave, onStageClick, onStageDoubleClick, videoEvents, SPEED_OPTIONS, QUALITY_OPTIONS,
  }
}

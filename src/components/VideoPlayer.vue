<script setup lang="ts">
import {
  ArrowLeft,
  Captions,
  CircleCheck,
  ListVideo,
  Loader2,
  Maximize2,
  Minimize2,
  Pause,
  Play,
  RotateCcw,
  RotateCw,
  Settings,
  SignalHigh,
  SignalLow,
  SignalMedium,
  SkipForward,
  ToggleLeft,
  ToggleRight,
  Volume1,
  Volume2,
  VolumeX,
} from '@lucide/vue'
import Hls from 'hls.js'
import type JASSUB from 'jassub'
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import {
  getApiBaseUrl,
  getAuthHeaders,
  jellyfinSubtitleAssUrl,
  jellyfinSubtitleUrl,
  resolveApiUrl,
  type AudioTrack,
  type EpisodeDescriptor,
  type PlaybackInfo,
  type PlaybackProgressEvent,
  type SubtitleTrack,
} from '../api'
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
} from '../playback/native-mpv'
import { Button } from '../ui'

type ActiveMenu = 'episodes' | 'tracks' | 'speed' | 'settings' | null

interface QualityOption {
  label: string
  description: string
  bitrate: number
  icon: 'high' | 'medium' | 'low'
}

const SPEED_OPTIONS = [0.5, 0.75, 1, 1.25, 1.5, 2]

const QUALITY_OPTIONS: QualityOption[] = [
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

const props = withDefaults(
  defineProps<{
    title: string | null
    info: PlaybackInfo | null
    loading?: boolean
    error?: string | null
    autoplayNext?: boolean
    initialVolume?: number
    initialMuted?: boolean
    initialPlaybackRate?: number
  }>(),
  {
    loading: false,
    error: null,
    autoplayNext: true,
    initialVolume: 1,
    initialMuted: false,
    initialPlaybackRate: 1,
  },
)

const emit = defineEmits<{
  close: []
  nextEpisode: []
  selectEpisode: [episodeId: string]
  selectAudio: [index: number]
  selectQuality: [bitrate: number]
  toggleAutoplay: [enabled: boolean]
  volumeChange: [volume: number, muted: boolean]
  speedChange: [rate: number]
  progress: [
    payload: {
      info: PlaybackInfo
      event: PlaybackProgressEvent
      positionSeconds: number
      isPaused: boolean
    },
  ]
}>()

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
const volume = ref(props.initialVolume)
const isMuted = ref(props.initialMuted)
const isFullscreen = ref(false)
const playbackRate = ref(props.initialPlaybackRate)
const selectedSubtitleIndex = ref<number | null>(null)

const controlsVisible = ref(true)
const hoveringControls = ref(false)
const isScrubbing = ref(false)
const hoverRatio = ref<number | null>(null)
const activeMenu = ref<ActiveMenu>(null)

const usingNativeMpv = hasNativeMpv()
const usingDockedMpv = isDockedNativeMpv()
const mpvTracks = ref<MpvTrackInfo[]>([])
const mpvActiveAudioId = ref<number | null>(null)

let hls: Hls | null = null
let jassub: JASSUB | null = null
let mpvUnlisten: (() => void) | null = null
let mpvActivityUnlisten: (() => void) | null = null
let mpvEndedHandled = false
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
  return props.info?.audio_tracks ?? []
})

const activeAudioIndex = computed<number | null>(() => {
  if (usingNativeMpv) return mpvActiveAudioId.value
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
  return jellyfinSubtitleUrl(info.jellyfin_id, info.media_source_id, track.index)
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
  activeMenu.value = activeMenu.value === menu ? null : menu
  revealControls()
}

function closeMenus() {
  activeMenu.value = null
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
    setNativeSubtitleMode(null)
    try {
      const assUrl = jellyfinSubtitleAssUrl(info.jellyfin_id, info.media_source_id, activeTrack.index)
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
  } else if (videoRef.value) {
    videoRef.value.playbackRate = rate
  }
  emit('speedChange', rate)
  closeMenus()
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
    void video.play().catch(() => undefined)
  }

  if (Hls.isSupported()) {
    const instance = new Hls({
      enableWorker: true,
      lowLatencyMode: false,
    })
    let networkRetries = 0
    hls = instance
    instance.loadSource(streamUrl)
    instance.attachMedia(video)
    instance.on(Hls.Events.MANIFEST_PARSED, applyResume)
    instance.on(Hls.Events.FRAG_LOADED, () => {
      networkRetries = 0
    })
    instance.on(Hls.Events.ERROR, (_event, data) => {
      if (data.fatal) {
        if (data.type === Hls.ErrorTypes.NETWORK_ERROR && networkRetries < 2) {
          networkRetries += 1
          instance.startLoad()
        } else if (data.type === Hls.ErrorTypes.MEDIA_ERROR) {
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
  const video = videoRef.value
  if (!video) return
  if (video.paused) {
    void video.play().catch(() => undefined)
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

function onKeyDown(event: KeyboardEvent) {
  const target = event.target as HTMLElement | null
  if (
    target &&
    (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)
  ) {
    return
  }

  switch (event.key) {
    case 'Escape':
      if (activeMenu.value !== null) {
        closeMenus()
      }
      break
    case ' ':
    case 'k':
    case 'K':
      event.preventDefault()
      togglePlay()
      break
    case 'ArrowLeft':
      event.preventDefault()
      skip(-10)
      break
    case 'ArrowRight':
      event.preventDefault()
      skip(10)
      break
    case 'ArrowUp':
      event.preventDefault()
      setVolume(effectiveVolume.value + 0.05)
      break
    case 'ArrowDown':
      event.preventDefault()
      setVolume(effectiveVolume.value - 0.05)
      break
    case 'm':
    case 'M':
      toggleMute()
      break
    case 'f':
    case 'F':
      void toggleFullscreen()
      break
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
  window.addEventListener('keydown', onKeyDown)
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
  destroyPlayer()
  window.removeEventListener('keydown', onKeyDown)
  document.removeEventListener('fullscreenchange', syncFullscreen)
  document.removeEventListener('pointerdown', onDocumentPointerDown)
})
</script>

<template>
  <section
    ref="playerRef"
    :class="[
      'player-page',
      {
        'hide-cursor': !showControls && !usingDockedMpv,
        'mpv-dock': usingDockedMpv,
        'mpv-overlay': usingNativeMpv && !usingDockedMpv,
      },
    ]"
    :aria-label="`Playing ${title}`"
    @mousemove="revealControls"
    @mouseleave="isPlaying && activeMenu === null && (controlsVisible = false)"
  >
    <div
      class="stage"
      @click="onStageClick"
      @dblclick="onStageDoubleClick"
    >
      <video
        v-if="!usingNativeMpv"
        v-show="!loading && !error && !playerError"
        ref="videoRef"
        class="video"
        autoplay
        playsinline
        crossorigin="anonymous"
        @play="onPlay"
        @pause="onPause"
        @ended="onEnded"
        @waiting="onWaiting"
        @playing="onCanPlay"
        @canplay="onCanPlay"
        @timeupdate="onTimeUpdate"
        @durationchange="onDurationChange"
        @progress="onProgress"
      >
        <track
          v-for="track in textSubtitles"
          :key="`${info?.media_source_id}-${track.index}`"
          kind="subtitles"
          :srclang="track.language ?? undefined"
          :label="formatTrackLabel(track)"
          :src="subtitleUrl(track)"
        />
      </video>

      <div v-if="loading || (isBuffering && !error && !playerError)" class="center-indicator">
        <Loader2 :size="44" class="spin" />
        <p v-if="loading" class="message">Preparing stream...</p>
      </div>

      <p v-else-if="error || playerError" class="message error">
        {{ error || playerError }}
      </p>

      <div v-else-if="!isPlaying && info" class="center-play" aria-hidden="true">
        <Play :size="36" fill="currentColor" />
      </div>
    </div>

    <header
      :class="['bar top', { visible: showControls }]"
      @mouseenter="hoveringControls = true"
      @mouseleave="hoveringControls = false"
    >
      <Button
        variant="ghost"
        class="btn"
        aria-label="Back"
        @click="emit('close')"
      >
        <ArrowLeft :size="22" />
      </Button>
      <h1 class="title">{{ title }}</h1>
    </header>

    <div
      v-if="!loading && !error && !playerError && info"
      :class="['bar bottom', { visible: showControls }]"
      @mouseenter="hoveringControls = true"
      @mouseleave="hoveringControls = false"
    >
      <div
        ref="seekBarRef"
        class="seek-bar"
        role="slider"
        aria-label="Seek"
        :aria-valuemin="0"
        :aria-valuemax="Math.round(effectiveDuration)"
        :aria-valuenow="Math.round(currentTime)"
        @pointerdown="onSeekPointerDown"
        @pointermove="onSeekPointerMove"
        @pointerup="onSeekPointerUp"
        @pointercancel="onSeekPointerUp"
        @pointerleave="onSeekPointerLeave"
      >
        <span
          v-if="hoverTime !== null"
          class="tooltip"
          :style="{ left: `${hoverPercent}%` }"
        >
          {{ formatTime(hoverTime) }}
        </span>
        <div class="track">
          <div class="buffered" :style="{ width: `${bufferedPercent}%` }" />
          <div class="played" :style="{ width: `${playedPercent}%` }" />
          <div class="thumb" :style="{ left: `${playedPercent}%` }" />
        </div>
      </div>

      <div class="controls-row">
        <div class="controls-group">
          <Button
            variant="ghost"
            class="btn"
            :aria-label="isPlaying ? 'Pause' : 'Play'"
            @click="togglePlay"
          >
            <Pause v-if="isPlaying" :size="20" fill="currentColor" />
            <Play v-else :size="20" fill="currentColor" />
          </Button>

          <Button
            variant="ghost"
            class="btn"
            aria-label="Rewind 10 seconds"
            title="Back 10s"
            @click="skip(-10)"
          >
            <RotateCcw :size="19" />
          </Button>

          <Button
            variant="ghost"
            class="btn"
            aria-label="Forward 10 seconds"
            title="Forward 10s"
            @click="skip(10)"
          >
            <RotateCw :size="19" />
          </Button>

          <div class="volume-control">
            <Button
              variant="ghost"
              class="btn"
              :aria-label="isMuted ? 'Unmute' : 'Mute'"
              @click="toggleMute"
            >
              <VolumeX v-if="isMuted || volume === 0" :size="20" />
              <Volume1 v-else-if="volume < 0.5" :size="20" />
              <Volume2 v-else :size="20" />
            </Button>
            <input
              class="slider"
              type="range"
              min="0"
              max="1"
              step="0.02"
              aria-label="Volume"
              :value="effectiveVolume"
              :style="{ '--vol': `${effectiveVolume * 100}%` }"
              @input="onVolumeInput"
            />
          </div>

          <span class="time-readout">
            <span>{{ formatTime(currentTime) }}</span>
            <span class="sep">/</span>
            <span class="total">{{ formatTime(effectiveDuration) }}</span>
          </span>
        </div>

        <div ref="menusContainerRef" class="controls-group right-controls">
          <div v-if="hasEpisodesList" :class="['menu-anchor', { open: activeMenu === 'episodes' }]">
            <div v-if="activeMenu === 'episodes'" class="popover episodes">
              <h2 class="popover-title">Episodes</h2>
              <div class="popover-list">
                <button
                  v-for="ep in episodes"
                  :key="ep.id"
                  type="button"
                  :class="['popover-item', { active: info.jellyfin_id === ep.id }]"
                  @click="selectEpisode(ep.id)"
                >
                  <span class="label">{{ formatEpisodeLabel(ep) }}</span>
                  <CircleCheck
                    v-if="info.jellyfin_id === ep.id"
                    :size="18"
                    class="selected-icon"
                  />
                </button>
              </div>
            </div>

            <Button
              variant="ghost"
              :class="['btn', 'menu-trigger', { active: activeMenu === 'episodes' }]"
              aria-label="Episodes"
              title="Episodes"
              @click="toggleMenu('episodes')"
            >
              <ListVideo :size="20" />
            </Button>
          </div>

          <Button
            v-if="hasNextEpisode"
            variant="ghost"
            class="btn"
            aria-label="Next episode"
            title="Next episode"
            @click="emit('nextEpisode')"
          >
            <SkipForward :size="20" fill="currentColor" />
          </Button>

          <div :class="['menu-anchor', { open: activeMenu === 'tracks' }]">
            <div v-if="activeMenu === 'tracks'" class="popover tracks">
              <div class="col">
                <h2 class="popover-title">Audio</h2>
                <div class="popover-list">
                  <button
                    v-for="track in audioTracks"
                    :key="track.index"
                    type="button"
                    :class="['popover-item', { active: activeAudioIndex === track.index }]"
                    @click="selectAudio(track.index)"
                  >
                    <span class="label">{{ formatTrackLabel(track) }}</span>
                    <CircleCheck
                      v-if="activeAudioIndex === track.index"
                      :size="18"
                      class="selected-icon"
                    />
                  </button>
                  <p v-if="!audioTracks.length" class="empty">Default audio</p>
                </div>
              </div>

              <div class="divider" />

              <div class="col">
                <h2 class="popover-title">Subtitles/CC</h2>
                <div class="popover-list">
                  <button
                    type="button"
                    :class="['popover-item', { active: selectedSubtitleIndex === null }]"
                    @click="selectSubtitle(null)"
                  >
                    <span class="label">Off</span>
                    <CircleCheck
                      v-if="selectedSubtitleIndex === null"
                      :size="18"
                      class="selected-icon"
                    />
                  </button>
                  <button
                    v-for="track in textSubtitles"
                    :key="track.index"
                    type="button"
                    :class="['popover-item', { active: selectedSubtitleIndex === track.index }]"
                    @click="selectSubtitle(track.index)"
                  >
                    <span class="label">
                      {{ formatTrackLabel(track) }}
                      <span v-if="isAssTrack(track)" class="ass-tag">ASS</span>
                    </span>
                    <CircleCheck
                      v-if="selectedSubtitleIndex === track.index"
                      :size="18"
                      class="selected-icon"
                    />
                  </button>
                </div>
              </div>
            </div>

            <Button
              variant="ghost"
              :class="['btn', 'menu-trigger', { active: activeMenu === 'tracks' }]"
              aria-label="Audio and subtitles"
              title="Audio & subtitles"
              @click="toggleMenu('tracks')"
            >
              <Captions :size="20" />
            </Button>
          </div>

          <div :class="['menu-anchor', { open: activeMenu === 'speed' }]">
            <div v-if="activeMenu === 'speed'" class="popover speed">
              <h2 class="popover-title">Speed</h2>
              <div class="popover-list">
                <button
                  v-for="rate in SPEED_OPTIONS"
                  :key="rate"
                  type="button"
                  :class="['popover-item', { active: playbackRate === rate }]"
                  @click="setSpeed(rate)"
                >
                  <span class="label">
                    {{ rate === 1 ? '1x (Normal)' : formatSpeed(rate) }}
                  </span>
                  <CircleCheck
                    v-if="playbackRate === rate"
                    :size="18"
                    class="selected-icon"
                  />
                </button>
              </div>
            </div>

            <Button
              variant="ghost"
              :class="['btn', 'speed-btn', 'menu-trigger', { active: activeMenu === 'speed' }]"
              aria-label="Playback speed"
              title="Playback speed"
              @click="toggleMenu('speed')"
            >
              {{ formatSpeed(playbackRate) }}
            </Button>
          </div>

          <div :class="['menu-anchor', { open: activeMenu === 'settings' }]">
            <div v-if="activeMenu === 'settings'" class="popover settings">
              <h2 class="popover-title">Settings</h2>
              <button
                type="button"
                class="popover-toggle-row"
                role="switch"
                :aria-checked="autoplayNext"
                @click="emit('toggleAutoplay', !autoplayNext)"
              >
                <span class="label">Autoplay Next</span>
                <ToggleRight v-if="autoplayNext" :size="28" class="toggle-icon on" />
                <ToggleLeft v-else :size="28" class="toggle-icon" />
              </button>

              <h2 class="popover-title section">Quality</h2>
              <div class="popover-list">
                <button
                  v-for="option in QUALITY_OPTIONS"
                  :key="option.bitrate"
                  type="button"
                  :class="[
                    'popover-item',
                    'quality-item',
                    { active: activeQualityBitrate === option.bitrate },
                  ]"
                  @click="selectQuality(option.bitrate)"
                >
                  <span class="icon-wrap">
                    <SignalHigh v-if="option.icon === 'high'" :size="16" />
                    <SignalMedium v-else-if="option.icon === 'medium'" :size="16" />
                    <SignalLow v-else :size="16" />
                  </span>
                  <span class="copy">
                    <span class="label">{{ option.label }}</span>
                    <span class="desc">{{ option.description }}</span>
                  </span>
                  <CircleCheck
                    v-if="activeQualityBitrate === option.bitrate"
                    :size="18"
                    class="selected-icon"
                  />
                </button>
              </div>
            </div>

            <Button
              variant="ghost"
              :class="['btn', 'menu-trigger', { active: activeMenu === 'settings' }]"
              aria-label="Settings"
              title="Settings"
              @click="toggleMenu('settings')"
            >
              <Settings :size="20" />
            </Button>
          </div>

          <Button
            variant="ghost"
            class="btn"
            :aria-label="isFullscreen ? 'Exit fullscreen' : 'Fullscreen'"
            @click="toggleFullscreen"
          >
            <Minimize2 v-if="isFullscreen" :size="20" />
            <Maximize2 v-else :size="20" />
          </Button>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.player-page {
  position: relative;
  width: 100%;
  height: 100dvh;
  background: #000000;
  overflow: hidden;
  user-select: none;

  &.hide-cursor {
    cursor: none;
  }

  &.mpv-overlay {
    background: transparent;
  }

  &.mpv-dock {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    background: var(--bg-sidebar);

    .stage {
      display: none;
    }

    .bar {
      position: static;
      opacity: 1;
      pointer-events: auto;
      transition: none;
      background: var(--bg-sidebar);
    }

    .bar.top {
      padding: 0.3rem 0.9rem 0;
      gap: 0.45rem;
      min-height: 30px;

      .btn {
        width: 28px;
        height: 28px;
      }

      .title {
        font-size: 0.85rem;
        text-shadow: none;
        color: var(--text-primary);
      }
    }

    .bar.bottom {
      padding: 0.1rem 0.9rem 0.4rem;
      gap: 0.15rem;
    }
  }

  .stage {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .video {
    width: 100%;
    height: 100%;
    max-height: 100dvh;
    background: #000000;
    object-fit: contain;
    outline: none;

    &::cue {
      color: #ffffff;
      background: rgba(12, 12, 16, 0.72);
      font-size: 1.05em;
      font-weight: 500;
      text-shadow: 0 2px 6px rgba(0, 0, 0, 0.9);
    }
  }

  .center-indicator {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.75rem;
    color: rgba(255, 255, 255, 0.9);
    pointer-events: none;
  }

  .center-play {
    position: absolute;
    width: 72px;
    height: 72px;
    border-radius: 999px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding-left: 4px;
    color: #ffffff;
    background: rgba(16, 16, 20, 0.55);
    backdrop-filter: blur(10px);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
    pointer-events: none;
  }

  .spin {
    animation: player-spin 0.85s linear infinite;
  }

  .message {
    margin: 0;
    padding: 0 1.5rem;
    font-size: 0.95rem;
    color: rgba(255, 255, 255, 0.8);

    &.error {
      position: relative;
      z-index: 2;
      color: var(--status-danger);
    }
  }

  .bar {
    position: absolute;
    left: 0;
    right: 0;
    z-index: 3;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.22s ease;

    &.visible {
      opacity: 1;
      pointer-events: auto;
    }

    &.top {
      top: 0;
      padding: 1rem 1.25rem 2.25rem;
      display: flex;
      align-items: center;
      gap: 0.75rem;
      background: linear-gradient(to bottom, rgba(0, 0, 0, 0.78), rgba(0, 0, 0, 0.25) 65%, transparent);
    }

    &.bottom {
      bottom: 0;
      padding: 2.25rem 1.25rem 1rem;
      display: flex;
      flex-direction: column;
      gap: 0.5rem;
      background: linear-gradient(to top, rgba(0, 0, 0, 0.86), rgba(0, 0, 0, 0.35) 65%, transparent);
    }
  }

  .title {
    margin: 0;
    font-size: 1.05rem;
    font-weight: 600;
    color: #f5f6fa;
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.6);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .btn {
    width: 38px;
    height: 38px;
    color: rgba(255, 255, 255, 0.92);

    &:hover:not(:disabled) {
      background: transparent;
      color: var(--accent-9);
    }
  }

  .speed-btn {
    width: auto;
    min-width: 38px;
    padding: 0 0.45rem;
    font-size: 0.84rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }

  .menu-anchor {
    position: relative;
    display: flex;
    align-items: center;

    .menu-trigger.active {
      background: rgba(23, 23, 28, 0.95);
      color: #ffffff;
      border-radius: 0 0 8px 8px;

      &:hover:not(:disabled) {
        background: rgba(23, 23, 28, 0.95);
        color: var(--accent-9);
      }
    }
  }

  .popover {
    position: absolute;
    bottom: calc(100% + 0px);
    right: 0;
    z-index: 10;
    background: rgba(23, 23, 28, 0.95);
    backdrop-filter: blur(14px);
    border-radius: 10px 10px 0 10px;
    box-shadow: 0 14px 36px rgba(0, 0, 0, 0.55);
    color: #f5f6fa;
    overflow: hidden;

    &.episodes {
      width: 320px;
      max-width: 88vw;
      max-height: min(380px, 64vh);
      display: flex;
      flex-direction: column;
    }

    &.tracks {
      display: flex;
      min-width: 360px;
      max-width: min(460px, 88vw);
      max-height: min(360px, 60vh);
    }

    &.speed {
      width: 168px;
      max-height: min(320px, 60vh);
      display: flex;
      flex-direction: column;
    }

    &.settings {
      width: 280px;
      max-width: 88vw;
      max-height: min(380px, 64vh);
      display: flex;
      flex-direction: column;
    }

    .col {
      flex: 1;
      min-width: 0;
      display: flex;
      flex-direction: column;
    }

    .divider {
      width: 1px;
      background: rgba(255, 255, 255, 0.08);
    }

    .popover-title {
      margin: 0;
      padding: 0.9rem 1rem 0.5rem;
      font-size: 0.875rem;
      font-weight: 700;
      color: #ffffff;

      &.section {
        padding-top: 0.75rem;
        border-top: 1px solid rgba(255, 255, 255, 0.08);
      }
    }

    .popover-list {
      overflow-y: auto;
      padding-bottom: 0.45rem;
      scrollbar-width: thin;
      scrollbar-color: rgba(255, 255, 255, 0.2) transparent;
    }

    .popover-item,
    .popover-toggle-row {
      width: 100%;
      border: none;
      background: transparent;
      color: rgba(255, 255, 255, 0.86);
      font: inherit;
      font-size: 0.825rem;
      text-align: left;
      padding: 0.65rem 1rem;
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 0.75rem;
      cursor: pointer;
      transition: background 0.14s ease, color 0.14s ease;

      &:hover {
        background: rgba(255, 255, 255, 0.06);
        color: #ffffff;
      }
    }

    .popover-item {
      &.active {
        background: rgba(255, 255, 255, 0.09);
        color: #ffffff;
      }
    }

    .label {
      line-height: 1.3;
      word-break: break-word;
    }

    .ass-tag {
      margin-left: 0.35rem;
      padding: 0.08rem 0.32rem;
      border-radius: 4px;
      font-size: 0.62rem;
      font-weight: 700;
      letter-spacing: 0.04em;
      background: var(--accent-a4);
      color: var(--accent-11);
    }

    .empty {
      margin: 0;
      padding: 0.65rem 1rem;
      font-size: 0.8rem;
      color: rgba(255, 255, 255, 0.5);
    }

    .selected-icon {
      flex-shrink: 0;
      color: var(--accent-9);
    }

    .toggle-icon {
      flex-shrink: 0;
      color: rgba(255, 255, 255, 0.45);
      transition: color 0.16s ease;

      &.on {
        color: var(--accent-9);
      }
    }

    .quality-item {
      align-items: flex-start;

      .icon-wrap {
        flex-shrink: 0;
        margin-top: 0.15rem;
        color: rgba(255, 255, 255, 0.65);
        display: inline-flex;
      }

      &.active .icon-wrap {
        color: var(--accent-9);
      }

      .copy {
        flex: 1;
        min-width: 0;
        display: flex;
        flex-direction: column;
        gap: 0.2rem;
      }

      .desc {
        font-size: 0.72rem;
        line-height: 1.3;
        color: rgba(255, 255, 255, 0.56);
      }
    }
  }

  .seek-bar {
    position: relative;
    height: 22px;
    display: flex;
    align-items: center;
    cursor: pointer;
    touch-action: none;

    &:hover,
    &:active {
      .track {
        height: 6px;
      }

      .thumb {
        transform: translate(-50%, -50%) scale(1);
      }
    }

    .track {
      position: relative;
      width: 100%;
      height: 4px;
      border-radius: 999px;
      background: rgba(255, 255, 255, 0.22);
      transition: height 0.12s ease;
    }

    .buffered {
      position: absolute;
      inset: 0 auto 0 0;
      border-radius: 999px;
      background: rgba(255, 255, 255, 0.32);
    }

    .played {
      position: absolute;
      inset: 0 auto 0 0;
      border-radius: 999px;
      background: var(--accent-9);
    }

    .thumb {
      position: absolute;
      top: 50%;
      width: 14px;
      height: 14px;
      border-radius: 999px;
      background: #ffffff;
      box-shadow: 0 2px 8px rgba(0, 0, 0, 0.45);
      transform: translate(-50%, -50%) scale(0);
      transition: transform 0.12s ease;
    }

    .tooltip {
      position: absolute;
      bottom: 24px;
      transform: translateX(-50%);
      padding: 0.2rem 0.45rem;
      border-radius: 4px;
      font-size: 0.72rem;
      font-weight: 600;
      font-variant-numeric: tabular-nums;
      color: #ffffff;
      background: rgba(15, 15, 20, 0.88);
      pointer-events: none;
      white-space: nowrap;
    }
  }

  .controls-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .controls-group {
    display: flex;
    align-items: center;
    gap: 0.35rem;

    &.right-controls {
      gap: 0.25rem;
    }
  }

  .volume-control {
    display: flex;
    align-items: center;
    gap: 0.15rem;

    &:hover .slider {
      width: 78px;
      opacity: 1;
      margin: 0 0.4rem 0 0.15rem;
    }

    .slider {
      -webkit-appearance: none;
      appearance: none;
      width: 0;
      opacity: 0;
      height: 4px;
      margin: 0;
      border-radius: 999px;
      background: linear-gradient(
        to right,
        #ffffff 0%,
        #ffffff var(--vol),
        rgba(255, 255, 255, 0.28) var(--vol),
        rgba(255, 255, 255, 0.28) 100%
      );
      cursor: pointer;
      transition:
        width 0.18s ease,
        opacity 0.18s ease,
        margin 0.18s ease;

      &:focus-visible {
        width: 78px;
        opacity: 1;
        margin: 0 0.4rem 0 0.15rem;
      }

      &::-webkit-slider-thumb {
        -webkit-appearance: none;
        appearance: none;
        width: 12px;
        height: 12px;
        border-radius: 999px;
        background: #ffffff;
        border: none;
      }

      &::-moz-range-thumb {
        width: 12px;
        height: 12px;
        border-radius: 999px;
        background: #ffffff;
        border: none;
      }
    }
  }

  .time-readout {
    margin-left: 0.4rem;
    font-size: 0.8125rem;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: rgba(255, 255, 255, 0.92);
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;

    .sep,
    .total {
      color: rgba(255, 255, 255, 0.6);
    }
  }
}

@keyframes player-spin {
  to {
    transform: rotate(360deg);
  }
}

.player-page .stage :deep(.JASSUB) {
  position: absolute;
  inset: 0;
  z-index: 1;
  pointer-events: none;
}
</style>

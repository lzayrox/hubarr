import { api, formatApiError, type PlaybackInfo } from '../api'
import type { PlaybackTarget } from '../providers/playback/provider'

const PREFS_KEY = 'hubarr.playerPrefs'

export interface PlayerPrefs {
  volume: number
  muted: boolean
  autoplayNext: boolean
  playbackRate: number
}

const DEFAULT_PREFS: PlayerPrefs = {
  volume: 1,
  muted: false,
  autoplayNext: true,
  playbackRate: 1,
}

function loadPrefs(): PlayerPrefs {
  if (typeof localStorage === 'undefined') return { ...DEFAULT_PREFS }
  try {
    const raw = localStorage.getItem(PREFS_KEY)
    if (!raw) return { ...DEFAULT_PREFS }
    const parsed = JSON.parse(raw) as Partial<PlayerPrefs>
    const volume =
      typeof parsed.volume === 'number' && Number.isFinite(parsed.volume)
        ? Math.min(1, Math.max(0, parsed.volume))
        : DEFAULT_PREFS.volume
    const playbackRate =
      typeof parsed.playbackRate === 'number' && parsed.playbackRate > 0
        ? parsed.playbackRate
        : DEFAULT_PREFS.playbackRate
    return {
      volume,
      muted: Boolean(parsed.muted),
      autoplayNext: parsed.autoplayNext !== false,
      playbackRate,
    }
  } catch {
    return { ...DEFAULT_PREFS }
  }
}

function savePrefs(prefs: PlayerPrefs): void {
  if (typeof localStorage === 'undefined') return
  try {
    localStorage.setItem(PREFS_KEY, JSON.stringify(prefs))
  } catch {
    return
  }
}

export class PlaybackState {
  target: PlaybackTarget | null = null
  info: PlaybackInfo | null = null
  loading = false
  error: string | null = null
  volume: number
  muted: boolean
  autoplayNext: boolean
  playbackRate: number
  private openVersion = 0

  constructor() {
    const prefs = loadPrefs()
    this.volume = prefs.volume
    this.muted = prefs.muted
    this.autoplayNext = prefs.autoplayNext
    this.playbackRate = prefs.playbackRate
  }

  private persist(): void {
    savePrefs({
      volume: this.volume,
      muted: this.muted,
      autoplayNext: this.autoplayNext,
      playbackRate: this.playbackRate,
    })
  }

  setVolume(volume: number, muted: boolean): void {
    this.volume = Math.min(1, Math.max(0, volume))
    this.muted = muted
    this.persist()
  }

  setAutoplayNext(enabled: boolean): void {
    this.autoplayNext = enabled
    this.persist()
  }

  setPlaybackRate(rate: number): void {
    this.playbackRate = rate
    this.persist()
  }

  async open(target: PlaybackTarget, preserveCurrentInfo = false): Promise<void> {
    const version = ++this.openVersion
    const previousSessionId = this.info?.play_session_id
    if (previousSessionId && !preserveCurrentInfo) {
      void api.playback.stopSession(previousSessionId)
    }

    this.target = target
    if (!preserveCurrentInfo) {
      this.info = null
      this.loading = true
    }
    this.error = null

    try {
      const info = await api.playback.info(target.jellyfinId, {
        episodeId: target.episodeId,
        audioStreamIndex: target.audioStreamIndex,
        maxBitrate: target.maxBitrate,
      })
      if (version !== this.openVersion) {
        void api.playback.stopSession(info.play_session_id)
        return
      }
      if (previousSessionId && preserveCurrentInfo) {
        void api.playback.stopSession(previousSessionId)
      }
      this.info = info
    } catch (err) {
      if (version === this.openVersion) {
        this.error = formatApiError(err)
      }
    } finally {
      if (version === this.openVersion) {
        this.loading = false
      }
    }
  }

  close(): void {
    this.openVersion += 1
    const sessionId = this.info?.play_session_id
    this.target = null
    this.info = null
    this.loading = false
    this.error = null
    if (sessionId) {
      void api.playback.stopSession(sessionId)
    }
  }
}

import { isTizenRuntime } from '../platform'

/** Audio or subtitle track reported by Samsung Tizen `webapis.avplay`. */
export interface AvplayTrackInfo {
  id: number
  kind: 'audio' | 'sub'
  title: string | null
  lang: string | null
  codec: string | null
  selected: boolean
}

/** Normalized playback snapshot emitted by the Tizen `AVPlay` bridge. */
export interface AvplayStateSnapshot {
  active: boolean
  paused: boolean
  buffering: boolean
  eof: boolean
  position: number
  duration: number
  subtitleText: string | null
  tracks: AvplayTrackInfo[]
  error: string | null
}

interface RawAvplayTrack {
  index: number
  type: 'VIDEO' | 'AUDIO' | 'TEXT'
  extra_info?: string
}

interface RawAvplayListener {
  onbufferingstart?: () => void
  onbufferingprogress?: (percent: number) => void
  onbufferingcomplete?: () => void
  oncurrentplaytime?: (currentTimeMs: number) => void
  onstreamcompleted?: () => void
  onerror?: (eventType: string) => void
  onsubtitlechange?: (durationMs: number, text: string) => void
}

interface SamsungAvplayApi {
  open: (url: string) => void
  close: () => void
  prepareAsync: (success: () => void, error?: (err: unknown) => void) => void
  play: () => void
  pause: () => void
  stop: () => void
  seekTo: (milliseconds: number, success?: () => void, error?: (err: unknown) => void) => void
  getState: () => string
  getDuration: () => number
  getCurrentTime: () => number
  getTotalTrackInfo: () => RawAvplayTrack[]
  getCurrentStreamInfo?: () => Array<{ index?: number; type?: string }>
  setSelectTrack: (type: 'AUDIO' | 'TEXT', index: number) => void
  setSilentSubtitle?: (isSilent: boolean) => void
  setDisplayRect: (x: number, y: number, width: number, height: number) => void
  setDisplayMethod?: (mode: string) => void
  setSpeed?: (speed: number) => void
  setListener: (listener: RawAvplayListener) => void
}

interface WebApisGlobal {
  avplay?: SamsungAvplayApi
}

function getAvplay(): SamsungAvplayApi | null {
  if (typeof window === 'undefined') return null
  const webapis = (window as { webapis?: WebApisGlobal }).webapis
  return webapis?.avplay ?? null
}

/** Returns true when Samsung's native `webapis.avplay` API is available in the Tizen runtime. */
export function hasTizenAvplay(): boolean {
  return isTizenRuntime() && getAvplay() !== null
}

function parseExtraInfo(raw?: string): Record<string, string> {
  if (!raw) return {}
  try {
    const parsed = JSON.parse(raw) as Record<string, unknown>
    const result: Record<string, string> = {}
    for (const key of Object.keys(parsed)) {
      const value = parsed[key]
      if (value !== null && value !== undefined) {
        result[key] = String(value)
      }
    }
    return result
  } catch {
    return {}
  }
}

function readTracks(avplay: SamsungAvplayApi): AvplayTrackInfo[] {
  let rawTracks: RawAvplayTrack[] = []
  try {
    rawTracks = avplay.getTotalTrackInfo() ?? []
  } catch {
    return []
  }

  let selectedAudio = -1
  let selectedText = -1
  try {
    const current = avplay.getCurrentStreamInfo?.() ?? []
    for (const stream of current) {
      if (stream.type === 'AUDIO' && typeof stream.index === 'number') {
        selectedAudio = stream.index
      } else if (stream.type === 'TEXT' && typeof stream.index === 'number') {
        selectedText = stream.index
      }
    }
  } catch {
    selectedAudio = -1
    selectedText = -1
  }

  const tracks: AvplayTrackInfo[] = []
  for (const track of rawTracks) {
    if (track.type !== 'AUDIO' && track.type !== 'TEXT') continue
    const info = parseExtraInfo(track.extra_info)
    const kind = track.type === 'AUDIO' ? 'audio' : 'sub'
    tracks.push({
      id: track.index,
      kind,
      title: info.name || info.title || info.track_lang || null,
      lang: info.track_lang || info.language || null,
      codec: info.fourCC || info.codec || null,
      selected: kind === 'audio' ? track.index === selectedAudio : track.index === selectedText,
    })
  }
  return tracks
}

function formatAvplayError(err: unknown): string {
  if (typeof err === 'string' && err.trim()) return err
  if (err && typeof err === 'object' && 'message' in err) {
    const msg = (err as { message?: unknown }).message
    if (typeof msg === 'string' && msg.trim()) return msg
  }
  return 'AVPlay playback failed'
}

let activeSessionId = 0
let currentSnapshot: AvplayStateSnapshot = {
  active: false,
  paused: true,
  buffering: false,
  eof: false,
  position: 0,
  duration: 0,
  subtitleText: null,
  tracks: [],
  error: null,
}
let snapshotListener: ((snapshot: AvplayStateSnapshot) => void) | null = null
let subtitleClearTimer: number | null = null

function clearSubtitleTimer(): void {
  if (subtitleClearTimer !== null) {
    window.clearTimeout(subtitleClearTimer)
    subtitleClearTimer = null
  }
}

function emitSnapshot(patch: Partial<AvplayStateSnapshot>): void {
  currentSnapshot = { ...currentSnapshot, ...patch }
  snapshotListener?.(currentSnapshot)
}

/** Stops and closes the active `AVPlay` session if one exists. */
export function avplayStop(): void {
  activeSessionId += 1
  clearSubtitleTimer()
  snapshotListener = null
  const avplay = getAvplay()
  if (avplay) {
    try {
      const state = avplay.getState()
      if (state === 'PLAYING' || state === 'PAUSED' || state === 'READY') {
        avplay.stop()
      }
    } catch {
      void 0
    }
    try {
      avplay.close()
    } catch {
      void 0
    }
  }
  currentSnapshot = {
    active: false,
    paused: true,
    buffering: false,
    eof: false,
    position: 0,
    duration: 0,
    subtitleText: null,
    tracks: [],
    error: null,
  }
}

/** Opens and starts hardware playback via `webapis.avplay`, emitting state snapshots. */
export function avplayLoad(
  url: string,
  startSeconds: number | null,
  onState: (snapshot: AvplayStateSnapshot) => void,
): void {
  const avplay = getAvplay()
  if (!avplay) {
    throw new Error('Samsung AVPlay API is not available')
  }

  avplayStop()
  const sessionId = activeSessionId
  snapshotListener = onState

  emitSnapshot({
    active: true,
    paused: true,
    buffering: true,
    eof: false,
    position: startSeconds && startSeconds > 0 ? startSeconds : 0,
    duration: 0,
    subtitleText: null,
    tracks: [],
    error: null,
  })

  try {
    avplay.open(url)
    avplay.setDisplayRect(0, 0, 1920, 1080)
    try {
      avplay.setDisplayMethod?.('PLAYER_DISPLAY_MODE_LETTER_BOX')
    } catch {
      void 0
    }

    avplay.setListener({
      onbufferingstart: () => {
        if (sessionId !== activeSessionId) return
        emitSnapshot({ buffering: true })
      },
      onbufferingcomplete: () => {
        if (sessionId !== activeSessionId) return
        emitSnapshot({ buffering: false })
      },
      oncurrentplaytime: (currentTimeMs: number) => {
        if (sessionId !== activeSessionId) return
        emitSnapshot({
          position: Math.max(0, currentTimeMs / 1000),
        })
      },
      onstreamcompleted: () => {
        if (sessionId !== activeSessionId) return
        emitSnapshot({
          paused: true,
          buffering: false,
          eof: true,
          subtitleText: null,
        })
      },
      onerror: (eventType: string) => {
        if (sessionId !== activeSessionId) return
        emitSnapshot({
          buffering: false,
          paused: true,
          error: `AVPlay error: ${eventType}`,
        })
      },
      onsubtitlechange: (durationMs: number, text: string) => {
        if (sessionId !== activeSessionId) return
        clearSubtitleTimer()
        const cleaned = text?.trim() || null
        emitSnapshot({ subtitleText: cleaned })
        if (cleaned && durationMs > 0) {
          subtitleClearTimer = window.setTimeout(() => {
            if (sessionId === activeSessionId) {
              emitSnapshot({ subtitleText: null })
            }
          }, durationMs)
        }
      },
    })

    avplay.prepareAsync(
      () => {
        if (sessionId !== activeSessionId) return
        let durationSeconds = 0
        try {
          durationSeconds = Math.max(0, avplay.getDuration() / 1000)
        } catch {
          durationSeconds = 0
        }
        const tracks = readTracks(avplay)
        if (startSeconds !== null && startSeconds > 0.5) {
          try {
            avplay.seekTo(Math.round(startSeconds * 1000))
          } catch {
            void 0
          }
        }
        try {
          avplay.play()
          emitSnapshot({
            paused: false,
            buffering: false,
            duration: durationSeconds,
            tracks,
          })
        } catch (err) {
          emitSnapshot({
            paused: true,
            buffering: false,
            error: formatAvplayError(err),
          })
        }
      },
      (err: unknown) => {
        if (sessionId !== activeSessionId) return
        emitSnapshot({
          paused: true,
          buffering: false,
          error: formatAvplayError(err),
        })
      },
    )
  } catch (err) {
    emitSnapshot({
      paused: true,
      buffering: false,
      error: formatAvplayError(err),
    })
  }
}

export function avplaySetPaused(paused: boolean): void {
  const avplay = getAvplay()
  if (!avplay) return
  try {
    if (paused) {
      avplay.pause()
    } else {
      avplay.play()
    }
    emitSnapshot({ paused })
  } catch {
    void 0
  }
}

export function avplaySeek(seconds: number): void {
  const avplay = getAvplay()
  if (!avplay) return
  const clamped = Math.max(0, seconds)
  try {
    avplay.seekTo(Math.round(clamped * 1000))
    emitSnapshot({ position: clamped, eof: false })
  } catch {
    void 0
  }
}

export function avplaySetSpeed(rate: number): void {
  const avplay = getAvplay()
  if (!avplay?.setSpeed) return
  try {
    avplay.setSpeed(rate)
  } catch {
    void 0
  }
}

export function avplaySetAudioTrack(index: number): void {
  const avplay = getAvplay()
  if (!avplay) return
  try {
    avplay.setSelectTrack('AUDIO', index)
  } catch {
    void 0
  }
}

export function avplaySetSubtitleTrack(index: number | null): void {
  const avplay = getAvplay()
  if (!avplay) return
  try {
    if (index === null) {
      avplay.setSilentSubtitle?.(true)
      emitSnapshot({ subtitleText: null })
      return
    }
    avplay.setSelectTrack('TEXT', index)
    avplay.setSilentSubtitle?.(false)
  } catch {
    void 0
  }
}

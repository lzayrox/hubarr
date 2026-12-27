/** Audio or subtitle track emitted by the embedded `libmpv` runtime. */
export interface MpvTrackInfo {
  id: number
  kind: 'audio' | 'sub'
  title: string | null
  lang: string | null
  codec: string | null
  selected: boolean
}

/** Periodic playback snapshot emitted by the desktop `libmpv` host. */
export interface MpvStateSnapshot {
  active: boolean
  paused: boolean
  buffering: boolean
  eof: boolean
  position: number
  duration: number
  volume: number
  muted: boolean
  speed: number
  fullscreen: boolean
  tracks: MpvTrackInfo[]
}

/** Load parameters forwarded to `libmpv` for direct or HLS stream playback. */
export interface MpvLoadOptions {
  url: string
  headers?: string[]
  start_seconds?: number | null
  audio_track_id?: number | null
  subtitle_track_id?: number | null
}

interface TauriGlobal {
  core: {
    invoke: <T = unknown>(cmd: string, args?: Record<string, unknown>) => Promise<T>
  }
  event: {
    listen: <T = unknown>(
      event: string,
      handler: (event: { payload: T }) => void,
    ) => Promise<() => void>
  }
}

interface QtMpvBridge {
  load: (options: MpvLoadOptions) => void
  setPaused: (paused: boolean) => void
  seek: (seconds: number) => void
  setVolume: (volume: number) => void
  setMuted: (muted: boolean) => void
  setSpeed: (speed: number) => void
  setAudioTrack: (id: number) => void
  setSubtitleTrack: (id: number) => void
  toggleFullscreen: () => void
  stop: () => void
  stateChanged: {
    connect: (cb: (state: MpvStateSnapshot) => void) => void
    disconnect: (cb: (state: MpvStateSnapshot) => void) => void
  }
}

function getTauriGlobal(): TauriGlobal | null {
  if (typeof window === 'undefined') return null
  const candidate = (window as unknown as { __TAURI__?: Partial<TauriGlobal> }).__TAURI__
  if (!candidate?.core?.invoke || !candidate?.event?.listen) return null
  return candidate as TauriGlobal
}

function getQtBridge(): QtMpvBridge | null {
  if (typeof window === 'undefined') return null
  return (window as unknown as { __HUBARR_QT__?: QtMpvBridge }).__HUBARR_QT__ ?? null
}

/** Returns true when executing inside either the QtWebEngine or Tauri `libmpv` desktop host. */
export function hasNativeMpv(): boolean {
  if (typeof window === 'undefined') return false
  return getQtBridge() !== null || 'qt' in window || getTauriGlobal() !== null
}

/** Returns true only on the Tauri Linux host that docks controls below `GtkGLArea`. */
export function isDockedNativeMpv(): boolean {
  return getQtBridge() === null && !('qt' in (typeof window !== 'undefined' ? window : {})) && getTauriGlobal() !== null
}

async function waitForQtBridge(): Promise<QtMpvBridge | null> {
  const existing = getQtBridge()
  if (existing) return existing
  if (typeof window === 'undefined' || !('qt' in window)) return null
  return new Promise((resolve) => {
    const onReady = () => {
      window.removeEventListener('hubarr-qt-ready', onReady)
      resolve(getQtBridge())
    }
    window.addEventListener('hubarr-qt-ready', onReady)
    window.setTimeout(() => {
      window.removeEventListener('hubarr-qt-ready', onReady)
      resolve(getQtBridge())
    }, 3000)
  })
}

async function invokeTauri<T = void>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const tauri = getTauriGlobal()
  if (!tauri) {
    throw new Error('Native libmpv bridge is not available')
  }
  return tauri.core.invoke<T>(cmd, args)
}

export async function mpvLoad(options: MpvLoadOptions): Promise<void> {
  const qt = await waitForQtBridge()
  if (qt) {
    qt.load(options)
    return
  }
  return invokeTauri('mpv_load', { options })
}

export function mpvSetPaused(paused: boolean): Promise<void> {
  const qt = getQtBridge()
  if (qt) {
    qt.setPaused(paused)
    return Promise.resolve()
  }
  return invokeTauri('mpv_set_paused', { paused })
}

export function mpvSeek(seconds: number): Promise<void> {
  const qt = getQtBridge()
  if (qt) {
    qt.seek(seconds)
    return Promise.resolve()
  }
  return invokeTauri('mpv_seek', { seconds })
}

export function mpvSetVolume(volume: number): Promise<void> {
  const qt = getQtBridge()
  if (qt) {
    qt.setVolume(volume)
    return Promise.resolve()
  }
  return invokeTauri('mpv_set_volume', { volume })
}

export function mpvSetMuted(muted: boolean): Promise<void> {
  const qt = getQtBridge()
  if (qt) {
    qt.setMuted(muted)
    return Promise.resolve()
  }
  return invokeTauri('mpv_set_muted', { muted })
}

export function mpvSetSpeed(speed: number): Promise<void> {
  const qt = getQtBridge()
  if (qt) {
    qt.setSpeed(speed)
    return Promise.resolve()
  }
  return invokeTauri('mpv_set_speed', { speed })
}

export function mpvSetAudioTrack(id: number): Promise<void> {
  const qt = getQtBridge()
  if (qt) {
    qt.setAudioTrack(id)
    return Promise.resolve()
  }
  return invokeTauri('mpv_set_audio_track', { id })
}

export function mpvSetSubtitleTrack(id: number | null): Promise<void> {
  const qt = getQtBridge()
  if (qt) {
    qt.setSubtitleTrack(id === null ? -1 : id)
    return Promise.resolve()
  }
  return invokeTauri('mpv_set_subtitle_track', { id })
}

export function mpvSetControlsHeight(height: number): Promise<void> {
  if (getQtBridge()) return Promise.resolve()
  return invokeTauri('mpv_set_controls_height', { height })
}

export function mpvToggleFullscreen(): Promise<void> {
  const qt = getQtBridge()
  if (qt) {
    qt.toggleFullscreen()
    return Promise.resolve()
  }
  return invokeTauri('mpv_toggle_fullscreen')
}

export function mpvStop(): Promise<void> {
  const qt = getQtBridge()
  if (qt) {
    qt.stop()
    return Promise.resolve()
  }
  return invokeTauri('mpv_stop')
}

export async function listenMpvState(
  handler: (snapshot: MpvStateSnapshot) => void,
): Promise<() => void> {
  const qt = await waitForQtBridge()
  if (qt) {
    qt.stateChanged.connect(handler)
    return () => qt.stateChanged.disconnect(handler)
  }
  const tauri = getTauriGlobal()
  if (!tauri) return () => undefined
  return tauri.event.listen<MpvStateSnapshot>('mpv://state', (event) => {
    handler(event.payload)
  })
}

export async function listenMpvActivity(handler: () => void): Promise<() => void> {
  if (getQtBridge() || (typeof window !== 'undefined' && 'qt' in window)) {
    return () => undefined
  }
  const tauri = getTauriGlobal()
  if (!tauri) return () => undefined
  return tauri.event.listen('mpv://activity', () => {
    handler()
  })
}

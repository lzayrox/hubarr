/** Audio or subtitle track emitted by the embedded `libmpv` runtime. */
export interface MpvTrackInfo {
  id: number
  kind: 'audio' | 'sub'
  title: string | null
  lang: string | null
  codec: string | null
  selected: boolean
}

/** Periodic playback snapshot emitted by the Tauri `libmpv` host. */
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

/** Load parameters forwarded to `mpv_load` for direct or HLS stream playback. */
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

function getTauriGlobal(): TauriGlobal | null {
  if (typeof window === 'undefined') return null
  const candidate = (window as unknown as { __TAURI__?: Partial<TauriGlobal> }).__TAURI__
  if (!candidate?.core?.invoke || !candidate?.event?.listen) return null
  return candidate as TauriGlobal
}

/** Returns true when executing inside a Tauri host exposing the embedded `libmpv` bridge. */
export function hasNativeMpv(): boolean {
  return getTauriGlobal() !== null
}

async function invokeMpv<T = void>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const tauri = getTauriGlobal()
  if (!tauri) {
    throw new Error('Native libmpv bridge is not available')
  }
  return tauri.core.invoke<T>(cmd, args)
}

export function mpvLoad(options: MpvLoadOptions): Promise<void> {
  return invokeMpv('mpv_load', { options })
}

export function mpvSetPaused(paused: boolean): Promise<void> {
  return invokeMpv('mpv_set_paused', { paused })
}

export function mpvSeek(seconds: number): Promise<void> {
  return invokeMpv('mpv_seek', { seconds })
}

export function mpvSetVolume(volume: number): Promise<void> {
  return invokeMpv('mpv_set_volume', { volume })
}

export function mpvSetMuted(muted: boolean): Promise<void> {
  return invokeMpv('mpv_set_muted', { muted })
}

export function mpvSetSpeed(speed: number): Promise<void> {
  return invokeMpv('mpv_set_speed', { speed })
}

export function mpvSetAudioTrack(id: number): Promise<void> {
  return invokeMpv('mpv_set_audio_track', { id })
}

export function mpvSetSubtitleTrack(id: number | null): Promise<void> {
  return invokeMpv('mpv_set_subtitle_track', { id })
}

export function mpvSetControlsHeight(height: number): Promise<void> {
  return invokeMpv('mpv_set_controls_height', { height })
}

export function mpvToggleFullscreen(): Promise<void> {
  return invokeMpv('mpv_toggle_fullscreen')
}

export function mpvStop(): Promise<void> {
  return invokeMpv('mpv_stop')
}

export async function listenMpvState(
  handler: (snapshot: MpvStateSnapshot) => void,
): Promise<() => void> {
  const tauri = getTauriGlobal()
  if (!tauri) return () => undefined
  return tauri.event.listen<MpvStateSnapshot>('mpv://state', (event) => {
    handler(event.payload)
  })
}

export async function listenMpvActivity(handler: () => void): Promise<() => void> {
  const tauri = getTauriGlobal()
  if (!tauri) return () => undefined
  return tauri.event.listen('mpv://activity', () => {
    handler()
  })
}

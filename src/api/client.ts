import type {
  CreateRequest,
  CreateUserPayload,
  DiscoverParams,
  HealthResponse,
  IndexedMediaItem,
  JellyfinSyncReport,
  LoginPayload,
  LoginResponse,
  ManagedUser,
  MediaRequest,
  MediaType,
  MeResponse,
  PlaybackInfo,
  PlaybackOptions,
  PlaybackProgressPayload,
  ProviderKind,
  ProviderStatus,
  ReconciliationReport,
  ResumeItem,
  SeriesEpisodesResponse,
  SetupJellyfinPayload,
  SetupJellyfinResponse,
  SetupStatusResponse,
  StoredReconciliationEvent,
  TestProviderPayload,
  TestProviderResponse,
  UnifiedMediaDetails,
  UnifiedMediaItem,
  UnmatchedLibraryItem,
  UpdateProviderPayload,
} from './types'

const STORAGE_KEY = 'hubarr.apiBaseUrl'
const SESSION_TOKEN_KEY = 'hubarr.sessionToken'
const DEVICE_ID_KEY = 'hubarr.deviceId'

let unauthorizedHandler: (() => void) | null = null

/** Error raised by failed HTTP calls preserving the upstream status code. */
export class ApiError extends Error {
  constructor(
    public readonly status: number,
    message: string,
  ) {
    super(message)
    this.name = 'ApiError'
  }
}

/** Registers a callback invoked whenever a protected API request returns HTTP 401. */
export function setUnauthorizedHandler(handler: (() => void) | null): void {
  unauthorizedHandler = handler
}

/** Stores or clears an optional Bearer token used by desktop/remote clients. */
export function setSessionToken(token: string | null): void {
  if (typeof localStorage === 'undefined') return
  if (token) {
    localStorage.setItem(SESSION_TOKEN_KEY, token)
  } else {
    localStorage.removeItem(SESSION_TOKEN_KEY)
  }
}

function getSessionToken(): string | null {
  if (typeof localStorage === 'undefined') return null
  return localStorage.getItem(SESSION_TOKEN_KEY)?.trim() || null
}

function createDeviceId(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID()
  }
  return `dev-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 12)}`
}

/** Returns a stable per-installation device identifier persisted in `localStorage`. */
export function getDeviceId(): string {
  if (typeof localStorage === 'undefined') return createDeviceId()
  const existing = localStorage.getItem(DEVICE_ID_KEY)?.trim()
  if (existing) return existing
  const generated = createDeviceId()
  localStorage.setItem(DEVICE_ID_KEY, generated)
  return generated
}

/** Returns the active backend base URL (empty for same-origin web, configurable for Tauri). */
export function getApiBaseUrl(): string {
  const saved = typeof localStorage !== 'undefined' ? localStorage.getItem(STORAGE_KEY) : null
  const raw = saved?.trim() || import.meta.env.VITE_API_BASE_URL?.trim() || ''
  return raw.replace(/\/+$/, '')
}

/** Saves or clears the backend base URL override used by desktop/remote clients. */
export function setApiBaseUrl(url: string): void {
  const normalized = url.trim().replace(/\/+$/, '')
  if (normalized) {
    localStorage.setItem(STORAGE_KEY, normalized)
  } else {
    localStorage.removeItem(STORAGE_KEY)
  }
}

/** Returns HTTP Authorization headers formatted for native players such as `libmpv`. */
export function getAuthHeaders(): string[] {
  const token = getApiBaseUrl() ? getSessionToken() : null
  return token ? [`Authorization: Bearer ${token}`] : []
}

function getAuthorizationHeader(): Record<string, string> {
  const token = getApiBaseUrl() ? getSessionToken() : null
  return token ? { Authorization: `Bearer ${token}` } : {}
}

async function request<T>(
  path: string,
  init?: RequestInit & { skipUnauthorized?: boolean },
): Promise<T> {
  const url = `${getApiBaseUrl()}${path}`
  const { skipUnauthorized, ...fetchInit } = init ?? {}
  const headers: Record<string, string> = {
    'Content-Type': 'application/json',
    ...getAuthorizationHeader(),
    ...(fetchInit.headers as Record<string, string> | undefined),
  }

  const response = await fetch(url, {
    ...fetchInit,
    credentials: 'same-origin',
    headers,
  })

  if (!response.ok) {
    let message = `HTTP ${response.status}`
    try {
      const body = (await response.json()) as { error?: string }
      if (body?.error) message = body.error
    } catch {
      const text = await response.text().catch(() => '')
      if (text) message = text
    }
    if (response.status === 401 && !skipUnauthorized) {
      unauthorizedHandler?.()
    }
    throw new ApiError(response.status, message)
  }

  if (response.status === 204) {
    return undefined as T
  }

  return (await response.json()) as T
}

function appendMediaToken(url: string): string {
  const token = getApiBaseUrl() ? getSessionToken() : null
  if (!token) return url
  const separator = url.includes('?') ? '&' : '?'
  return `${url}${separator}token=${encodeURIComponent(token)}`
}

/** Returns the proxied image URL for a Jellyfin library item. */
export function jellyfinImageUrl(jellyfinId: string, kind: 'primary' | 'backdrop' = 'primary'): string {
  return appendMediaToken(`${getApiBaseUrl()}/api/v1/images/jellyfin/${encodeURIComponent(jellyfinId)}/${kind}`)
}

/** Returns the proxied WebVTT subtitle URL for a Jellyfin media source stream index. */
export function jellyfinSubtitleUrl(
  jellyfinId: string,
  mediaSourceId: string,
  streamIndex: number,
): string {
  return appendMediaToken(
    `${getApiBaseUrl()}/api/v1/subtitles/jellyfin/${encodeURIComponent(jellyfinId)}/${encodeURIComponent(mediaSourceId)}/${streamIndex}.vtt`,
  )
}

/** Returns the proxied raw ASS/SSA subtitle URL for `jassub` styled anime rendering. */
export function jellyfinSubtitleAssUrl(
  jellyfinId: string,
  mediaSourceId: string,
  streamIndex: number,
): string {
  return appendMediaToken(
    `${getApiBaseUrl()}/api/v1/subtitles/jellyfin/${encodeURIComponent(jellyfinId)}/${encodeURIComponent(mediaSourceId)}/${streamIndex}/raw`,
  )
}

/** Resolves a backend-relative media stream path against the configured API base URL. */
export function resolveApiUrl(path: string): string {
  if (/^https?:\/\//i.test(path)) return path
  return appendMediaToken(`${getApiBaseUrl()}${path}`)
}

/** Converts unknown API or transport errors into a user-facing message. */
export function formatApiError(err: unknown): string {
  if (err instanceof Error) return err.message
  if (typeof err === 'string') return err
  return 'Unexpected error'
}

export const api = {
  health: () => request<HealthResponse>('/health', { skipUnauthorized: true }),

  setupStatus: () =>
    request<SetupStatusResponse>('/api/v1/setup/status', { skipUnauthorized: true }),

  setupJellyfin: (payload: SetupJellyfinPayload) =>
    request<SetupJellyfinResponse>('/api/v1/setup/jellyfin', {
      method: 'POST',
      body: JSON.stringify(payload),
      skipUnauthorized: true,
    }),

  login: (payload: LoginPayload) =>
    request<LoginResponse>('/api/v1/auth/login', {
      method: 'POST',
      body: JSON.stringify(payload),
      skipUnauthorized: true,
    }),

  logout: () =>
    request<void>('/api/v1/auth/logout', {
      method: 'POST',
      skipUnauthorized: true,
    }),

  me: () => request<MeResponse>('/api/v1/auth/me', { skipUnauthorized: true }),

  getTrending: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/trending?page=${page}`),

  getPopularMovies: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/movies/popular?page=${page}`),

  getUpcomingMovies: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/movies/upcoming?page=${page}`),

  getPopularSeries: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/series/popular?page=${page}`),

  getUpcomingSeries: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/series/upcoming?page=${page}`),

  getAnimeMovies: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/anime/movies?page=${page}`),

  getAnimeSeries: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/anime/series?page=${page}`),

  discover: (params: DiscoverParams) => {
    const query = new URLSearchParams({
      type: params.type,
      page: String(params.page ?? 1),
    })
    if (params.genre) query.set('genre', params.genre)
    if (params.language) query.set('language', params.language)
    if (params.sort) query.set('sort', params.sort)
    if (params.studio !== undefined) query.set('studio', String(params.studio))
    if (params.network !== undefined) query.set('network', String(params.network))
    return request<UnifiedMediaItem[]>(`/api/v1/catalog/discover?${query.toString()}`)
  },

  getByStudio: (studioId: number, page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/studios/${studioId}?page=${page}`),

  getByNetwork: (networkId: number, page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/networks/${networkId}?page=${page}`),

  search: (query: string, page = 1) => {
    const params = new URLSearchParams({ q: query, page: String(page) })
    return request<UnifiedMediaItem[]>(`/api/v1/catalog/search?${params.toString()}`)
  },

  getLibrary: () => request<IndexedMediaItem[]>('/api/v1/catalog/library'),

  getDetails: (mediaType: MediaType, tmdbId: number) =>
    request<UnifiedMediaDetails>(`/api/v1/catalog/details/${mediaType}/${tmdbId}`),

  getRecommendations: (mediaType: MediaType, tmdbId: number, page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/recommendations/${mediaType}/${tmdbId}?page=${page}`),

  getSeriesEpisodes: (tmdbId: number, season?: number) => {
    const query = season !== undefined ? `?season=${season}` : ''
    return request<SeriesEpisodesResponse>(`/api/v1/series/${tmdbId}/episodes${query}`)
  },

  listRequests: () => request<MediaRequest[]>('/api/v1/requests'),

  createRequest: (payload: CreateRequest) =>
    request<MediaRequest>('/api/v1/requests', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  searchArrItem: (mediaType: MediaType, arrId: number) =>
    request<{ ok: boolean; media_type: MediaType; arr_id: number }>(
      `/api/v1/arr/${mediaType}/${arrId}/search`,
      { method: 'POST' },
    ),

  syncJellyfin: () =>
    request<JellyfinSyncReport>('/api/v1/sync/jellyfin', { method: 'POST' }),

  reconcile: () =>
    request<ReconciliationReport>('/api/v1/reconcile', { method: 'POST' }),

  listEvents: (limit = 50) =>
    request<StoredReconciliationEvent[]>(`/api/v1/reconcile/events?limit=${limit}`),

  listUnmatched: () => request<UnmatchedLibraryItem[]>('/api/v1/reconcile/unmatched'),

  listProviders: () => request<ProviderStatus[]>('/api/v1/admin/providers'),

  updateProvider: (provider: ProviderKind, payload: UpdateProviderPayload) =>
    request<ProviderStatus>(`/api/v1/admin/providers/${encodeURIComponent(provider)}`, {
      method: 'PUT',
      body: JSON.stringify(payload),
    }),

  resetProvider: (provider: ProviderKind) =>
    request<ProviderStatus>(`/api/v1/admin/providers/${encodeURIComponent(provider)}`, {
      method: 'DELETE',
    }),

  testProvider: (provider: ProviderKind, payload: TestProviderPayload = {}) =>
    request<TestProviderResponse>(`/api/v1/admin/providers/${encodeURIComponent(provider)}/test`, {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  listUsers: () => request<ManagedUser[]>('/api/v1/admin/users'),

  createUser: (payload: CreateUserPayload) =>
    request<ManagedUser>('/api/v1/admin/users', {
      method: 'POST',
      body: JSON.stringify(payload),
    }),

  deleteUser: (externalUserId: string) =>
    request<void>(`/api/v1/admin/users/${encodeURIComponent(externalUserId)}`, {
      method: 'DELETE',
    }),

  getPlaybackInfo: (jellyfinId: string, options?: PlaybackOptions) => {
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
      `/api/v1/playback/${encodeURIComponent(jellyfinId)}${query ? `?${query}` : ''}`,
    )
  },

  getResumeItems: () => request<ResumeItem[]>('/api/v1/playback/resume'),

  reportPlaybackProgress: (payload: PlaybackProgressPayload) =>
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

  stopPlaybackSession: (playSessionId: string) =>
    fetch(`${getApiBaseUrl()}/api/v1/playback/session/${encodeURIComponent(playSessionId)}`, {
      method: 'DELETE',
      credentials: 'same-origin',
      keepalive: true,
      headers: getAuthorizationHeader(),
    }).catch(() => undefined),
}

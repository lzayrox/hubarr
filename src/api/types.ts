export type MediaType = 'movie' | 'series'

export type AvailabilityState =
  | 'available'
  | 'downloading'
  | 'pending_import'
  | 'missing_on_disk'
  | 'not_requested'

export type RequestStatus =
  | 'pending'
  | 'approved'
  | 'processing'
  | 'partially_available'
  | 'available'
  | 'declined'

export interface HealthResponse {
  version?: string
  status: string
  database: string
  storage_root: string
  storage_ready: boolean
  configured_services: {
    jellyfin: boolean
    seerr: boolean
    tmdb?: boolean
    radarr: boolean
    sonarr: boolean
  }
}

export interface CatalogItem {
  tmdb_id: number
  media_type: MediaType
  title: string
  overview: string | null
  release_year: number | null
  poster_url: string | null
  backdrop_url: string | null
  rating: number | null
}

export interface MediaDetails {
  item: CatalogItem
  tvdb_id: number | null
  imdb_id: string | null
  genres: string[]
  runtime_minutes: number | null
  season_count: number | null
}

export interface QueueItem {
  arr_item_id: number | null
  tmdb_id: number | null
  media_type: MediaType
  title: string
  status: string
  progress_percent: number
  eta_seconds: number | null
}

export interface UnifiedMediaItem {
  catalog: CatalogItem
  availability: AvailabilityState
  jellyfin_id: string | null
  request_status: RequestStatus | null
  queue: QueueItem | null
}

export interface UnifiedMediaDetails {
  details: MediaDetails
  availability: AvailabilityState
  jellyfin_id: string | null
  jellyfin_quality: string | null
  arr_id: number | null
  request_status: RequestStatus | null
  queue: QueueItem | null
}

export interface IndexedMediaItem {
  tmdb_id: number
  media_type: MediaType
  tvdb_id: number | null
  title: string
  overview: string | null
  release_year: number | null
  rating: number | null
  jellyfin_id: string | null
  jellyfin_path: string | null
  jellyfin_quality: string | null
  arr_id: number | null
  arr_has_file: boolean
  arr_monitored: boolean
  arr_path: string | null
  disk_exists: boolean | null
  availability: AvailabilityState
  request_status: RequestStatus | null
  last_seen_jellyfin: string | null
  last_seen_arr: string | null
  last_disk_check: string | null
  updated_at: string
}

export interface CreateRequest {
  tmdb_id: number
  media_type: MediaType
  seasons?: number[]
}

export interface MediaRequest {
  id: string
  tmdb_id: number
  media_type: MediaType
  status: RequestStatus
  requested_by: string | null
  created_at: string | null
}

export interface JellyfinSyncReport {
  total_fetched: number
  matched_count: number
  unmatched_count: number
}

export interface ReconciliationReport {
  mount_ready: boolean
  arr_items_seen: number
  reconciled_count: number
  missing_on_disk: number
  pending_import: number
  jellyfin_refreshes_triggered: number
  arr_rescans_triggered: number
  events_recorded: number
}

export interface StoredReconciliationEvent {
  id: number
  tmdb_id: number | null
  media_type: MediaType | null
  event_type: string
  detail: string
  created_at: string
}

export interface UnmatchedLibraryItem {
  jellyfin_id: string
  media_type: MediaType
  title: string
  path: string | null
  tvdb_id: number | null
}

export interface AudioTrack {
  index: number
  language: string | null
  title: string | null
  codec: string | null
  channels: number | null
  is_default: boolean
}

export interface SubtitleTrack {
  index: number
  language: string | null
  title: string | null
  codec: string | null
  is_default: boolean
  is_text: boolean
}

export interface EpisodeDescriptor {
  id: string
  name: string | null
  season_number: number | null
  episode_number: number | null
  duration_seconds: number | null
}

export interface PlaybackInfo {
  jellyfin_id: string
  series_id: string | null
  next_episode_id: string | null
  episodes: EpisodeDescriptor[]
  play_session_id: string
  media_source_id: string
  title: string | null
  duration_seconds: number | null
  resume_seconds: number | null
  mode: 'hls' | 'direct'
  hls_url: string
  direct_url: string
  selected_audio_index: number | null
  max_bitrate: number
  audio_tracks: AudioTrack[]
  subtitle_tracks: SubtitleTrack[]
}

export interface PlaybackOptions {
  episodeId?: string
  audioStreamIndex?: number
  maxBitrate?: number
}

export interface DiscoverParams {
  type: MediaType
  genre?: string
  language?: string
  sort?: string
  studio?: number
  network?: number
  page?: number
}

export interface AuthenticatedUser {
  provider: string
  external_user_id: string
  username: string
  is_admin: boolean
}

export interface LoginPayload {
  username: string
  password: string
  device_id?: string
  device_name?: string
}

export interface LoginResponse {
  user: AuthenticatedUser
  token: string
}

export interface MeResponse {
  user: AuthenticatedUser
}

export type ProviderKind = 'jellyfin' | 'tmdb' | 'seerr' | 'radarr' | 'sonarr'

export type ProviderConfigSource = 'database' | 'env' | 'none'

export interface ProviderStatus {
  provider: ProviderKind
  label: string
  role: string
  base_url: string
  has_api_key: boolean
  api_key_hint: string | null
  source: ProviderConfigSource
  updated_at: string | null
}

export interface UpdateProviderPayload {
  base_url: string
  api_key?: string
  clear_api_key?: boolean
}

export interface TestProviderPayload {
  base_url?: string
  api_key?: string
}

export interface TestProviderResponse {
  ok: boolean
  detail: string
}

export interface SetupStatusResponse {
  setup_required: boolean
  default_jellyfin_url: string
}

export interface SetupJellyfinPayload {
  base_url: string
  api_key: string
}

export interface SetupJellyfinResponse {
  ok: boolean
  server_name: string | null
}

export interface ManagedUser {
  external_user_id: string
  username: string
  is_admin: boolean
  is_disabled: boolean
  last_activity_date: string | null
}

export interface CreateUserPayload {
  username: string
  password: string
  is_admin: boolean
}

export type PlaybackProgressEvent = 'started' | 'progress' | 'stopped'

export interface PlaybackProgressPayload {
  item_id: string
  media_source_id: string
  play_session_id: string
  position_seconds: number
  is_paused: boolean
  event: PlaybackProgressEvent
}

export interface ResumeItem {
  jellyfin_id: string
  series_id: string | null
  episode_id: string | null
  tmdb_id: number | null
  media_type: MediaType
  title: string
  release_year: number | null
  poster_jellyfin_id: string
  position_seconds: number
  duration_seconds: number | null
  progress_percent: number
}

export interface SeasonSummary {
  season_number: number
  name: string
  episode_count: number
}

export interface SeriesEpisodeItem {
  id: string
  season_number: number
  episode_number: number
  name: string
  duration_seconds: number | null
  playable: boolean
  played: boolean
  resume_seconds: number | null
}

export interface SeriesEpisodesResponse {
  source: 'jellyfin' | 'tmdb' | 'none'
  seasons: SeasonSummary[]
  selected_season: number
  episodes: SeriesEpisodeItem[]
}

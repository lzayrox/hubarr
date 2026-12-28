import { request } from './http'
import type {
  DiscoverParams,
  IndexedMediaItem,
  MediaType,
  SeriesEpisodesResponse,
  UnifiedMediaDetails,
  UnifiedMediaItem,
} from './types'

export const catalogApi = {
  trending: (page = 1) => request<UnifiedMediaItem[]>(`/api/v1/catalog/trending?page=${page}`),

  popularMovies: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/movies/popular?page=${page}`),

  upcomingMovies: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/movies/upcoming?page=${page}`),

  popularSeries: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/series/popular?page=${page}`),

  upcomingSeries: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/series/upcoming?page=${page}`),

  animeMovies: (page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/anime/movies?page=${page}`),

  animeSeries: (page = 1) =>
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

  byStudio: (id: number, page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/studios/${id}?page=${page}`),

  byNetwork: (id: number, page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/networks/${id}?page=${page}`),

  search: (query: string, page = 1) => {
    const params = new URLSearchParams({ q: query, page: String(page) })
    return request<UnifiedMediaItem[]>(`/api/v1/catalog/search?${params.toString()}`)
  },

  library: () => request<IndexedMediaItem[]>('/api/v1/catalog/library'),

  details: (mediaType: MediaType, id: number) =>
    request<UnifiedMediaDetails>(`/api/v1/catalog/details/${mediaType}/${id}`),

  recommendations: (mediaType: MediaType, id: number, page = 1) =>
    request<UnifiedMediaItem[]>(`/api/v1/catalog/recommendations/${mediaType}/${id}?page=${page}`),

  episodes: (id: number, season?: number) => {
    const query = season !== undefined ? `?season=${season}` : ''
    return request<SeriesEpisodesResponse>(`/api/v1/series/${id}/episodes${query}`)
  },
}

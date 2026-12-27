import type { DiscoverParams } from '../api'
import { ANIME_STUDIOS, NETWORKS, STUDIOS, type DiscoverCompany } from './providers'

export type CatalogViewMode = 'movies' | 'series' | 'anime'

export interface DynamicRowConfig {
  id: string
  title: string
  params: DiscoverParams
}

export interface CatalogViewConfig {
  title: string
  companyTitle: string
  companies: DiscoverCompany[]
  rows: DynamicRowConfig[]
}

export const CATALOG_VIEW_CONFIGS: Record<CatalogViewMode, CatalogViewConfig> = {
  movies: {
    title: 'Movies',
    companyTitle: 'Studios',
    companies: STUDIOS,
    rows: [
      { id: 'movies-action', title: 'Action', params: { type: 'movie', genre: '28' } },
      { id: 'movies-scifi', title: 'Sci-Fi', params: { type: 'movie', genre: '878' } },
      { id: 'movies-thriller', title: 'Thriller', params: { type: 'movie', genre: '53' } },
      {
        id: 'movies-top-rated',
        title: 'Top Rated Movies',
        params: { type: 'movie', sort: 'vote_average.desc' },
      },
    ],
  },
  series: {
    title: 'Series',
    companyTitle: 'Networks',
    companies: NETWORKS,
    rows: [
      { id: 'series-drama', title: 'Drama', params: { type: 'series', genre: '18' } },
      { id: 'series-crime', title: 'Crime', params: { type: 'series', genre: '80' } },
      { id: 'series-comedy', title: 'Comedy', params: { type: 'series', genre: '35' } },
      {
        id: 'series-top-rated',
        title: 'Top Rated Series',
        params: { type: 'series', sort: 'vote_average.desc' },
      },
    ],
  },
  anime: {
    title: 'Anime',
    companyTitle: 'Anime Studios',
    companies: ANIME_STUDIOS,
    rows: [
      {
        id: 'anime-action',
        title: 'Action & Adventure',
        params: { type: 'series', genre: '16,10759', language: 'ja' },
      },
      {
        id: 'anime-scifi',
        title: 'Sci-Fi & Fantasy',
        params: { type: 'series', genre: '16,10765', language: 'ja' },
      },
      {
        id: 'anime-top-rated',
        title: 'Top Rated Anime',
        params: { type: 'series', genre: '16', language: 'ja', sort: 'vote_average.desc' },
      },
    ],
  },
}

import {
  api,
  formatApiError,
  type MediaType,
  type RequestStatus,
  type UnifiedMediaDetails,
  type UnifiedMediaItem,
} from '../api'
import { shuffleItems } from '../data/hero'
import type { DiscoverCompany } from '../data/providers'
import type { DynamicRowConfig } from '../data/views'

export interface ProviderFeedState {
  company: DiscoverCompany
  items: UnifiedMediaItem[]
  loading: boolean
}

export class CatalogState {
  trending: UnifiedMediaItem[] = []
  popularMovies: UnifiedMediaItem[] = []
  upcomingMovies: UnifiedMediaItem[] = []
  popularSeries: UnifiedMediaItem[] = []
  upcomingSeries: UnifiedMediaItem[] = []
  animeMovies: UnifiedMediaItem[] = []
  animeSeries: UnifiedMediaItem[] = []
  dynamicRows: Record<string, UnifiedMediaItem[]> = {}
  loadingRows: Record<string, boolean> = {}
  searchResults: UnifiedMediaItem[] = []
  searchQuery = ''
  selectedDetails: UnifiedMediaDetails | null = null
  providerFeed: ProviderFeedState | null = null
  loadingTrending = false
  loadingAnime = false
  loadingSearch = false
  loadingDetails = false
  error: string | null = null

  async loadTrending(page = 1, silent = false): Promise<void> {
    if (!silent) this.loadingTrending = true
    this.error = null
    try {
      this.trending = await api.catalog.trending(page)
    } catch (err) {
      this.error = formatApiError(err)
    } finally {
      if (!silent) this.loadingTrending = false
    }
  }

  async loadDiscover(silent = false): Promise<void> {
    if (!silent) this.loadingTrending = true
    this.error = null
    let lastError: string | null = null
    let succeeded = 0

    const run = async (
      task: () => Promise<UnifiedMediaItem[]>,
      assign: (items: UnifiedMediaItem[]) => void,
    ) => {
      try {
        const items = await task()
        assign(items)
        succeeded += 1
      } catch (err) {
        lastError = formatApiError(err)
      }
    }

    const trendingTask = run(
      () => api.catalog.trending(1),
      (items) => {
        this.trending = items
      },
    ).finally(() => {
      if (!silent) this.loadingTrending = false
    })

    await Promise.all([
      trendingTask,
      run(
        () => api.catalog.popularMovies(1),
        (items) => {
          this.popularMovies = items
        },
      ),
      run(
        () => api.catalog.upcomingMovies(1),
        (items) => {
          this.upcomingMovies = items
        },
      ),
      run(
        () => api.catalog.popularSeries(1),
        (items) => {
          this.popularSeries = items
        },
      ),
      run(
        () => api.catalog.upcomingSeries(1),
        (items) => {
          this.upcomingSeries = items
        },
      ),
    ])

    if (succeeded === 0 && lastError) {
      this.error = lastError
    }
  }

  async loadAnime(silent = false): Promise<void> {
    if (!silent) this.loadingAnime = true
    this.error = null
    let lastError: string | null = null
    let succeeded = 0

    const run = async (
      task: () => Promise<UnifiedMediaItem[]>,
      assign: (items: UnifiedMediaItem[]) => void,
    ) => {
      try {
        const items = await task()
        assign(items)
        succeeded += 1
      } catch (err) {
        lastError = formatApiError(err)
      }
    }

    await Promise.all([
      run(
        () => api.catalog.animeSeries(1),
        (items) => {
          this.animeSeries = items
        },
      ),
      run(
        () => api.catalog.animeMovies(1),
        (items) => {
          this.animeMovies = items
        },
      ),
    ])

    if (!silent) this.loadingAnime = false
    if (succeeded === 0 && lastError) {
      this.error = lastError
    }
  }

  async loadDynamicRows(configs: DynamicRowConfig[]): Promise<void> {
    const missing = configs.filter((cfg) => !this.dynamicRows[cfg.id]?.length && !this.loadingRows[cfg.id])
    if (!missing.length) return

    await Promise.allSettled(
      missing.map(async (cfg) => {
        this.loadingRows[cfg.id] = true
        try {
          const items = await api.catalog.discover(cfg.params)
          this.dynamicRows[cfg.id] = cfg.params.sort === 'vote_average.desc' ? items : shuffleItems(items)
        } catch {
          return
        } finally {
          this.loadingRows[cfg.id] = false
        }
      }),
    )
  }

  async loadProviderFeed(company: DiscoverCompany, page = 1): Promise<void> {
    this.providerFeed = { company, items: [], loading: true }
    this.error = null
    try {
      let items: UnifiedMediaItem[]
      if (company.mediaType) {
        items = await api.catalog.discover({
          type: company.mediaType,
          studio: company.kind === 'studio' ? company.id : undefined,
          network: company.kind === 'network' ? company.id : undefined,
          genre: company.genre,
          language: company.language,
          page,
        })
      } else {
        items =
          company.kind === 'studio'
            ? await api.catalog.byStudio(company.id, page)
            : await api.catalog.byNetwork(company.id, page)
      }
      if (this.providerFeed?.company.id !== company.id || this.providerFeed.company.kind !== company.kind) {
        return
      }
      this.providerFeed = { company, items, loading: false }
    } catch (err) {
      this.error = formatApiError(err)
      if (this.providerFeed?.company.id === company.id) {
        this.providerFeed = { company, items: [], loading: false }
      }
    }
  }

  clearProviderFeed(): void {
    this.providerFeed = null
  }

  async search(query: string, page = 1): Promise<void> {
    const trimmed = query.trim()
    this.searchQuery = trimmed
    if (!trimmed) {
      this.searchResults = []
      return
    }

    this.loadingSearch = true
    this.error = null
    try {
      const results = await api.catalog.search(trimmed, page)
      if (this.searchQuery !== trimmed) return
      this.searchResults = results
    } catch (err) {
      this.error = formatApiError(err)
    } finally {
      this.loadingSearch = false
    }
  }

  async loadDetails(mediaType: MediaType, tmdbId: number): Promise<UnifiedMediaDetails | null> {
    this.loadingDetails = true
    this.error = null
    try {
      const details = await api.catalog.details(mediaType, tmdbId)
      this.selectedDetails = details
      this.syncItemFromDetails(details)
      return details
    } catch (err) {
      this.error = formatApiError(err)
      return null
    } finally {
      this.loadingDetails = false
    }
  }

  clearDetails(): void {
    this.selectedDetails = null
  }

  syncItemFromDetails(details: UnifiedMediaDetails): void {
    const mediaType = details.details.item.media_type
    const tmdbId = details.details.item.tmdb_id
    this.forEachList((list) => {
      const target = list.find(
        (item) => item.catalog.media_type === mediaType && item.catalog.tmdb_id === tmdbId,
      )
      if (!target) return
      target.availability = details.availability
      target.request_status = details.request_status
      target.queue = details.availability === 'available' ? null : details.queue
      target.jellyfin_id = details.jellyfin_id ?? target.jellyfin_id
    })
  }

  setItemRequestStatus(mediaType: MediaType, tmdbId: number, status: RequestStatus): void {
    this.forEachList((list) => {
      const target = list.find(
        (item) => item.catalog.media_type === mediaType && item.catalog.tmdb_id === tmdbId,
      )
      if (target) target.request_status = status
    })
  }

  private forEachList(visitor: (list: UnifiedMediaItem[]) => void): void {
    visitor(this.trending)
    visitor(this.popularMovies)
    visitor(this.upcomingMovies)
    visitor(this.popularSeries)
    visitor(this.upcomingSeries)
    visitor(this.animeMovies)
    visitor(this.animeSeries)
    visitor(this.searchResults)
    for (const items of Object.values(this.dynamicRows)) {
      visitor(items)
    }
    if (this.providerFeed) visitor(this.providerFeed.items)
  }
}

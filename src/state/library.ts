import { api, formatApiError, type AvailabilityState, type IndexedMediaItem, type MediaType } from '../api'

export class LibraryState {
  items: IndexedMediaItem[] = []
  filterState: AvailabilityState | 'all' = 'all'
  filterType: MediaType | 'all' = 'all'
  loading = false
  error: string | null = null

  get filtered(): IndexedMediaItem[] {
    return this.items.filter((item) => {
      const matchesState = this.filterState === 'all' || item.availability === this.filterState
      const matchesType = this.filterType === 'all' || item.media_type === this.filterType
      return matchesState && matchesType
    })
  }

  async load(silent = false): Promise<void> {
    if (!silent) this.loading = true
    this.error = null
    try {
      this.items = await api.catalog.library()
    } catch (err) {
      this.error = formatApiError(err)
    } finally {
      if (!silent) this.loading = false
    }
  }

  setStateFilter(state: AvailabilityState | 'all'): void {
    this.filterState = state
  }

  setTypeFilter(mediaType: MediaType | 'all'): void {
    this.filterType = mediaType
  }
}

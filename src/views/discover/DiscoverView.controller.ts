import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  api,
  mediaImageUrl,
  type IndexedMediaItem,
  type MediaType,
  type ResumeItem,
  type UnifiedMediaItem,
} from '../../api'
import { buildMixedHeroSlides } from '../../data/hero'
import { NETWORKS, STUDIOS, type DiscoverCompany } from '../../data/providers'
import { playbackProvider } from '../../providers/playback'
import { appState } from '../../state'

function itemKey(item: UnifiedMediaItem): string {
  return `${item.catalog.media_type}-${item.catalog.tmdb_id}`
}

function routeMediaSegment(mediaType: MediaType): 'movie' | 'tv' {
  return mediaType === 'series' ? 'tv' : 'movie'
}

function indexedToUnified(item: IndexedMediaItem): UnifiedMediaItem {
  return {
    catalog: {
      tmdb_id: item.tmdb_id,
      media_type: item.media_type,
      title: item.title,
      overview: item.overview,
      release_year: item.release_year,
      poster_url: item.jellyfin_id ? mediaImageUrl(item.jellyfin_id, 'primary') : null,
      backdrop_url: item.jellyfin_id ? mediaImageUrl(item.jellyfin_id, 'backdrop') : null,
      rating: item.rating,
    },
    availability: item.availability,
    jellyfin_id: item.jellyfin_id,
    request_status: item.request_status,
    queue: null,
  }
}

/** Controller composable managing DiscoverView data loading, hero slides, modal routing, and actions. */
export function useDiscover() {
  const route = useRoute()
  const router = useRouter()

  const requestingKey = ref<string | null>(null)
  const selectedItem = ref<UnifiedMediaItem | null>(null)
  const heroSlides = ref<UnifiedMediaItem[]>([])
  const becauseRow = ref<{ title: string; items: UnifiedMediaItem[] } | null>(null)
  const resumeItems = ref<ResumeItem[]>([])

  const availableItems = computed<UnifiedMediaItem[]>(() =>
    appState.library.items
      .filter((item) => item.availability === 'available')
      .map(indexedToUnified),
  )

  const hasExternalCatalog = computed(
    () =>
      appState.catalog.trending.length > 0 ||
      appState.catalog.popularMovies.length > 0 ||
      appState.catalog.upcomingMovies.length > 0 ||
      appState.catalog.popularSeries.length > 0 ||
      appState.catalog.upcomingSeries.length > 0,
  )

  const isHeroLoading = computed(
    () => !heroSlides.value.length && (appState.library.loading || appState.catalog.loadingTrending),
  )

  function findLoadedItem(mediaType: MediaType, id: number): UnifiedMediaItem | null {
    const lists: UnifiedMediaItem[][] = [
      availableItems.value,
      appState.catalog.trending,
      appState.catalog.popularMovies,
      appState.catalog.upcomingMovies,
      appState.catalog.popularSeries,
      appState.catalog.upcomingSeries,
      appState.catalog.searchResults,
      appState.catalog.providerFeed?.items ?? [],
    ]
    for (const list of lists) {
      const match = list.find(
        (entry) => entry.catalog.media_type === mediaType && entry.catalog.tmdb_id === id,
      )
      if (match) return match
    }
    return null
  }

  function handleSelect(item: UnifiedMediaItem): void {
    selectedItem.value = item
    void router.push({
      name: routeMediaSegment(item.catalog.media_type),
      params: { id: String(item.catalog.tmdb_id) },
    })
  }

  function handleCloseModal(): void {
    selectedItem.value = null
    appState.catalog.clearDetails()
    if (route.name === 'movie' || route.name === 'tv') {
      void router.push({ name: 'discover' })
    }
  }

  function handleSelectCompany(company: DiscoverCompany): void {
    void router.push({
      name: 'brand',
      params: { kind: company.kind, id: String(company.id) },
    })
  }

  function handlePlay(item: UnifiedMediaItem): void {
    const jellyfinId =
      selectedItem.value && itemKey(selectedItem.value) === itemKey(item)
        ? (appState.catalog.selectedDetails?.jellyfin_id ?? item.jellyfin_id)
        : item.jellyfin_id
    if (!jellyfinId) return

    selectedItem.value = null
    appState.catalog.clearDetails()

    if (playbackProvider.canPlayEmbedded()) {
      void router.push({
        name: 'watch',
        params: {
          type: routeMediaSegment(item.catalog.media_type),
          id: String(item.catalog.tmdb_id),
        },
      })
      return
    }

    void playbackProvider.play({
      jellyfinId,
      title: item.catalog.title,
      mediaType: item.catalog.media_type,
      tmdbId: item.catalog.tmdb_id,
    })
  }

  async function handleRequest(item: UnifiedMediaItem): Promise<void> {
    const key = itemKey(item)
    if (requestingKey.value) return
    requestingKey.value = key
    try {
      const created = await appState.requests.create({
        tmdb_id: item.catalog.tmdb_id,
        media_type: item.catalog.media_type,
      })
      if (created) {
        appState.catalog.setItemRequestStatus(
          item.catalog.media_type,
          item.catalog.tmdb_id,
          created.status,
        )
        if (appState.catalog.selectedDetails?.details.item.tmdb_id === item.catalog.tmdb_id) {
          appState.catalog.selectedDetails.request_status = created.status
        }
        appState.notifications.success(`Requested "${item.catalog.title}".`)
      } else {
        appState.notifications.error(
          `Could not request "${item.catalog.title}": ${appState.requests.error ?? 'Unknown error'}`,
        )
      }
    } finally {
      requestingKey.value = null
    }
  }

  function handlePlayResume(entry: ResumeItem): void {
    if (!entry.tmdb_id) return
    void router.push({
      name: 'watch',
      params: {
        type: routeMediaSegment(entry.media_type),
        id: String(entry.tmdb_id),
      },
      query: entry.episode_id ? { ep: entry.episode_id } : undefined,
    })
  }

  async function loadResumeItems(): Promise<void> {
    try {
      resumeItems.value = await api.playback.resume()
    } catch {
      resumeItems.value = []
    }
  }

  function refreshHeroSlides(): void {
    heroSlides.value = buildMixedHeroSlides(
      availableItems.value,
      [
        ...appState.catalog.trending,
        ...appState.catalog.popularMovies,
        ...appState.catalog.popularSeries,
      ],
      8,
      4,
    )
  }

  async function loadBecauseRow(): Promise<void> {
    const pool = availableItems.value
    if (!pool.length) return
    const seed = pool[Math.floor(Math.random() * pool.length)]
    try {
      const items = await api.catalog.recommendations(seed.catalog.media_type, seed.catalog.tmdb_id)
      if (items.length) {
        becauseRow.value = { title: `More like ${seed.catalog.title}`, items }
      }
    } catch {
      becauseRow.value = null
    }
  }

  watch(
    () => [route.name, route.params.id] as const,
    async ([name, rawId]) => {
      if (name === 'movie' || name === 'tv') {
        const id = Number(rawId)
        if (!Number.isFinite(id)) return
        const mediaType: MediaType = name === 'tv' ? 'series' : 'movie'
        const known = findLoadedItem(mediaType, id)
        if (known) {
          selectedItem.value = known
        }
        appState.catalog.clearDetails()
        const loaded = await appState.catalog.loadDetails(mediaType, id)
        if (loaded && !selectedItem.value) {
          selectedItem.value = {
            catalog: loaded.details.item,
            availability: loaded.availability,
            jellyfin_id: loaded.jellyfin_id,
            request_status: loaded.request_status,
            queue: loaded.queue,
          }
        }
        return
      }

      if (name === 'discover') {
        selectedItem.value = null
        appState.catalog.clearDetails()
      }
    },
    { immediate: true },
  )

  onMounted(() => {
    void appState.library.load().then(() => {
      refreshHeroSlides()
      void loadBecauseRow()
    })
    void loadResumeItems()
    void appState.catalog.loadDiscover().then(() => {
      refreshHeroSlides()
    })
  })

  return {
    catalog: appState.catalog,
    studios: STUDIOS,
    networks: NETWORKS,
    requestingKey,
    selectedItem,
    heroSlides,
    becauseRow,
    resumeItems,
    availableItems,
    hasExternalCatalog,
    isHeroLoading,
    itemKey,
    mediaImageUrl,
    handleSelect,
    handleCloseModal,
    handleSelectCompany,
    handlePlay,
    handleRequest,
    handlePlayResume,
  }
}

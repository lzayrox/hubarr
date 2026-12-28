import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import {
  api,
  mediaImageUrl,
  type IndexedMediaItem,
  type MediaType,
  type UnifiedMediaItem,
} from '../../api'
import { buildMixedHeroSlides } from '../../data/hero'
import type { DiscoverCompany } from '../../data/providers'
import { CATALOG_VIEW_CONFIGS, type CatalogViewMode } from '../../data/views'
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

/** Controller composable managing CatalogView mode feeds, hero carousel, and item actions. */
export function useCatalog(modeRef: () => CatalogViewMode) {
  const router = useRouter()

  const requestingKey = ref<string | null>(null)
  const selectedItem = ref<UnifiedMediaItem | null>(null)
  const heroSlides = ref<UnifiedMediaItem[]>([])
  const becauseRow = ref<{ title: string; items: UnifiedMediaItem[] } | null>(null)

  const viewConfig = computed(() => CATALOG_VIEW_CONFIGS[modeRef()])

  const availableForView = computed<UnifiedMediaItem[]>(() => {
    const mode = modeRef()
    const all = appState.library.items
      .filter((item) => item.availability === 'available')
      .map(indexedToUnified)

    if (mode === 'movies') {
      return all.filter((item) => item.catalog.media_type === 'movie')
    }
    if (mode === 'series') {
      return all.filter((item) => item.catalog.media_type === 'series')
    }

    const animeIds = new Set(
      [...appState.catalog.animeSeries, ...appState.catalog.animeMovies].map(
        (item) => `${item.catalog.media_type}-${item.catalog.tmdb_id}`,
      ),
    )
    return all.filter((item) =>
      animeIds.has(`${item.catalog.media_type}-${item.catalog.tmdb_id}`),
    )
  })

  const firstRow = computed(() => {
    const mode = modeRef()
    if (mode === 'movies') {
      return { title: 'Popular Movies', items: appState.catalog.popularMovies }
    }
    if (mode === 'series') {
      return { title: 'Popular Series', items: appState.catalog.popularSeries }
    }
    return { title: 'Popular Anime Series', items: appState.catalog.animeSeries }
  })

  const secondRow = computed(() => {
    const mode = modeRef()
    if (mode === 'movies') {
      return { title: 'Upcoming Movies', items: appState.catalog.upcomingMovies }
    }
    if (mode === 'series') {
      return { title: 'Upcoming Series', items: appState.catalog.upcomingSeries }
    }
    return { title: 'Anime Movies', items: appState.catalog.animeMovies }
  })

  const displayDynamicRows = computed(() => {
    const seen = new Set<string>(
      [...firstRow.value.items, ...secondRow.value.items].map(itemKey),
    )

    return viewConfig.value.rows.map((row) => {
      const raw = appState.catalog.dynamicRows[row.id] ?? []
      const fresh: UnifiedMediaItem[] = []
      const repeated: UnifiedMediaItem[] = []
      for (const item of raw) {
        const key = itemKey(item)
        if (seen.has(key)) {
          repeated.push(item)
        } else {
          seen.add(key)
          fresh.push(item)
        }
      }
      return {
        id: row.id,
        title: row.title,
        items: [...fresh, ...repeated],
      }
    })
  })

  const isLoading = computed(() => {
    if (modeRef() === 'anime') {
      return (
        appState.catalog.loadingAnime &&
        !firstRow.value.items.length &&
        !secondRow.value.items.length
      )
    }
    return appState.catalog.loadingTrending && !firstRow.value.items.length
  })

  const hasExternalRows = computed(
    () =>
      firstRow.value.items.length > 0 ||
      secondRow.value.items.length > 0 ||
      displayDynamicRows.value.some((row) => row.items.length > 0),
  )

  const isHeroLoading = computed(
    () => !heroSlides.value.length && (appState.library.loading || isLoading.value),
  )

  function refreshHeroSlides(): void {
    const recPool = [...firstRow.value.items, ...secondRow.value.items]
    heroSlides.value = buildMixedHeroSlides(availableForView.value, recPool, 8, 4)
  }

  async function loadBecauseRow(): Promise<void> {
    becauseRow.value = null
    const pool = availableForView.value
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

  function handleSelect(item: UnifiedMediaItem): void {
    selectedItem.value = item
    appState.catalog.clearDetails()
    void appState.catalog.loadDetails(item.catalog.media_type, item.catalog.tmdb_id)
  }

  function handleCloseModal(): void {
    selectedItem.value = null
    appState.catalog.clearDetails()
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

  watch(
    modeRef,
    (mode) => {
      appState.catalog.clearProviderFeed()
      becauseRow.value = null

      if (!appState.library.items.length) {
        void appState.library.load().then(() => {
          refreshHeroSlides()
          void loadBecauseRow()
        })
      } else {
        refreshHeroSlides()
        void loadBecauseRow()
      }

      if (mode === 'anime') {
        if (!appState.catalog.animeSeries.length && !appState.catalog.animeMovies.length) {
          void appState.catalog.loadAnime().then(() => {
            refreshHeroSlides()
            void loadBecauseRow()
          })
        }
      } else if (!appState.catalog.popularMovies.length && !appState.catalog.popularSeries.length) {
        void appState.catalog.loadDiscover().then(() => {
          refreshHeroSlides()
        })
      }

      void appState.catalog.loadDynamicRows(CATALOG_VIEW_CONFIGS[mode].rows)
    },
    { immediate: true },
  )

  return {
    catalog: appState.catalog,
    viewConfig,
    requestingKey,
    selectedItem,
    heroSlides,
    becauseRow,
    availableForView,
    firstRow,
    secondRow,
    displayDynamicRows,
    isLoading,
    hasExternalRows,
    isHeroLoading,
    itemKey,
    handleSelect,
    handleCloseModal,
    handleSelectCompany,
    handlePlay,
    handleRequest,
  }
}

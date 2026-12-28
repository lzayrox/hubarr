import { computed, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  api,
  formatApiError,
  type DiscoverParams,
  type MediaType,
  type UnifiedMediaItem,
} from '../../api'
import { findCompany, type ProviderKind } from '../../data/providers'
import { playbackProvider } from '../../providers/playback'
import { appState } from '../../state'

function itemKey(item: UnifiedMediaItem): string {
  return `${item.catalog.media_type}-${item.catalog.tmdb_id}`
}

function routeMediaSegment(mediaType: MediaType): 'movie' | 'tv' {
  return mediaType === 'series' ? 'tv' : 'movie'
}

function mergeUnique(existing: UnifiedMediaItem[], incoming: UnifiedMediaItem[]): UnifiedMediaItem[] {
  const seen = new Set(existing.map(itemKey))
  const next = [...existing]
  for (const item of incoming) {
    const key = itemKey(item)
    if (!seen.has(key)) {
      seen.add(key)
      next.push(item)
    }
  }
  return next
}

/** Controller composable managing BrandView catalog feeds, infinite scroll, and item actions. */
export function useBrand() {
  const route = useRoute()
  const router = useRouter()

  const loading = ref(false)
  const loadingMore = ref(false)
  const error = ref<string | null>(null)
  const requestingKey = ref<string | null>(null)
  const selectedItem = ref<UnifiedMediaItem | null>(null)

  const popularItems = ref<UnifiedMediaItem[]>([])
  const topRatedItems = ref<UnifiedMediaItem[]>([])
  const secondaryItems = ref<UnifiedMediaItem[]>([])
  const allItems = ref<UnifiedMediaItem[]>([])
  const currentPage = ref(1)
  const hasMore = ref(false)
  const loadMoreRef = ref<HTMLElement | null>(null)

  let loadVersion = 0
  let scrollObserver: IntersectionObserver | null = null

  const kind = computed<ProviderKind>(() => (route.params.kind === 'network' ? 'network' : 'studio'))
  const companyId = computed(() => Number(route.params.id))
  const company = computed(() => findCompany(kind.value, companyId.value) ?? null)
  const isAnimeStudio = computed(() => company.value?.genre === '16')

  const primaryMediaType = computed<MediaType>(() => {
    if (company.value?.mediaType) return company.value.mediaType
    return kind.value === 'network' ? 'series' : 'movie'
  })

  const kindLabel = computed(() => {
    if (isAnimeStudio.value) return 'Anime Studio'
    return kind.value === 'network' ? 'Network' : 'Studio'
  })

  const displayName = computed(() => company.value?.name ?? `${kindLabel.value} #${companyId.value}`)

  const bannerBackdrop = computed(() => {
    const withBackdrop = [...popularItems.value, ...topRatedItems.value].find(
      (item) => Boolean(item.catalog.backdrop_url),
    )
    return withBackdrop?.catalog.backdrop_url ?? null
  })

  const firstRowTitle = computed(() => {
    if (isAnimeStudio.value) {
      return primaryMediaType.value === 'movie' ? 'Anime Movies' : 'Anime Series'
    }
    return 'Most Popular'
  })

  const secondaryRowTitle = computed(() => {
    if (isAnimeStudio.value) {
      return primaryMediaType.value === 'movie' ? 'Anime Series' : 'Anime Movies'
    }
    return 'New Releases'
  })

  const libraryMatches = computed(() => {
    const seen = new Set<string>()
    return [...popularItems.value, ...topRatedItems.value, ...secondaryItems.value, ...allItems.value]
      .filter((item) => item.availability === 'available')
      .filter((item) => {
        const key = itemKey(item)
        if (seen.has(key)) return false
        seen.add(key)
        return true
      })
  })

  function baseDiscoverParams(page: number, sort?: string, typeOverride?: MediaType): DiscoverParams {
    const mediaType = typeOverride ?? primaryMediaType.value
    return {
      type: mediaType,
      studio: kind.value === 'studio' ? companyId.value : undefined,
      network: kind.value === 'network' ? companyId.value : undefined,
      genre: company.value?.genre,
      language: company.value?.language,
      sort,
      page,
    }
  }

  async function loadBrand(): Promise<void> {
    const version = ++loadVersion
    if (!Number.isFinite(companyId.value) || companyId.value <= 0) {
      error.value = 'Invalid brand identifier'
      return
    }

    loading.value = true
    error.value = null
    popularItems.value = []
    topRatedItems.value = []
    secondaryItems.value = []
    allItems.value = []
    currentPage.value = 1
    hasMore.value = false

    try {
      const newestSort =
        primaryMediaType.value === 'movie' ? 'primary_release_date.desc' : 'first_air_date.desc'
      const secondaryParams = isAnimeStudio.value
        ? baseDiscoverParams(1, 'popularity.desc', primaryMediaType.value === 'movie' ? 'series' : 'movie')
        : baseDiscoverParams(1, newestSort)

      const [popular, topRated, secondary] = await Promise.all([
        api.catalog.discover(baseDiscoverParams(1, 'popularity.desc')),
        api.catalog.discover(baseDiscoverParams(1, 'vote_average.desc')),
        api.catalog.discover(secondaryParams).catch(() => [] as UnifiedMediaItem[]),
      ])

      if (version !== loadVersion) return

      popularItems.value = popular
      topRatedItems.value = topRated
      secondaryItems.value = secondary
      allItems.value = mergeUnique(popular, secondary)
      hasMore.value = popular.length >= 20
    } catch (err) {
      if (version === loadVersion) {
        error.value = formatApiError(err)
      }
    } finally {
      if (version === loadVersion) {
        loading.value = false
      }
    }
  }

  async function loadMore(): Promise<void> {
    if (loadingMore.value || !hasMore.value) return
    loadingMore.value = true
    const nextPage = currentPage.value + 1
    const prevCount = allItems.value.length
    try {
      const incoming = await api.catalog.discover(baseDiscoverParams(nextPage, 'popularity.desc'))
      const merged = mergeUnique(allItems.value, incoming)
      allItems.value = merged
      currentPage.value = nextPage
      hasMore.value = incoming.length >= 20 && merged.length > prevCount
    } catch (err) {
      error.value = formatApiError(err)
    } finally {
      loadingMore.value = false
    }
  }

  function disconnectObserver(): void {
    scrollObserver?.disconnect()
    scrollObserver = null
  }

  function handleBack(): void {
    if (window.history.state?.back) {
      router.back()
      return
    }
    void router.push({ name: kind.value === 'network' ? 'series' : 'movies' })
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
        const update = (list: UnifiedMediaItem[]) => {
          const hit = list.find((entry) => itemKey(entry) === key)
          if (hit) hit.request_status = created.status
        }
        update(popularItems.value)
        update(topRatedItems.value)
        update(secondaryItems.value)
        update(allItems.value)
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

  watch(loadMoreRef, (el) => {
    disconnectObserver()
    if (!el || typeof IntersectionObserver === 'undefined') return
    scrollObserver = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          void loadMore()
        }
      },
      { rootMargin: '420px 0px' },
    )
    scrollObserver.observe(el)
  })

  watch(
    () => [route.params.kind, route.params.id] as const,
    () => {
      void loadBrand()
    },
    { immediate: true },
  )

  onUnmounted(() => {
    disconnectObserver()
  })

  return {
    catalog: appState.catalog,
    loading,
    loadingMore,
    error,
    requestingKey,
    selectedItem,
    popularItems,
    topRatedItems,
    secondaryItems,
    allItems,
    hasMore,
    loadMoreRef,
    company,
    kindLabel,
    displayName,
    bannerBackdrop,
    firstRowTitle,
    secondaryRowTitle,
    libraryMatches,
    itemKey,
    handleBack,
    handleSelect,
    handleCloseModal,
    handlePlay,
    handleRequest,
    loadMore,
  }
}

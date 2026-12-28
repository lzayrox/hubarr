import { computed, nextTick, onUnmounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import {
  api,
  type SeasonSummary,
  type SeriesEpisodeItem,
  type UnifiedMediaDetails,
  type UnifiedMediaItem,
} from '../../api'
import { inputProvider } from '../../providers/input'

export interface MediaDetailModalProps {
  item: UnifiedMediaItem | null
  details: UnifiedMediaDetails | null
  loading?: boolean
  requesting?: boolean
  searching?: boolean
  arrId?: number | null
}

/** Controller composable managing MediaDetailModal derived metadata, season/episode loading, and scroll hints. */
export function useMediaDetailModal(props: MediaDetailModalProps, onClose: () => void) {
  const router = useRouter()

  const activeDetails = computed(() => props.details?.details ?? null)
  const availability = computed(
    () => props.details?.availability ?? props.item?.availability ?? 'not_requested',
  )
  const requestStatus = computed(
    () => props.details?.request_status ?? props.item?.request_status ?? null,
  )
  const queue = computed(() => props.details?.queue ?? props.item?.queue ?? null)
  const quality = computed(() => props.details?.jellyfin_quality ?? null)
  const resolvedArrId = computed(() => props.details?.arr_id ?? props.arrId ?? null)

  const title = computed(() => activeDetails.value?.item.title ?? props.item?.catalog.title ?? '')
  const mediaType = computed(
    () => activeDetails.value?.item.media_type ?? props.item?.catalog.media_type ?? 'movie',
  )
  const year = computed(
    () => activeDetails.value?.item.release_year ?? props.item?.catalog.release_year ?? null,
  )
  const overview = computed(
    () => activeDetails.value?.item.overview ?? props.item?.catalog.overview ?? null,
  )
  const posterUrl = computed(
    () => props.item?.catalog.poster_url ?? activeDetails.value?.item.poster_url ?? null,
  )
  const backdropUrl = computed(
    () =>
      props.item?.catalog.backdrop_url ??
      activeDetails.value?.item.backdrop_url ??
      posterUrl.value,
  )
  const rating = computed(
    () => activeDetails.value?.item.rating ?? props.item?.catalog.rating ?? null,
  )
  const tmdbId = computed(
    () => activeDetails.value?.item.tmdb_id ?? props.item?.catalog.tmdb_id ?? null,
  )

  const ratingPercent = computed(() =>
    rating.value != null && rating.value > 0 ? Math.round(rating.value * 10) : null,
  )

  const durationLabel = computed(() => {
    const mins = activeDetails.value?.runtime_minutes
    if (mins && mins > 0) {
      const h = Math.floor(mins / 60)
      const m = mins % 60
      return h > 0 ? `${h}h ${m}m` : `${m}m`
    }
    const seasonsCount = activeDetails.value?.season_count
    if (seasonsCount && seasonsCount > 0) {
      return `${seasonsCount} ${seasonsCount === 1 ? 'Season' : 'Seasons'}`
    }
    return null
  })

  const etaLabel = computed(() => {
    const secs = queue.value?.eta_seconds
    if (secs == null || secs <= 0) return null
    const h = Math.floor(secs / 3600)
    const m = Math.floor((secs % 3600) / 60)
    if (h > 0) return `${h}h ${m}m left`
    if (m > 0) return `${m}m left`
    return `${secs}s left`
  })

  const tmdbUrl = computed(() => {
    if (!tmdbId.value) return null
    const segment = mediaType.value === 'series' ? 'tv' : 'movie'
    return `https://www.themoviedb.org/${segment}/${tmdbId.value}`
  })

  const imdbUrl = computed(() => {
    const id = activeDetails.value?.imdb_id
    return id ? `https://www.imdb.com/title/${id}` : null
  })

  const isSeries = computed(() => Boolean(props.item) && mediaType.value === 'series')
  const seasons = ref<SeasonSummary[]>([])
  const selectedSeason = ref<number | null>(null)
  const episodes = ref<SeriesEpisodeItem[]>([])
  const loadingEpisodes = ref(false)
  const seasonsBarEl = ref<HTMLElement | null>(null)
  const episodesListEl = ref<HTMLElement | null>(null)
  const canScrollSeasonsLeft = ref(false)
  const canScrollSeasonsRight = ref(false)
  const canScrollEpisodesDown = ref(false)
  let episodesVersion = 0
  let tabResizeObserver: ResizeObserver | null = null
  let inputUnsubscribe: (() => void) | null = null

  function updateSeasonsScroll(): void {
    const el = seasonsBarEl.value
    if (!el) {
      canScrollSeasonsLeft.value = false
      canScrollSeasonsRight.value = false
      return
    }
    canScrollSeasonsLeft.value = el.scrollLeft > 2
    canScrollSeasonsRight.value = el.scrollLeft + el.clientWidth < el.scrollWidth - 2
  }

  function updateEpisodesScroll(): void {
    const el = episodesListEl.value
    if (!el) {
      canScrollEpisodesDown.value = false
      return
    }
    canScrollEpisodesDown.value = el.scrollTop + el.clientHeight < el.scrollHeight - 2
  }

  function onSeasonsWheel(event: WheelEvent): void {
    const el = seasonsBarEl.value
    if (!el || el.scrollWidth <= el.clientWidth) return
    if (Math.abs(event.deltaY) > Math.abs(event.deltaX)) {
      event.preventDefault()
      el.scrollLeft += event.deltaY
    }
  }

  function scrollSeasons(direction: -1 | 1): void {
    const el = seasonsBarEl.value
    if (!el) return
    el.scrollBy({
      left: direction * Math.max(120, Math.round(el.clientWidth * 0.65)),
      behavior: 'smooth',
    })
  }

  function refreshTabScrollState(): void {
    void nextTick(() => {
      updateSeasonsScroll()
      updateEpisodesScroll()
    })
  }

  function formatEpisodeDuration(seconds: number | null): string | null {
    if (!seconds || seconds <= 0) return null
    return `${Math.round(seconds / 60)}m`
  }

  function episodeProgress(ep: SeriesEpisodeItem): number {
    if (!ep.resume_seconds || !ep.duration_seconds || ep.duration_seconds <= 0) return 0
    return Math.min(100, Math.max(0, (ep.resume_seconds / ep.duration_seconds) * 100))
  }

  async function loadSeriesEpisodes(id: number, season?: number): Promise<void> {
    const version = ++episodesVersion
    loadingEpisodes.value = true
    try {
      const res = await api.catalog.episodes(id, season)
      if (version !== episodesVersion) return
      seasons.value = res.seasons
      selectedSeason.value = res.selected_season
      episodes.value = res.episodes
    } catch {
      if (version !== episodesVersion) return
      seasons.value = []
      episodes.value = []
    } finally {
      if (version === episodesVersion) {
        loadingEpisodes.value = false
      }
    }
  }

  function handleSelectSeason(seasonNumber: number): void {
    if (!tmdbId.value || selectedSeason.value === seasonNumber) return
    selectedSeason.value = seasonNumber
    void loadSeriesEpisodes(tmdbId.value, seasonNumber)
  }

  function handlePlayEpisode(ep: SeriesEpisodeItem): void {
    if (!ep.playable || !tmdbId.value) return
    onClose()
    void router.push({
      name: 'watch',
      params: { type: 'tv', id: String(tmdbId.value) },
      query: { ep: ep.id },
    })
  }

  function releaseInput(): void {
    inputUnsubscribe?.()
    inputUnsubscribe = null
  }

  watch(
    [seasonsBarEl, episodesListEl],
    ([seasonsEl, episodesEl]) => {
      tabResizeObserver?.disconnect()
      tabResizeObserver = null
      if (typeof ResizeObserver !== 'undefined' && (seasonsEl || episodesEl)) {
        tabResizeObserver = new ResizeObserver(() => {
          updateSeasonsScroll()
          updateEpisodesScroll()
        })
        if (seasonsEl) tabResizeObserver.observe(seasonsEl)
        if (episodesEl) tabResizeObserver.observe(episodesEl)
      }
      refreshTabScrollState()
    },
    { flush: 'post' },
  )

  watch([seasons, episodes], () => {
    refreshTabScrollState()
  })

  watch(
    () => [props.item?.catalog.media_type, props.item?.catalog.tmdb_id] as const,
    ([type, id]) => {
      episodesVersion += 1
      seasons.value = []
      selectedSeason.value = null
      episodes.value = []
      if (type === 'series' && id) {
        void loadSeriesEpisodes(id)
      }
    },
    { immediate: true },
  )

  watch(
    () => props.item,
    (next) => {
      if (next) {
        document.body.style.overflow = 'hidden'
        if (!inputUnsubscribe) {
          inputUnsubscribe = inputProvider.subscribe((event) => {
            if (event.action === 'back') {
              onClose()
              return true
            }
            return false
          })
        }
      } else {
        document.body.style.overflow = ''
        releaseInput()
      }
    },
    { immediate: true },
  )

  onUnmounted(() => {
    tabResizeObserver?.disconnect()
    document.body.style.overflow = ''
    releaseInput()
  })

  return {
    activeDetails,
    availability,
    requestStatus,
    queue,
    quality,
    resolvedArrId,
    title,
    mediaType,
    year,
    overview,
    posterUrl,
    backdropUrl,
    ratingPercent,
    durationLabel,
    etaLabel,
    tmdbUrl,
    imdbUrl,
    isSeries,
    seasons,
    selectedSeason,
    episodes,
    loadingEpisodes,
    seasonsBarEl,
    episodesListEl,
    canScrollSeasonsLeft,
    canScrollSeasonsRight,
    canScrollEpisodesDown,
    updateSeasonsScroll,
    updateEpisodesScroll,
    onSeasonsWheel,
    scrollSeasons,
    formatEpisodeDuration,
    episodeProgress,
    handleSelectSeason,
    handlePlayEpisode,
  }
}

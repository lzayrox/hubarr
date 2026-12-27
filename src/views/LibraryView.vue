<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import {
  api,
  formatApiError,
  jellyfinImageUrl,
  type IndexedMediaItem,
  type MediaType,
  type RequestStatus,
  type UnifiedMediaDetails,
  type UnifiedMediaItem,
} from '../api'
import { MediaCard, MediaDetailModal } from '../components'
import { playbackProvider } from '../playback'
import { appState } from '../state'
import { Button, Skeleton } from '../ui'

type TypeFilter = 'all' | MediaType
type StatusFilter = 'all' | 'available' | 'waiting' | 'downloading' | 'missing_on_disk'

interface LibraryEntry {
  unified: UnifiedMediaItem
  arrId: number | null
  arrHasFile: boolean
}

const CURRENT_YEAR = new Date().getFullYear()

const router = useRouter()

const typeFilter = ref<TypeFilter>('all')
const statusFilter = ref<StatusFilter>('all')
const selectedEntry = ref<LibraryEntry | null>(null)
const enrichedDetails = ref<Record<string, UnifiedMediaDetails>>({})
const enrichingPosters = ref(false)
const searchingKey = ref<string | null>(null)
let pollTimer: number | null = null
const searchRefreshTimers: number[] = []

function rawKey(mediaType: MediaType, tmdbId: number): string {
  return `${mediaType}-${tmdbId}`
}

function effectiveRequestStatus(
  item: IndexedMediaItem,
  detail?: UnifiedMediaDetails,
): RequestStatus | null {
  if (detail?.request_status) return detail.request_status
  if (item.request_status) return item.request_status
  if (!item.jellyfin_id && item.arr_monitored && !item.arr_has_file) return 'processing'
  return null
}

function toLibraryEntry(item: IndexedMediaItem): LibraryEntry {
  const detail = enrichedDetails.value[rawKey(item.media_type, item.tmdb_id)]
  let availability = item.availability
  if (item.availability === 'available' || detail?.availability === 'available') {
    availability = 'available'
  } else if (detail?.availability && detail.availability !== 'not_requested') {
    availability = detail.availability
  }
  const queue = availability === 'available' ? null : (detail?.queue ?? null)
  return {
    arrId: item.arr_id ?? detail?.arr_id ?? null,
    arrHasFile: item.arr_has_file,
    unified: {
      catalog: {
        tmdb_id: item.tmdb_id,
        media_type: item.media_type,
        title: item.title,
        overview: item.overview ?? detail?.details.item.overview ?? null,
        release_year: item.release_year ?? detail?.details.item.release_year ?? null,
        poster_url: item.jellyfin_id
          ? jellyfinImageUrl(item.jellyfin_id, 'primary')
          : (detail?.details.item.poster_url ?? null),
        backdrop_url: item.jellyfin_id
          ? jellyfinImageUrl(item.jellyfin_id, 'backdrop')
          : (detail?.details.item.backdrop_url ?? null),
        rating: item.rating ?? detail?.details.item.rating ?? null,
      },
      availability,
      jellyfin_id: item.jellyfin_id ?? detail?.jellyfin_id ?? null,
      request_status: effectiveRequestStatus(item, detail),
      queue,
    },
  }
}

function isMissingEntry(entry: LibraryEntry): boolean {
  if (entry.unified.availability === 'missing_on_disk') return true
  const year = entry.unified.catalog.release_year
  return (
    entry.unified.availability === 'not_requested' &&
    entry.arrId != null &&
    !entry.arrHasFile &&
    year != null &&
    year < CURRENT_YEAR
  )
}

const filteredEntries = computed<LibraryEntry[]>(() =>
  appState.library.items
    .map(toLibraryEntry)
    .filter((entry) => {
      const item = entry.unified
      if (typeFilter.value !== 'all' && item.catalog.media_type !== typeFilter.value) return false
      if (statusFilter.value === 'all') return true
      if (statusFilter.value === 'missing_on_disk') return isMissingEntry(entry)
      if (statusFilter.value === 'waiting') {
        return (
          item.availability === 'not_requested' &&
          !isMissingEntry(entry) &&
          item.request_status !== null &&
          item.request_status !== 'declined'
        )
      }
      if (statusFilter.value === 'downloading') {
        return item.availability === 'downloading' || item.availability === 'pending_import'
      }
      return item.availability === statusFilter.value
    }),
)

async function enrichMissingPosters() {
  const targets = appState.library.items.filter(
    (item) => !item.jellyfin_id && !enrichedDetails.value[rawKey(item.media_type, item.tmdb_id)],
  )
  if (!targets.length) return

  enrichingPosters.value = true
  try {
    await Promise.allSettled(
      targets.map(async (item) => {
        const detail = await api.getDetails(item.media_type, item.tmdb_id)
        enrichedDetails.value = {
          ...enrichedDetails.value,
          [rawKey(item.media_type, item.tmdb_id)]: detail,
        }
      }),
    )
  } finally {
    enrichingPosters.value = false
  }
}

function entryKey(entry: LibraryEntry): string {
  return rawKey(entry.unified.catalog.media_type, entry.unified.catalog.tmdb_id)
}

function routeMediaSegment(mediaType: MediaType): 'movie' | 'tv' {
  return mediaType === 'series' ? 'tv' : 'movie'
}

function handleSelect(entry: LibraryEntry) {
  selectedEntry.value = entry
  appState.catalog.clearDetails()
  void appState.catalog.loadDetails(entry.unified.catalog.media_type, entry.unified.catalog.tmdb_id)
}

function handleCloseModal() {
  selectedEntry.value = null
  appState.catalog.clearDetails()
}

function handlePlay(entry: LibraryEntry) {
  const item = entry.unified
  const activeDetail = appState.catalog.selectedDetails
  const detailMatches =
    activeDetail &&
    activeDetail.details.item.media_type === item.catalog.media_type &&
    activeDetail.details.item.tmdb_id === item.catalog.tmdb_id
  const jellyfinId = item.jellyfin_id ?? (detailMatches ? activeDetail.jellyfin_id : null)
  if (!jellyfinId) return

  selectedEntry.value = null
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

function pruneSettledEnrichedDetails() {
  const current = enrichedDetails.value
  let next: Record<string, UnifiedMediaDetails> | null = null
  for (const item of appState.library.items) {
    if (item.availability !== 'available') continue
    const key = rawKey(item.media_type, item.tmdb_id)
    const cached = current[key]
    if (cached && (cached.availability !== 'available' || cached.queue !== null)) {
      if (!next) next = { ...current }
      delete next[key]
    }
  }
  if (next) enrichedDetails.value = next
}

async function refreshActiveDownloads() {
  const active = appState.library.items.filter((item) => {
    const cached = enrichedDetails.value[rawKey(item.media_type, item.tmdb_id)]
    const isItemActive =
      item.availability === 'downloading' || item.availability === 'pending_import'
    const isCacheActive =
      cached?.availability === 'downloading' || cached?.availability === 'pending_import'
    return isItemActive || isCacheActive
  })
  if (!active.length) return

  await Promise.allSettled(
    active.map(async (item) => {
      const key = rawKey(item.media_type, item.tmdb_id)
      const detail = await api.getDetails(item.media_type, item.tmdb_id)
      enrichedDetails.value = {
        ...enrichedDetails.value,
        [key]: detail,
      }
    }),
  )
}

function stopPolling() {
  if (pollTimer !== null) {
    window.clearInterval(pollTimer)
    pollTimer = null
  }
}

function ensurePolling() {
  const hasActive = appState.library.items.some(
    (item) =>
      item.availability === 'downloading' || item.availability === 'pending_import',
  )
  if (hasActive && pollTimer === null) {
    pollTimer = window.setInterval(async () => {
      await appState.library.load(true)
      pruneSettledEnrichedDetails()
      await refreshActiveDownloads()
    }, 5000)
  } else if (!hasActive && pollTimer !== null) {
    stopPolling()
  }
}

async function handleArrSearch(entry: LibraryEntry) {
  if (!entry.arrId || searchingKey.value) return
  const key = entryKey(entry)
  searchingKey.value = key
  const service = entry.unified.catalog.media_type === 'series' ? 'Sonarr' : 'Radarr'
  try {
    await api.searchArrItem(entry.unified.catalog.media_type, entry.arrId)
    appState.notifications.success(
      `Search triggered in ${service} for "${entry.unified.catalog.title}".`,
    )
    for (const delay of [3000, 8000]) {
      const timer = window.setTimeout(async () => {
        await appState.library.load(true)
        await refreshActiveDownloads()
        ensurePolling()
      }, delay)
      searchRefreshTimers.push(timer)
    }
  } catch (err) {
    appState.notifications.error(
      `Could not trigger ${service} search: ${formatApiError(err)}`,
    )
  } finally {
    searchingKey.value = null
  }
}

watch(
  () => appState.catalog.selectedDetails,
  (detail) => {
    if (!detail) return
    const { media_type, tmdb_id } = detail.details.item
    const key = rawKey(media_type, tmdb_id)
    enrichedDetails.value = {
      ...enrichedDetails.value,
      [key]: detail,
    }
    const existing = appState.library.items.find(
      (item) => item.media_type === media_type && item.tmdb_id === tmdb_id,
    )
    if (existing && existing.availability !== detail.availability) {
      void appState.library.load(true)
    }
  },
)

watch(
  () => appState.library.items.map((item) => `${item.tmdb_id}:${item.availability}`).join(','),
  () => {
    pruneSettledEnrichedDetails()
    ensurePolling()
  },
)

onMounted(async () => {
  await appState.library.load()
  pruneSettledEnrichedDetails()
  void enrichMissingPosters()
  void refreshActiveDownloads()
  ensurePolling()
})

onUnmounted(() => {
  stopPolling()
  while (searchRefreshTimers.length) {
    const id = searchRefreshTimers.pop()
    if (id !== undefined) window.clearTimeout(id)
  }
})
</script>

<template>
  <section class="view-page">
    <header class="header">
      <h1 class="title">Library</h1>
      <div class="filters">
        <div class="group">
          <Button
            v-for="opt in [
              { value: 'all', label: 'All' },
              { value: 'movie', label: 'Movies' },
              { value: 'series', label: 'Series' },
            ]"
            :key="opt.value"
            :variant="typeFilter === opt.value ? 'primary' : 'secondary'"
            class="filter-btn"
            @click="typeFilter = opt.value as TypeFilter"
          >
            {{ opt.label }}
          </Button>
        </div>

        <div class="group">
          <Button
            v-for="opt in [
              { value: 'all', label: 'Any status' },
              { value: 'available', label: 'Available' },
              { value: 'waiting', label: 'Waiting' },
              { value: 'downloading', label: 'Downloading' },
              { value: 'missing_on_disk', label: 'Missing' },
            ]"
            :key="opt.value"
            :variant="statusFilter === opt.value ? 'primary' : 'secondary'"
            class="filter-btn"
            @click="statusFilter = opt.value as StatusFilter"
          >
            {{ opt.label }}
          </Button>
        </div>
      </div>
    </header>

    <div
      v-if="appState.library.loading && !appState.library.items.length"
      class="poster-grid"
      aria-hidden="true"
    >
      <div v-for="idx in 12" :key="`lib-skel-${idx}`" class="card-skeleton">
        <Skeleton width="58px" height="19px" radius="6px 6px 0 0" class="tab" />
        <Skeleton width="216px" height="324px" radius="12px" />
      </div>
    </div>

    <p v-else-if="appState.library.error" class="feedback error">
      {{ appState.library.error }}
    </p>

    <p v-else-if="!filteredEntries.length" class="feedback">
      No items match the selected filters.
    </p>

    <div v-else class="poster-grid">
      <MediaCard
        v-for="entry in filteredEntries"
        :key="entryKey(entry)"
        :title="entry.unified.catalog.title"
        :year="entry.unified.catalog.release_year"
        :poster-url="entry.unified.catalog.poster_url"
        :media-type="entry.unified.catalog.media_type"
        :availability="entry.unified.availability"
        :request-status="entry.unified.request_status"
        :arr-id="entry.arrId"
        :progress-percent="entry.unified.queue?.progress_percent"
        :searching="searchingKey === entryKey(entry)"
        :loading-poster="enrichingPosters && !entry.unified.catalog.poster_url"
        @select="handleSelect(entry)"
        @play="handlePlay(entry)"
        @search="handleArrSearch(entry)"
      />
    </div>

    <MediaDetailModal
      :item="selectedEntry?.unified ?? null"
      :details="appState.catalog.selectedDetails"
      :arr-id="selectedEntry?.arrId ?? null"
      :loading="appState.catalog.loadingDetails"
      :searching="selectedEntry ? searchingKey === entryKey(selectedEntry) : false"
      @close="handleCloseModal"
      @play="selectedEntry && handlePlay(selectedEntry)"
      @search="selectedEntry && handleArrSearch(selectedEntry)"
    />
  </section>
</template>

<style scoped>
.view-page {
  padding: 2rem 1.5rem 5rem;
  display: flex;
  flex-direction: column;
  gap: 1.5rem;

  .header {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;

    .title {
      margin: 0;
      font-size: 1.5rem;
      font-weight: 700;
      letter-spacing: -0.02em;
    }
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 0.75rem;

    .group {
      display: flex;
      flex-wrap: wrap;
      gap: 0.35rem;
    }

    .filter-btn {
      padding: 0.32rem 0.7rem;
      font-size: 0.78rem;
    }
  }

  .poster-grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(216px, 1fr));
    gap: 4.25rem 1.25rem;
    padding-top: 1.5rem;
    padding-bottom: 3rem;
  }

  .card-skeleton {
    display: flex;
    flex-direction: column;
    align-items: flex-start;

    .tab {
      margin-left: 12px;
    }
  }

  .feedback {
    margin: 0;
    font-size: 0.9rem;
    color: var(--text-muted);

    &.error {
      color: var(--status-danger);
    }
  }
}
</style>

<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  api,
  jellyfinImageUrl,
  type IndexedMediaItem,
  type MediaType,
  type ResumeItem,
  type UnifiedMediaItem,
} from '../api'
import {
  CompanyCard,
  HeroCarousel,
  HeroSkeleton,
  MediaCard,
  MediaDetailModal,
  MediaRow,
  MediaRowSkeleton,
} from '../components'
import { buildMixedHeroSlides } from '../data/hero'
import { NETWORKS, STUDIOS, type DiscoverCompany } from '../data/providers'
import { playbackProvider } from '../playback'
import { appState } from '../state'

const route = useRoute()
const router = useRouter()

const requestingKey = ref<string | null>(null)
const selectedItem = ref<UnifiedMediaItem | null>(null)

function itemKey(item: UnifiedMediaItem): string {
  return `${item.catalog.media_type}-${item.catalog.tmdb_id}`
}

function findLoadedItem(mediaType: MediaType, tmdbId: number): UnifiedMediaItem | null {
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
      (entry) => entry.catalog.media_type === mediaType && entry.catalog.tmdb_id === tmdbId,
    )
    if (match) return match
  }
  return null
}

function routeMediaSegment(mediaType: MediaType): 'movie' | 'tv' {
  return mediaType === 'series' ? 'tv' : 'movie'
}

function handleSelect(item: UnifiedMediaItem) {
  selectedItem.value = item
  void router.push({
    name: routeMediaSegment(item.catalog.media_type),
    params: { id: String(item.catalog.tmdb_id) },
  })
}

function handleCloseModal() {
  selectedItem.value = null
  appState.catalog.clearDetails()
  if (route.name === 'movie' || route.name === 'tv') {
    void router.push({ name: 'discover' })
  }
}

function handleSelectCompany(company: DiscoverCompany) {
  void router.push({
    name: 'brand',
    params: { kind: company.kind, id: String(company.id) },
  })
}

function handlePlay(item: UnifiedMediaItem) {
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

async function handleRequest(item: UnifiedMediaItem) {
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

const availableItems = computed<UnifiedMediaItem[]>(() =>
  appState.library.items
    .filter((item) => item.availability === 'available')
    .map(indexedToUnified),
)

const heroSlides = ref<UnifiedMediaItem[]>([])
const becauseRow = ref<{ title: string; items: UnifiedMediaItem[] } | null>(null)
const resumeItems = ref<ResumeItem[]>([])

function handlePlayResume(entry: ResumeItem) {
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

async function loadResumeItems() {
  try {
    resumeItems.value = await api.getResumeItems()
  } catch {
    resumeItems.value = []
  }
}

function refreshHeroSlides() {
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

async function loadBecauseRow() {
  const pool = availableItems.value
  if (!pool.length) return
  const seed = pool[Math.floor(Math.random() * pool.length)]
  try {
    const items = await api.getRecommendations(seed.catalog.media_type, seed.catalog.tmdb_id)
    if (items.length) {
      becauseRow.value = { title: `More like ${seed.catalog.title}`, items }
    }
  } catch {
    becauseRow.value = null
  }
}

function indexedToUnified(item: IndexedMediaItem): UnifiedMediaItem {
  return {
    catalog: {
      tmdb_id: item.tmdb_id,
      media_type: item.media_type,
      title: item.title,
      overview: item.overview,
      release_year: item.release_year,
      poster_url: item.jellyfin_id ? jellyfinImageUrl(item.jellyfin_id, 'primary') : null,
      backdrop_url: item.jellyfin_id ? jellyfinImageUrl(item.jellyfin_id, 'backdrop') : null,
      rating: item.rating,
    },
    availability: item.availability,
    jellyfin_id: item.jellyfin_id,
    request_status: item.request_status,
    queue: null,
  }
}

watch(
  () => [route.name, route.params.id] as const,
  async ([name, rawId]) => {
    if (name === 'movie' || name === 'tv') {
      const tmdbId = Number(rawId)
      if (!Number.isFinite(tmdbId)) return
      const mediaType: MediaType = name === 'tv' ? 'series' : 'movie'
      const known = findLoadedItem(mediaType, tmdbId)
      if (known) {
        selectedItem.value = known
      }
      appState.catalog.clearDetails()
      const loaded = await appState.catalog.loadDetails(mediaType, tmdbId)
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

onMounted(async () => {
  await Promise.all([appState.library.load(), appState.catalog.loadDiscover(), loadResumeItems()])
  refreshHeroSlides()
  void loadBecauseRow()
})
</script>

<template>
  <div>
    <HeroCarousel
      v-if="heroSlides.length"
      :items="heroSlides"
      @play="handlePlay"
      @select="handleSelect"
      @request="handleRequest"
    />
    <HeroSkeleton v-else-if="appState.catalog.loadingTrending" />

    <main :class="['content', { 'over-hero': heroSlides.length > 0 || appState.catalog.loadingTrending }]">
      <p v-if="appState.catalog.error && !selectedItem" class="feedback error">
        {{ appState.catalog.error }}
      </p>

      <template v-else-if="appState.catalog.loadingTrending">
        <MediaRowSkeleton v-for="idx in 3" :key="`skel-${idx}`" />
      </template>

      <template v-else>
        <MediaRow v-if="resumeItems.length" title="Continue Watching">
          <MediaCard
            v-for="entry in resumeItems"
            :key="`resume-${entry.jellyfin_id}`"
            :title="entry.title"
            :year="entry.release_year"
            :poster-url="jellyfinImageUrl(entry.poster_jellyfin_id, 'primary')"
            :media-type="entry.media_type"
            availability="available"
            :resume-percent="entry.progress_percent"
            @select="handlePlayResume(entry)"
            @play="handlePlayResume(entry)"
          />
        </MediaRow>

        <MediaRow v-if="availableItems.length" title="Available Now">
          <MediaCard
            v-for="item in availableItems"
            :key="`avail-${itemKey(item)}`"
            :title="item.catalog.title"
            :year="item.catalog.release_year"
            :poster-url="item.catalog.poster_url"
            :media-type="item.catalog.media_type"
            :availability="item.availability"
            :request-status="item.request_status"
            :requesting="requestingKey === itemKey(item)"
            @select="handleSelect(item)"
            @request="handleRequest(item)"
            @play="handlePlay(item)"
          />
        </MediaRow>

        <MediaRow title="Trending Now">
          <MediaCard
            v-for="item in appState.catalog.trending"
            :key="itemKey(item)"
            :title="item.catalog.title"
            :year="item.catalog.release_year"
            :poster-url="item.catalog.poster_url"
            :media-type="item.catalog.media_type"
            :availability="item.availability"
            :request-status="item.request_status"
            :progress-percent="item.queue?.progress_percent"
            :requesting="requestingKey === itemKey(item)"
            @select="handleSelect(item)"
            @request="handleRequest(item)"
            @play="handlePlay(item)"
          />
        </MediaRow>

        <MediaRow v-if="becauseRow" :title="becauseRow.title">
          <MediaCard
            v-for="item in becauseRow.items"
            :key="`rec-${itemKey(item)}`"
            :title="item.catalog.title"
            :year="item.catalog.release_year"
            :poster-url="item.catalog.poster_url"
            :media-type="item.catalog.media_type"
            :availability="item.availability"
            :request-status="item.request_status"
            :progress-percent="item.queue?.progress_percent"
            :requesting="requestingKey === itemKey(item)"
            @select="handleSelect(item)"
            @request="handleRequest(item)"
            @play="handlePlay(item)"
          />
        </MediaRow>

        <MediaRow title="Studios">
          <CompanyCard
            v-for="studio in STUDIOS"
            :key="`studio-${studio.id}`"
            :name="studio.name"
            :logo-url="studio.logoUrl"
            @select="handleSelectCompany(studio)"
          />
        </MediaRow>

        <MediaRow v-if="appState.catalog.popularMovies.length" title="Popular Movies">
          <MediaCard
            v-for="item in appState.catalog.popularMovies"
            :key="itemKey(item)"
            :title="item.catalog.title"
            :year="item.catalog.release_year"
            :poster-url="item.catalog.poster_url"
            :media-type="item.catalog.media_type"
            :availability="item.availability"
            :request-status="item.request_status"
            :progress-percent="item.queue?.progress_percent"
            :requesting="requestingKey === itemKey(item)"
            @select="handleSelect(item)"
            @request="handleRequest(item)"
            @play="handlePlay(item)"
          />
        </MediaRow>

        <MediaRow v-if="appState.catalog.upcomingMovies.length" title="Upcoming Movies">
          <MediaCard
            v-for="item in appState.catalog.upcomingMovies"
            :key="itemKey(item)"
            :title="item.catalog.title"
            :year="item.catalog.release_year"
            :poster-url="item.catalog.poster_url"
            :media-type="item.catalog.media_type"
            :availability="item.availability"
            :request-status="item.request_status"
            :progress-percent="item.queue?.progress_percent"
            :requesting="requestingKey === itemKey(item)"
            @select="handleSelect(item)"
            @request="handleRequest(item)"
            @play="handlePlay(item)"
          />
        </MediaRow>

        <MediaRow title="Networks">
          <CompanyCard
            v-for="network in NETWORKS"
            :key="`network-${network.id}`"
            :name="network.name"
            :logo-url="network.logoUrl"
            @select="handleSelectCompany(network)"
          />
        </MediaRow>

        <MediaRow v-if="appState.catalog.popularSeries.length" title="Popular Series">
          <MediaCard
            v-for="item in appState.catalog.popularSeries"
            :key="itemKey(item)"
            :title="item.catalog.title"
            :year="item.catalog.release_year"
            :poster-url="item.catalog.poster_url"
            :media-type="item.catalog.media_type"
            :availability="item.availability"
            :request-status="item.request_status"
            :progress-percent="item.queue?.progress_percent"
            :requesting="requestingKey === itemKey(item)"
            @select="handleSelect(item)"
            @request="handleRequest(item)"
            @play="handlePlay(item)"
          />
        </MediaRow>

        <MediaRow v-if="appState.catalog.upcomingSeries.length" title="Upcoming Series">
          <MediaCard
            v-for="item in appState.catalog.upcomingSeries"
            :key="itemKey(item)"
            :title="item.catalog.title"
            :year="item.catalog.release_year"
            :poster-url="item.catalog.poster_url"
            :media-type="item.catalog.media_type"
            :availability="item.availability"
            :request-status="item.request_status"
            :progress-percent="item.queue?.progress_percent"
            :requesting="requestingKey === itemKey(item)"
            @select="handleSelect(item)"
            @request="handleRequest(item)"
            @play="handlePlay(item)"
          />
        </MediaRow>
      </template>
    </main>

    <MediaDetailModal
      :item="selectedItem"
      :details="appState.catalog.selectedDetails"
      :loading="appState.catalog.loadingDetails"
      :requesting="selectedItem ? requestingKey === itemKey(selectedItem) : false"
      @close="handleCloseModal"
      @request="selectedItem && handleRequest(selectedItem)"
      @play="selectedItem && handlePlay(selectedItem)"
    />
  </div>
</template>

<style scoped>
.content {
  position: relative;
  z-index: 3;
  padding: 1.5rem 1.5rem 3.5rem;
  display: flex;
  flex-direction: column;
  gap: 2.25rem;

  &.over-hero {
    margin-top: -23.5rem;
    padding-top: 0;
  }

  .feedback {
    margin: 0;
    font-size: 0.875rem;
    color: var(--text-muted);

    &.error {
      color: var(--status-danger);
    }
  }
}
</style>

<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'
import {
  api,
  jellyfinImageUrl,
  type IndexedMediaItem,
  type MediaType,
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
import type { DiscoverCompany } from '../data/providers'
import { CATALOG_VIEW_CONFIGS, type CatalogViewMode } from '../data/views'
import { playbackProvider } from '../playback'
import { appState } from '../state'

const props = defineProps<{
  mode: CatalogViewMode
}>()

const router = useRouter()

const requestingKey = ref<string | null>(null)
const selectedItem = ref<UnifiedMediaItem | null>(null)
const heroSlides = ref<UnifiedMediaItem[]>([])
const becauseRow = ref<{ title: string; items: UnifiedMediaItem[] } | null>(null)

const viewConfig = computed(() => CATALOG_VIEW_CONFIGS[props.mode])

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

const availableForView = computed<UnifiedMediaItem[]>(() => {
  const all = appState.library.items
    .filter((item) => item.availability === 'available')
    .map(indexedToUnified)

  if (props.mode === 'movies') {
    return all.filter((item) => item.catalog.media_type === 'movie')
  }
  if (props.mode === 'series') {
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
  if (props.mode === 'movies') {
    return { title: 'Popular Movies', items: appState.catalog.popularMovies }
  }
  if (props.mode === 'series') {
    return { title: 'Popular Series', items: appState.catalog.popularSeries }
  }
  return { title: 'Popular Anime Series', items: appState.catalog.animeSeries }
})

const secondRow = computed(() => {
  if (props.mode === 'movies') {
    return { title: 'Upcoming Movies', items: appState.catalog.upcomingMovies }
  }
  if (props.mode === 'series') {
    return { title: 'Upcoming Series', items: appState.catalog.upcomingSeries }
  }
  return { title: 'Anime Movies', items: appState.catalog.animeMovies }
})

const isLoading = computed(() => {
  if (props.mode === 'anime') {
    return (
      appState.catalog.loadingAnime &&
      !firstRow.value.items.length &&
      !secondRow.value.items.length
    )
  }
  return appState.catalog.loadingTrending && !firstRow.value.items.length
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

function refreshHeroSlides() {
  const recPool = [...firstRow.value.items, ...secondRow.value.items]
  heroSlides.value = buildMixedHeroSlides(availableForView.value, recPool, 8, 4)
}

async function loadBecauseRow() {
  becauseRow.value = null
  const pool = availableForView.value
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

function itemKey(item: UnifiedMediaItem): string {
  return `${item.catalog.media_type}-${item.catalog.tmdb_id}`
}

function routeMediaSegment(mediaType: MediaType): 'movie' | 'tv' {
  return mediaType === 'series' ? 'tv' : 'movie'
}

function handleSelect(item: UnifiedMediaItem) {
  selectedItem.value = item
  appState.catalog.clearDetails()
  void appState.catalog.loadDetails(item.catalog.media_type, item.catalog.tmdb_id)
}

function handleCloseModal() {
  selectedItem.value = null
  appState.catalog.clearDetails()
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

watch(
  () => props.mode,
  async (mode) => {
    appState.catalog.clearProviderFeed()
    const tasks: Promise<void>[] = []

    if (!appState.library.items.length) {
      tasks.push(appState.library.load())
    }

    if (mode === 'anime') {
      if (!appState.catalog.animeSeries.length && !appState.catalog.animeMovies.length) {
        tasks.push(appState.catalog.loadAnime())
      }
    } else if (!appState.catalog.popularMovies.length && !appState.catalog.popularSeries.length) {
      tasks.push(appState.catalog.loadDiscover())
    }

    tasks.push(appState.catalog.loadDynamicRows(CATALOG_VIEW_CONFIGS[mode].rows))

    await Promise.all(tasks)
    refreshHeroSlides()
    void loadBecauseRow()
  },
  { immediate: true },
)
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
    <HeroSkeleton v-else-if="isLoading" />

    <main :class="['content', { 'over-hero': heroSlides.length > 0 || isLoading }]">
      <template v-if="isLoading">
        <MediaRowSkeleton v-for="idx in 3" :key="`skel-${idx}`" />
      </template>

      <p
        v-else-if="appState.catalog.error && !firstRow.items.length && !secondRow.items.length"
        class="feedback error"
      >
        {{ appState.catalog.error }}
      </p>

      <template v-else>
        <MediaRow v-if="availableForView.length" :title="`Available ${viewConfig.title}`">
          <MediaCard
            v-for="item in availableForView"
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

        <MediaRow v-if="firstRow.items.length" :title="firstRow.title">
          <MediaCard
            v-for="item in firstRow.items"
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

        <MediaRow :title="viewConfig.companyTitle">
          <CompanyCard
            v-for="company in viewConfig.companies"
            :key="`${company.kind}-${company.id}`"
            :name="company.name"
            :logo-url="company.logoUrl"
            @select="handleSelectCompany(company)"
          />
        </MediaRow>

        <MediaRow v-if="secondRow.items.length" :title="secondRow.title">
          <MediaCard
            v-for="item in secondRow.items"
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

        <template v-for="row in displayDynamicRows" :key="row.id">
          <MediaRow
            v-if="row.items.length"
            :title="row.title"
          >
            <MediaCard
              v-for="item in row.items"
              :key="`${row.id}-${itemKey(item)}`"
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

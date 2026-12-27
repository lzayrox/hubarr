<script setup lang="ts">
import { ArrowLeft, Loader2 } from '@lucide/vue'
import { computed, onUnmounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { api, formatApiError, type DiscoverParams, type MediaType, type UnifiedMediaItem } from '../api'
import { MediaCard, MediaDetailModal, MediaRow, MediaRowSkeleton } from '../components'
import { findCompany, type ProviderKind } from '../data/providers'
import { playbackProvider } from '../playback'
import { appState } from '../state'
import { Button, Skeleton } from '../ui'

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

function itemKey(item: UnifiedMediaItem): string {
  return `${item.catalog.media_type}-${item.catalog.tmdb_id}`
}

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

async function loadBrand() {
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
      api.discover(baseDiscoverParams(1, 'popularity.desc')),
      api.discover(baseDiscoverParams(1, 'vote_average.desc')),
      api.discover(secondaryParams).catch(() => [] as UnifiedMediaItem[]),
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

async function loadMore() {
  if (loadingMore.value || !hasMore.value) return
  loadingMore.value = true
  const nextPage = currentPage.value + 1
  const prevCount = allItems.value.length
  try {
    const incoming = await api.discover(baseDiscoverParams(nextPage, 'popularity.desc'))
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

function disconnectObserver() {
  scrollObserver?.disconnect()
  scrollObserver = null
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

onUnmounted(() => {
  disconnectObserver()
})

function routeMediaSegment(mediaType: MediaType): 'movie' | 'tv' {
  return mediaType === 'series' ? 'tv' : 'movie'
}

function handleBack() {
  if (window.history.state?.back) {
    router.back()
    return
  }
  void router.push({ name: kind.value === 'network' ? 'series' : 'movies' })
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

watch(
  () => [route.params.kind, route.params.id] as const,
  () => {
    void loadBrand()
  },
  { immediate: true },
)
</script>

<template>
  <section class="brand-page">
    <div v-if="loading" class="banner-skel">
      <Skeleton width="84px" height="22px" radius="999px" />
      <Skeleton width="260px" height="72px" radius="12px" />
      <Skeleton width="180px" height="14px" radius="4px" />
    </div>

    <header v-else class="banner">
      <img
        v-if="bannerBackdrop"
        :src="bannerBackdrop"
        alt=""
        class="bg"
      />
      <div class="scrim" />
      <div class="bottom-fade" />

      <Button
        variant="ghost"
        class="back"
        aria-label="Go back"
        @click="handleBack"
      >
        <ArrowLeft :size="20" />
      </Button>

      <div class="center">
        <span class="kind-pill">{{ kindLabel }}</span>
        <img
          v-if="company?.logoUrl"
          :src="company.logoUrl"
          :alt="displayName"
          class="logo"
        />
        <h1 v-else class="title">{{ displayName }}</h1>
        <p v-if="libraryMatches.length" class="meta">
          {{ libraryMatches.length }} available in your library
        </p>
      </div>
    </header>

    <div class="content">
      <template v-if="loading">
        <MediaRowSkeleton v-for="idx in 2" :key="`brand-skel-${idx}`" />
      </template>

      <p v-else-if="error && !popularItems.length" class="feedback error">
        {{ error }}
      </p>

      <template v-else>
        <MediaRow v-if="libraryMatches.length" title="In Your Library">
          <MediaCard
            v-for="item in libraryMatches"
            :key="`lib-${itemKey(item)}`"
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

        <MediaRow v-if="popularItems.length" :title="firstRowTitle">
          <MediaCard
            v-for="item in popularItems"
            :key="`pop-${itemKey(item)}`"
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

        <MediaRow v-if="secondaryItems.length" :title="secondaryRowTitle">
          <MediaCard
            v-for="item in secondaryItems"
            :key="`sec-${itemKey(item)}`"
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

        <MediaRow v-if="topRatedItems.length" title="Top Rated">
          <MediaCard
            v-for="item in topRatedItems"
            :key="`top-${itemKey(item)}`"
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

        <section v-if="allItems.length" class="all-section">
          <h2 class="heading">All from {{ displayName }}</h2>
          <div class="poster-grid">
            <MediaCard
              v-for="item in allItems"
              :key="`all-${itemKey(item)}`"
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
          </div>

          <div v-if="hasMore" ref="loadMoreRef" class="load-more">
            <Button variant="secondary" :disabled="loadingMore" @click="loadMore">
              <Loader2 v-if="loadingMore" :size="15" class="spin" />
              <span>{{ loadingMore ? 'Loading...' : 'Load more' }}</span>
            </Button>
          </div>
        </section>
      </template>
    </div>

    <MediaDetailModal
      :item="selectedItem"
      :details="appState.catalog.selectedDetails"
      :loading="appState.catalog.loadingDetails"
      :requesting="selectedItem ? requestingKey === itemKey(selectedItem) : false"
      @close="handleCloseModal"
      @request="selectedItem && handleRequest(selectedItem)"
      @play="selectedItem && handlePlay(selectedItem)"
    />
  </section>
</template>

<style scoped>
.brand-page {
  min-height: calc(100vh - 56px);
  display: flex;
  flex-direction: column;

  .banner-skel {
    height: 320px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 1rem;
    background: var(--bg-sunken);
  }

  .banner {
    position: relative;
    height: 340px;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    background: #101016;

    .bg {
      position: absolute;
      inset: 0;
      width: 100%;
      height: 100%;
      object-fit: cover;
      object-position: center 25%;
      opacity: 0.42;
      filter: blur(2px) saturate(1.1);
      transform: scale(1.04);
    }

    .scrim {
      position: absolute;
      inset: 0;
      background: radial-gradient(
        circle at 50% 45%,
        rgba(16, 16, 24, 0.35) 0%,
        rgba(10, 10, 16, 0.85) 75%
      );
    }

    .bottom-fade {
      position: absolute;
      inset: auto 0 0 0;
      height: 120px;
      background: linear-gradient(to top, var(--bg-app), transparent);
    }

    .back {
      position: absolute;
      top: 1.25rem;
      left: 1.25rem;
      z-index: 3;
      color: rgba(255, 255, 255, 0.9);
    }

    .center {
      position: relative;
      z-index: 2;
      padding: 0 1.5rem;
      display: flex;
      flex-direction: column;
      align-items: center;
      gap: 0.85rem;
      text-align: center;
    }

    .kind-pill {
      padding: 0.2rem 0.65rem;
      border-radius: 999px;
      font-size: 0.7rem;
      font-weight: 700;
      text-transform: uppercase;
      letter-spacing: 0.09em;
      color: rgba(255, 255, 255, 0.86);
      background: rgba(255, 255, 255, 0.12);
      backdrop-filter: blur(8px);
    }

    .logo {
      max-width: min(320px, 72vw);
      max-height: 108px;
      width: auto;
      height: auto;
      object-fit: contain;
      filter: drop-shadow(0 8px 24px rgba(0, 0, 0, 0.6));
    }

    .title {
      margin: 0;
      font-size: clamp(2rem, 4.5vw, 3.25rem);
      font-weight: 800;
      letter-spacing: -0.03em;
      color: #ffffff;
      text-shadow: 0 6px 24px rgba(0, 0, 0, 0.6);
    }

    .meta {
      margin: 0;
      font-size: 0.84rem;
      color: rgba(255, 255, 255, 0.78);
    }
  }

  .content {
    padding: 1.5rem 1.5rem 4.5rem;
    display: flex;
    flex-direction: column;
    gap: 2.5rem;
  }

  .all-section {
    display: flex;
    flex-direction: column;
    gap: 1.25rem;

    .heading {
      margin: 0;
      font-size: 1.125rem;
      font-weight: 700;
      letter-spacing: -0.015em;
    }

    .poster-grid {
      display: grid;
      grid-template-columns: repeat(auto-fill, minmax(216px, 1fr));
      gap: 4.25rem 1.25rem;
      padding-top: 1.25rem;
      padding-bottom: 1.5rem;
    }

    .load-more {
      display: flex;
      justify-content: center;
      padding-top: 1rem;
    }
  }

  .spin {
    animation: brand-spin 0.8s linear infinite;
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

@keyframes brand-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>

<script setup lang="ts">
import { ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import type { MediaType, UnifiedMediaItem } from '../api'
import { MediaCard, MediaDetailModal } from '../components'
import { playbackProvider } from '../providers/playback'
import { appState } from '../state'
import { Skeleton } from '../ui'

const route = useRoute()
const router = useRouter()

const requestingKey = ref<string | null>(null)
const selectedItem = ref<UnifiedMediaItem | null>(null)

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
  () => route.query.q,
  (raw) => {
    const query = typeof raw === 'string' ? raw : ''
    void appState.catalog.search(query)
  },
  { immediate: true },
)
</script>

<template>
  <section class="view-page">
    <header class="header">
      <h1 class="title">
        {{ appState.catalog.searchQuery ? `Results for "${appState.catalog.searchQuery}"` : 'Search' }}
      </h1>
    </header>

    <p v-if="!appState.catalog.searchQuery" class="feedback">
      Type in the search bar to find movies and series.
    </p>

    <div v-else-if="appState.catalog.loadingSearch" class="poster-grid" aria-hidden="true">
      <div v-for="idx in 10" :key="`search-skel-${idx}`" class="card-skeleton">
        <Skeleton width="58px" height="19px" radius="6px 6px 0 0" class="tab" />
        <Skeleton width="216px" height="324px" radius="12px" />
      </div>
    </div>

    <p v-else-if="appState.catalog.error" class="feedback error">
      {{ appState.catalog.error }}
    </p>

    <p v-else-if="!appState.catalog.searchResults.length" class="feedback">
      No matches found for "{{ appState.catalog.searchQuery }}".
    </p>

    <div v-else class="poster-grid">
      <MediaCard
        v-for="item in appState.catalog.searchResults"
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
.view-page {
  padding: 2rem 1.5rem 4rem;
  display: flex;
  flex-direction: column;
  gap: 1.5rem;

  .header {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;

    .title {
      margin: 0;
      font-size: 1.5rem;
      font-weight: 700;
      letter-spacing: -0.02em;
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

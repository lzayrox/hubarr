<script setup lang="ts">
import { MediaCard, MediaDetailModal } from '../../components'
import { Button, Skeleton } from '../../ui'
import { useLibrary, type StatusFilter, type TypeFilter } from './LibraryView.controller'

const {
  library,
  catalog,
  typeFilter,
  statusFilter,
  selectedEntry,
  enrichingPosters,
  searchingKey,
  filteredEntries,
  entryKey,
  handleSelect,
  handleCloseModal,
  handlePlay,
  handleArrSearch,
} = useLibrary()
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
      v-if="library.loading && !library.items.length"
      class="poster-grid"
      aria-hidden="true"
    >
      <div v-for="idx in 12" :key="`lib-skel-${idx}`" class="card-skeleton">
        <Skeleton width="58px" height="19px" radius="6px 6px 0 0" class="tab" />
        <Skeleton width="216px" height="324px" radius="12px" />
      </div>
    </div>

    <p v-else-if="library.error" class="feedback error">
      {{ library.error }}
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
      :details="catalog.selectedDetails"
      :arr-id="selectedEntry?.arrId ?? null"
      :loading="catalog.loadingDetails"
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

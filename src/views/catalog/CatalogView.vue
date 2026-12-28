<script setup lang="ts">
import {
  CompanyCard,
  HeroCarousel,
  HeroSkeleton,
  MediaCard,
  MediaDetailModal,
  MediaRow,
  MediaRowSkeleton,
} from '../../components'
import type { CatalogViewMode } from '../../data/views'
import { useCatalog } from './CatalogView.controller'

const props = defineProps<{
  mode: CatalogViewMode
}>()

const {
  catalog,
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
} = useCatalog(() => props.mode)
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
    <HeroSkeleton v-else-if="isHeroLoading" />

    <main :class="['content', { 'over-hero': heroSlides.length > 0 || isHeroLoading }]">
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

      <template v-if="isLoading && !hasExternalRows">
        <MediaRowSkeleton v-for="idx in 3" :key="`skel-${idx}`" />
      </template>

      <p
        v-else-if="catalog.error && !hasExternalRows"
        class="feedback error"
      >
        {{ catalog.error }}
      </p>

      <template v-else>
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
      :details="catalog.selectedDetails"
      :loading="catalog.loadingDetails"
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

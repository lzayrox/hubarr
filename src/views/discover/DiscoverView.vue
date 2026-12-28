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
import { useDiscover } from './DiscoverView.controller'

const {
  catalog,
  studios,
  networks,
  requestingKey,
  selectedItem,
  heroSlides,
  becauseRow,
  resumeItems,
  availableItems,
  hasExternalCatalog,
  isHeroLoading,
  itemKey,
  mediaImageUrl,
  handleSelect,
  handleCloseModal,
  handleSelectCompany,
  handlePlay,
  handleRequest,
  handlePlayResume,
} = useDiscover()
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
      <MediaRow v-if="resumeItems.length" title="Continue Watching">
        <MediaCard
          v-for="entry in resumeItems"
          :key="`resume-${entry.jellyfin_id}`"
          :title="entry.title"
          :year="entry.release_year"
          :poster-url="mediaImageUrl(entry.poster_jellyfin_id, 'primary')"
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

      <template v-if="catalog.loadingTrending && !hasExternalCatalog">
        <MediaRowSkeleton v-for="idx in 3" :key="`skel-${idx}`" />
      </template>

      <p v-else-if="catalog.error && !hasExternalCatalog && !selectedItem" class="feedback error">
        {{ catalog.error }}
      </p>

      <template v-else>
        <MediaRow v-if="catalog.trending.length" title="Trending Now">
          <MediaCard
            v-for="item in catalog.trending"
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
            v-for="studio in studios"
            :key="`studio-${studio.id}`"
            :name="studio.name"
            :logo-url="studio.logoUrl"
            @select="handleSelectCompany(studio)"
          />
        </MediaRow>

        <MediaRow v-if="catalog.popularMovies.length" title="Popular Movies">
          <MediaCard
            v-for="item in catalog.popularMovies"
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

        <MediaRow v-if="catalog.upcomingMovies.length" title="Upcoming Movies">
          <MediaCard
            v-for="item in catalog.upcomingMovies"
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
            v-for="network in networks"
            :key="`network-${network.id}`"
            :name="network.name"
            :logo-url="network.logoUrl"
            @select="handleSelectCompany(network)"
          />
        </MediaRow>

        <MediaRow v-if="catalog.popularSeries.length" title="Popular Series">
          <MediaCard
            v-for="item in catalog.popularSeries"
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

        <MediaRow v-if="catalog.upcomingSeries.length" title="Upcoming Series">
          <MediaCard
            v-for="item in catalog.upcomingSeries"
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

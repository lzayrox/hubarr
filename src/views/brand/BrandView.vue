<script setup lang="ts">
import { ArrowLeft, Loader2 } from '@lucide/vue'
import { MediaCard, MediaDetailModal, MediaRow, MediaRowSkeleton } from '../../components'
import { Button, Skeleton } from '../../ui'
import { useBrand } from './BrandView.controller'

const {
  catalog,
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
} = useBrand()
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
      :details="catalog.selectedDetails"
      :loading="catalog.loadingDetails"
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

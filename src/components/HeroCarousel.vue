<script setup lang="ts">
import { ChevronLeft, ChevronRight, Info, Star } from '@lucide/vue'
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import type { UnifiedMediaItem } from '../api'
import { Badge, Button } from '../ui'
import MediaButton from './media/MediaButton.vue'

const props = withDefaults(
  defineProps<{
    items: UnifiedMediaItem[]
    autoPlayMs?: number
    maxSlides?: number
  }>(),
  {
    autoPlayMs: 7000,
    maxSlides: 8,
  },
)

const emit = defineEmits<{
  play: [item: UnifiedMediaItem]
  select: [item: UnifiedMediaItem]
  request: [item: UnifiedMediaItem]
}>()

const slides = computed(() => props.items.slice(0, props.maxSlides))
const activeIndex = ref(0)
const isPaused = ref(false)
const brokenBackdrops = ref<Record<string, boolean>>({})

const activeItem = computed(() => slides.value[activeIndex.value] ?? null)

function slideKey(item: UnifiedMediaItem): string {
  return `${item.catalog.media_type}-${item.catalog.tmdb_id}`
}

function slideImage(item: UnifiedMediaItem): string | null {
  const key = slideKey(item)
  if (item.catalog.backdrop_url && !brokenBackdrops.value[key]) {
    return item.catalog.backdrop_url
  }
  return item.catalog.poster_url
}

function onImageError(item: UnifiedMediaItem) {
  const key = slideKey(item)
  if (!brokenBackdrops.value[key]) {
    brokenBackdrops.value = { ...brokenBackdrops.value, [key]: true }
  }
}

function ratingPercent(rating: number | null): number | null {
  if (rating == null || rating <= 0) return null
  return Math.round(rating * 10)
}

function goTo(index: number) {
  const total = slides.value.length
  if (total === 0) return
  activeIndex.value = ((index % total) + total) % total
  restartTimer()
}

function next() {
  goTo(activeIndex.value + 1)
}

function prev() {
  goTo(activeIndex.value - 1)
}

let timer: ReturnType<typeof setInterval> | null = null

function clearTimer() {
  if (timer) {
    clearInterval(timer)
    timer = null
  }
}

function restartTimer() {
  clearTimer()
  if (slides.value.length <= 1 || props.autoPlayMs <= 0) return
  timer = setInterval(() => {
    if (!isPaused.value) {
      activeIndex.value = (activeIndex.value + 1) % slides.value.length
    }
  }, props.autoPlayMs)
}

watch(
  () => slides.value.length,
  (len) => {
    if (activeIndex.value >= len) activeIndex.value = 0
    restartTimer()
  },
)

onMounted(restartTimer)
onUnmounted(clearTimer)
</script>

<template>
  <section
    v-if="activeItem"
    class="hero-carousel"
    @mouseenter="isPaused = true"
    @mouseleave="isPaused = false"
  >
    <div class="slides-bg">
      <img
        v-for="(slide, idx) in slides"
        :key="slideKey(slide)"
        :src="slideImage(slide) ?? undefined"
        :alt="slide.catalog.title"
        :class="['bg-img', { active: idx === activeIndex }]"
        @error="onImageError(slide)"
      />
    </div>

    <div class="scrim-left" />
    <div class="scrim-bottom" />

    <Button
      v-if="slides.length > 1"
      variant="icon"
      class="arrow left"
      aria-label="Previous featured item"
      @click="prev"
    >
      <ChevronLeft :size="26" class="chevron-left" />
    </Button>

    <Button
      v-if="slides.length > 1"
      variant="icon"
      class="arrow right"
      aria-label="Next featured item"
      @click="next"
    >
      <ChevronRight :size="26" class="chevron-right" />
    </Button>

    <div class="inner">
      <Transition name="hero-text" mode="out-in">
        <div :key="slideKey(activeItem)" class="copy">
          <div class="badges">
            <Badge :variant="activeItem.catalog.media_type">
              {{ activeItem.catalog.media_type === 'series' ? 'Series' : 'Movie' }}
            </Badge>
          </div>

          <h1 class="title">{{ activeItem.catalog.title }}</h1>

          <div class="meta">
            <span v-if="activeItem.catalog.release_year">
              {{ activeItem.catalog.release_year }}
            </span>
            <span
              v-if="ratingPercent(activeItem.catalog.rating) != null"
              class="rating"
            >
              <Star :size="14" fill="currentColor" />
              {{ ratingPercent(activeItem.catalog.rating) }}%
            </span>
          </div>

          <p v-if="activeItem.catalog.overview" class="overview">
            {{ activeItem.catalog.overview }}
          </p>

          <div class="actions">
            <MediaButton
              variant="button"
              :availability="activeItem.availability"
              :request-status="activeItem.request_status"
              :progress-percent="activeItem.queue?.progress_percent"
              @play="emit('play', activeItem)"
              @request="emit('request', activeItem)"
              @inspect="emit('select', activeItem)"
            />
            <Button
              variant="secondary"
              class="details-btn"
              @click="emit('select', activeItem)"
            >
              <Info :size="16" />
              <span>Details</span>
            </Button>
          </div>
        </div>
      </Transition>

      <div v-if="slides.length > 1" class="indicators" role="tablist" aria-label="Featured slides">
        <button
          v-for="(slide, idx) in slides"
          :key="`dot-${slideKey(slide)}`"
          type="button"
          role="tab"
          :aria-selected="idx === activeIndex"
          :aria-label="`Show ${slide.catalog.title}`"
          :class="['dot', { active: idx === activeIndex }]"
          @click="goTo(idx)"
        />
      </div>
    </div>
  </section>
</template>

<style scoped>
.hero-carousel {
  position: relative;
  width: 100%;
  min-height: calc(100vh - 56px);
  overflow: hidden;
  background: var(--bg-sunken);
  display: flex;
  align-items: flex-end;

  .slides-bg {
    position: absolute;
    inset: 0;
    z-index: 0;
  }

  .bg-img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    object-position: center 22%;
    opacity: 0;
    transform: scale(1.02);
    transition: opacity 0.7s ease, transform 1.1s cubic-bezier(0.22, 1, 0.36, 1);
    pointer-events: none;

    &.active {
      opacity: 1;
      transform: scale(1);
    }
  }

  .scrim-left {
    position: absolute;
    inset: 0;
    z-index: 1;
    pointer-events: none;
    background: linear-gradient(
      to right,
      rgba(12, 12, 16, 0.9) 4%,
      rgba(12, 12, 16, 0.72) 28%,
      rgba(12, 12, 16, 0.34) 54%,
      rgba(12, 12, 16, 0) 78%
    );
  }

  .scrim-bottom {
    position: absolute;
    inset: 0;
    z-index: 1;
    pointer-events: none;
    background: linear-gradient(
      to top,
      var(--bg-app) 0%,
      rgba(17, 17, 17, 0.9) 16%,
      rgba(12, 12, 16, 0.55) 36%,
      rgba(12, 12, 16, 0) 62%
    );

    @supports (color: color-mix(in srgb, red, blue)) {
      background: linear-gradient(
        to top,
        var(--bg-app) 0%,
        color-mix(in srgb, var(--bg-app) 90%, transparent) 16%,
        rgba(12, 12, 16, 0.55) 36%,
        transparent 62%
      );
    }
  }

  .inner {
    position: relative;
    z-index: 2;
    width: 100%;
    padding: 6rem 3.75rem 25rem;
    display: flex;
    flex-direction: column;
    gap: 1.5rem;
  }

  .copy {
    max-width: 580px;
    display: flex;
    flex-direction: column;
    gap: 0.75rem;
  }

  .badges {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem;
  }

  .title {
    margin: 0;
    font-size: clamp(2rem, 4.2vw, 3.35rem);
    font-weight: 800;
    line-height: 1.05;
    letter-spacing: -0.03em;
    color: #f5f6fa;
    text-shadow: 0 2px 24px rgba(0, 0, 0, 0.45);
  }

  .meta {
    display: flex;
    align-items: center;
    gap: 0.85rem;
    font-size: 0.9rem;
    font-weight: 500;
    color: rgba(245, 246, 250, 0.84);
  }

  .rating {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    color: #fbbf24;
    font-weight: 600;
  }

  .overview {
    margin: 0;
    font-size: 1rem;
    line-height: 1.58;
    color: rgba(245, 246, 250, 0.8);
    display: -webkit-box;
    -webkit-line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .actions {
    margin-top: 0.35rem;
    display: flex;
    align-items: center;
    gap: 0.7rem;
  }

  .details-btn {
    background: rgba(255, 255, 255, 0.14);
    backdrop-filter: blur(10px);
    color: #f5f6fa;
    box-shadow: none;

    &:hover:not(:disabled) {
      background: rgba(255, 255, 255, 0.24);
      color: #ffffff;
    }
  }

  .indicators {
    display: flex;
    align-items: center;
    gap: 0.45rem;

    .dot {
      width: 22px;
      height: 5px;
      padding: 0;
      border: none;
      border-radius: 999px;
      background: rgba(255, 255, 255, 0.32);
      cursor: pointer;
      transition: width 0.25s cubic-bezier(0.22, 1, 0.36, 1), background 0.2s ease;

      &:hover {
        background: rgba(255, 255, 255, 0.6);
      }

      &.active {
        width: 44px;
        background: var(--accent-9);
      }
    }
  }

  .arrow {
    position: absolute;
    top: 34%;
    transform: translateY(-50%);
    z-index: 4;
    width: 42px;
    height: 42px;
    border-radius: 999px;
    color: #f5f6fa;
    opacity: 0.7;
    transition: opacity 0.18s ease, background 0.18s ease;

    &:hover:not(:disabled) {
      opacity: 1;
      background: rgba(12, 12, 16, 0.62);
      backdrop-filter: blur(8px);
      color: #ffffff;
    }

    &.left {
      left: 0.75rem;
    }

    &.right {
      right: 0.75rem;
    }
  }

  .chevron-left {
    transform: translateX(-1px);
  }

  .chevron-right {
    transform: translateX(1px);
  }

  @media (max-width: 720px) {
    .inner {
      padding: 0 1.5rem 2rem;
    }

    .arrow {
      display: none;
    }
  }
}

.hero-text-enter-active,
.hero-text-leave-active {
  transition: opacity 0.28s ease, transform 0.32s cubic-bezier(0.22, 1, 0.36, 1);
}

.hero-text-enter-from {
  opacity: 0;
  transform: translateY(10px);
}

.hero-text-leave-to {
  opacity: 0;
  transform: translateY(-6px);
}
</style>

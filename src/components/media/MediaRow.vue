<script setup lang="ts">
import { ChevronLeft, ChevronRight } from '@lucide/vue'
import { onMounted, onUnmounted, ref } from 'vue'
import { platform } from '../../providers/platform'

defineProps<{
  title: string
}>()

const trackRef = ref<HTMLElement | null>(null)
const canScrollLeft = ref(false)
const canScrollRight = ref(false)

function updateScrollState() {
  const el = trackRef.value
  if (!el) return
  canScrollLeft.value = el.scrollLeft > 16
  canScrollRight.value = el.scrollLeft + el.clientWidth < el.scrollWidth - 16
}

function scrollTrack(direction: -1 | 1) {
  const el = trackRef.value
  if (!el) return
  el.scrollBy({
    left: direction * Math.max(el.clientWidth * 0.82, 320),
    behavior: platform.target === 'tizen' ? 'auto' : 'smooth',
  })
}

let resizeObserver: ResizeObserver | null = null

onMounted(() => {
  updateScrollState()
  if (trackRef.value && typeof ResizeObserver !== 'undefined') {
    resizeObserver = new ResizeObserver(updateScrollState)
    resizeObserver.observe(trackRef.value)
  }
})

onUnmounted(() => {
  resizeObserver?.disconnect()
})
</script>

<template>
  <section class="media-row">
    <div class="header">
      <h2 class="title">{{ title }}</h2>
      <div class="actions">
        <slot name="action" />
      </div>
    </div>

    <div class="carousel">
      <button
        v-show="canScrollLeft"
        type="button"
        class="edge left"
        aria-label="Scroll left"
        @click="scrollTrack(-1)"
      >
        <ChevronLeft :size="26" class="chevron" />
      </button>

      <div
        ref="trackRef"
        class="track"
        @scroll="updateScrollState"
      >
        <slot />
      </div>

      <button
        v-show="canScrollRight"
        type="button"
        class="edge right"
        aria-label="Scroll right"
        @click="scrollTrack(1)"
      >
        <ChevronRight :size="26" class="chevron" />
      </button>
    </div>
  </section>
</template>

<style scoped>
.media-row {
  position: relative;
  z-index: 1;
  display: flex;
  flex-direction: column;
  gap: 0.25rem;

  &:hover,
  &:focus-within {
    z-index: 20;

    .edge {
      opacity: 1;
    }
  }

  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding: 0 0.25rem;
  }

  .title {
    margin: 0;
    font-size: 1.2rem;
    font-weight: 600;
    letter-spacing: -0.015em;
    color: var(--text-primary);
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }

  .carousel {
    --track-pad-top: 1.1rem;
    --track-pad-bottom: 5.25rem;
    --track-pull-bottom: 3.75rem;
    position: relative;
  }

  .track {
    position: relative;
    z-index: 1;
    display: flex;
    gap: 1.1rem;
    overflow-x: auto;
    scroll-snap-type: x proximity;
    padding: var(--track-pad-top) 0.5rem var(--track-pad-bottom);
    margin-bottom: calc(var(--track-pull-bottom) * -1);
    scrollbar-width: none;

    &::-webkit-scrollbar {
      display: none;
    }
  }

  .edge {
    position: absolute;
    top: var(--track-pad-top);
    bottom: calc(var(--track-pad-bottom) - var(--track-pull-bottom));
    width: 80px;
    border: none;
    padding: 0;
    display: flex;
    align-items: center;
    z-index: 10;
    cursor: pointer;
    color: var(--text-primary);
    opacity: 0;
    transition: opacity 0.18s ease, background 0.18s ease, color 0.18s ease;

    &:focus-visible {
      opacity: 1;
      outline: 2px solid var(--accent-8);
      outline-offset: -2px;
    }

    &:hover {
      .chevron {
        transform: scale(1.12);
      }
    }

    &.left {
      left: 0;
      justify-content: flex-start;
      padding-left: 0.9rem;
      background: linear-gradient(
        to right,
        rgba(17, 17, 17, 0.88) 0%,
        rgba(17, 17, 17, 0.45) 55%,
        transparent 100%
      );

      @supports (color: color-mix(in srgb, red, blue)) {
        background: linear-gradient(
          to right,
          color-mix(in srgb, var(--bg-app) 88%, transparent) 0%,
          color-mix(in srgb, var(--bg-app) 45%, transparent) 55%,
          transparent 100%
        );
      }

      &:hover {
        background: linear-gradient(
          to right,
          rgba(17, 17, 17, 0.96) 0%,
          rgba(17, 17, 17, 0.62) 60%,
          transparent 100%
        );

        @supports (color: color-mix(in srgb, red, blue)) {
          background: linear-gradient(
            to right,
            color-mix(in srgb, var(--bg-app) 96%, transparent) 0%,
            color-mix(in srgb, var(--bg-app) 62%, transparent) 60%,
            transparent 100%
          );
        }
      }
    }

    &.right {
      right: 0;
      justify-content: flex-end;
      padding-right: 0.9rem;
      background: linear-gradient(
        to left,
        rgba(17, 17, 17, 0.88) 0%,
        rgba(17, 17, 17, 0.45) 55%,
        transparent 100%
      );

      @supports (color: color-mix(in srgb, red, blue)) {
        background: linear-gradient(
          to left,
          color-mix(in srgb, var(--bg-app) 88%, transparent) 0%,
          color-mix(in srgb, var(--bg-app) 45%, transparent) 55%,
          transparent 100%
        );
      }

      &:hover {
        background: linear-gradient(
          to left,
          rgba(17, 17, 17, 0.96) 0%,
          rgba(17, 17, 17, 0.62) 60%,
          transparent 100%
        );

        @supports (color: color-mix(in srgb, red, blue)) {
          background: linear-gradient(
            to left,
            color-mix(in srgb, var(--bg-app) 96%, transparent) 0%,
            color-mix(in srgb, var(--bg-app) 62%, transparent) 60%,
            transparent 100%
          );
        }
      }
    }
  }

  .chevron {
    filter: drop-shadow(0 2px 6px rgba(0, 0, 0, 0.55));
    transition: transform 0.16s ease;
  }
}

.media-row .track :deep(> *) {
  flex: 0 0 auto;
  scroll-snap-align: start;
}
</style>

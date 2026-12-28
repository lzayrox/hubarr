<script setup lang="ts">
import { AlertTriangle, Check, Clock, Download } from '@lucide/vue'
import { computed, nextTick, ref, watch } from 'vue'
import type { AvailabilityState, MediaType, RequestStatus } from '../../api'
import { platform } from '../../providers/platform'
import { Badge, Skeleton } from '../../ui'
import MediaButton from './MediaButton.vue'

const CURRENT_YEAR = new Date().getFullYear()

const props = defineProps<{
  title: string
  year?: number | null
  posterUrl?: string | null
  mediaType?: MediaType
  availability?: AvailabilityState
  requestStatus?: RequestStatus | null
  arrId?: number | null
  progressPercent?: number | null
  resumePercent?: number | null
  requesting?: boolean
  searching?: boolean
  loadingPoster?: boolean
}>()

defineEmits<{
  select: []
  request: []
  play: []
  search: []
}>()

const imgRef = ref<HTMLImageElement | null>(null)
const imageLoaded = ref(false)
const imageError = ref(false)

const showSkeleton = computed(
  () => Boolean(props.loadingPoster) || Boolean(props.posterUrl && !imageLoaded.value && !imageError.value),
)

const showPlaceholder = computed(
  () => !props.loadingPoster && (!props.posterUrl || imageError.value),
)

function onImageLoad() {
  imageLoaded.value = true
  imageError.value = false
}

function onImageError() {
  imageLoaded.value = false
  imageError.value = true
}

watch(
  () => props.posterUrl,
  async (url) => {
    imageLoaded.value = false
    imageError.value = false
    if (!url) return
    await nextTick()
    if (imgRef.value?.complete && imgRef.value.naturalWidth > 0) {
      imageLoaded.value = true
    }
  },
  { immediate: true },
)

const statusMeta = computed(() => {
  switch (props.availability) {
    case 'available':
      return { label: 'Available', className: 'is-ok', icon: Check }
    case 'downloading': {
      const pct = props.progressPercent != null ? Math.round(props.progressPercent) : null
      return {
        label: pct != null ? `${pct}%` : 'Downloading',
        className: 'is-info',
        icon: Download,
      }
    }
    case 'pending_import':
      return { label: 'Pending import', className: 'is-warn', icon: Clock }
    case 'missing_on_disk':
      return { label: 'Missing on disk', className: 'is-danger', icon: AlertTriangle }
    default:
      if (props.arrId != null && props.year != null && props.year < CURRENT_YEAR) {
        return { label: 'Missing file', className: 'is-danger', icon: AlertTriangle }
      }
      if (props.requestStatus === 'pending') {
        return { label: 'Pending approval', className: 'is-warn', icon: Clock }
      }
      if (props.requestStatus && props.requestStatus !== 'declined') {
        const label =
          props.requestStatus === 'available' ? 'Available' : 'Waiting'
        return { label, className: 'is-muted', icon: Clock }
      }
      return null
  }
})

const progressBar = computed(() => {
  if (props.availability === 'downloading' && props.progressPercent != null) {
    return {
      width: `${Math.max(0, Math.min(100, props.progressPercent))}%`,
      className: 'is-info',
    }
  }
  if (props.resumePercent != null && props.resumePercent > 0) {
    return {
      width: `${Math.max(0, Math.min(100, props.resumePercent))}%`,
      className: 'is-resume',
    }
  }
  return null
})
</script>

<template>
  <article class="media-card">
    <div v-if="mediaType" class="badge-slot">
      <Badge :variant="mediaType" tab>
        {{ mediaType === 'series' ? 'Series' : 'Movie' }}
      </Badge>
    </div>

    <div class="poster-wrap">
      <button
        type="button"
        class="poster"
        :aria-label="year ? `${title} (${year})` : title"
        @click="$emit('select')"
      >
        <Skeleton
          v-if="showSkeleton"
          width="100%"
          height="100%"
          radius="var(--card-radius)"
          class="skeleton"
        />
        <img
          v-if="posterUrl && !imageError"
          ref="imgRef"
          :src="posterUrl"
          :alt="title"
          :class="['img', { loaded: imageLoaded }]"
          loading="lazy"
          @load="onImageLoad"
          @error="onImageError"
        />
        <div v-else-if="showPlaceholder" class="placeholder">
          <span>{{ title }}</span>
        </div>

        <span
          v-if="statusMeta && !showSkeleton"
          :class="['status-pill', statusMeta.className]"
          :title="statusMeta.label"
          :aria-label="statusMeta.label"
        >
          <component :is="statusMeta.icon" :size="13" :stroke-width="2.5" />
        </span>

        <div v-if="progressBar && !showSkeleton" class="progress-track">
          <div
            :class="['progress-fill', progressBar.className]"
            :style="{ width: progressBar.width }"
          />
        </div>

        <div v-if="!showSkeleton" class="overlay">
          <span class="title">{{ title }}</span>
          <span v-if="year" class="year">{{ year }}</span>
        </div>
      </button>

      <MediaButton
        v-if="platform.capabilities.supportsHover"
        variant="tab"
        class="request-tab"
        :availability="availability"
        :request-status="requestStatus"
        :arr-id="arrId"
        :release-year="year"
        :progress-percent="progressPercent"
        :requesting="requesting"
        :searching="searching"
        @request="$emit('request')"
        @play="$emit('play')"
        @search="$emit('search')"
        @inspect="$emit('select')"
      />
    </div>
  </article>
</template>

<style scoped>
.media-card {
  --card-radius: 12px;
  position: relative;
  z-index: 1;
  width: 216px;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  text-align: left;

  &:hover,
  &:focus-within {
    z-index: 5;

    .poster-wrap {
      transform: scale(1.055);
    }

    .poster {
      box-shadow: 0 22px 42px rgba(0, 0, 0, 0.45), 0 8px 18px rgba(0, 0, 0, 0.28);
    }

    .overlay {
      opacity: 1;
      transform: translateY(0);
    }

    .request-tab {
      opacity: 1;
      pointer-events: auto;
      transform: translateY(0);
      transition:
        transform 0.2s cubic-bezier(0.22, 1, 0.36, 1) 0.18s,
        opacity 0.15s ease 0.18s,
        background 0.15s ease;
    }
  }

  .badge-slot {
    position: relative;
    z-index: 2;
    flex-shrink: 0;
    margin-left: var(--card-radius);
    margin-bottom: -1px;
    line-height: 0;
  }

  .poster-wrap {
    position: relative;
    width: 100%;
    height: 324px;
    aspect-ratio: 2 / 3;
    transform-origin: center top;
    transition: transform 0.38s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .poster {
    position: relative;
    z-index: 1;
    width: 100%;
    height: 100%;
    padding: 0;
    overflow: hidden;
    border: none;
    outline: none;
    border-radius: var(--card-radius);
    background: var(--bg-surface);
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
    box-shadow: var(--shadow-floating);
    transition: box-shadow 0.38s cubic-bezier(0.22, 1, 0.36, 1);

    &:focus:not(:focus-visible) {
      outline: none;
    }
  }

  .skeleton {
    position: absolute;
    inset: 0;
    z-index: 1;
  }

  .img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
    opacity: 0;
    transition: opacity 0.28s ease;

    &.loaded {
      opacity: 1;
    }
  }

  .placeholder {
    width: 100%;
    height: 100%;
    padding: 0.9rem;
    display: flex;
    align-items: center;
    justify-content: center;
    text-align: center;
    font-size: 0.85rem;
    color: var(--text-muted);
  }

  .status-pill {
    position: absolute;
    top: 0.5rem;
    right: 0.5rem;
    width: 24px;
    height: 24px;
    border-radius: 999px;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    color: #ffffff;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.35);

    &.is-ok {
      background: var(--status-ok);
    }

    &.is-info {
      background: var(--status-info);
    }

    &.is-warn {
      background: var(--status-warn);
    }

    &.is-danger {
      background: var(--status-danger);
    }

    &.is-muted {
      background: rgba(24, 24, 30, 0.85);
      color: rgba(255, 255, 255, 0.9);
      backdrop-filter: blur(6px);
    }
  }

  .progress-track {
    position: absolute;
    inset: auto 0 0 0;
    height: 3px;
    background: rgba(0, 0, 0, 0.5);
    z-index: 2;
  }

  .progress-fill {
    height: 100%;
    background: var(--status-info);
    transition: width 0.25s ease;

    &.is-resume {
      background: var(--accent-9);
    }
  }

  .overlay {
    position: absolute;
    inset: auto 0 0 0;
    padding: 2.25rem 0.75rem 0.75rem;
    display: flex;
    flex-direction: column;
    gap: 0.12rem;
    background: linear-gradient(
      to top,
      rgba(0, 0, 0, 0.86) 0%,
      rgba(0, 0, 0, 0.45) 55%,
      transparent 100%
    );
    opacity: 0;
    transform: translateY(6px);
    transition: opacity 0.28s ease, transform 0.32s cubic-bezier(0.22, 1, 0.36, 1);
  }

  .title {
    font-size: 0.84rem;
    font-weight: 600;
    line-height: 1.25;
    color: #ffffff;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .year {
    font-size: 0.72rem;
    color: rgba(255, 255, 255, 0.72);
  }

  .request-tab {
    position: absolute;
    z-index: 0;
    top: calc(100% - 2px);
    left: var(--card-radius);
    right: var(--card-radius);
    opacity: 0;
    pointer-events: none;
    transform: translateY(-100%);
    transition:
      transform 0.16s ease 0s,
      opacity 0.12s ease 0s,
      background 0.15s ease;
  }
}
</style>

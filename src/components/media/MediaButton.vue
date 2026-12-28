<script setup lang="ts">
import { AlertTriangle, Clock, Download, Play, Plus, RefreshCw } from '@lucide/vue'
import { computed } from 'vue'
import type { AvailabilityState, RequestStatus } from '../../api'
import { Button } from '../../ui'

export type MediaButtonVariant = 'tab' | 'button'

const CURRENT_YEAR = new Date().getFullYear()

const props = withDefaults(
  defineProps<{
    variant?: MediaButtonVariant
    availability?: AvailabilityState
    requestStatus?: RequestStatus | null
    arrId?: number | null
    releaseYear?: number | null
    progressPercent?: number | null
    requesting?: boolean
    searching?: boolean
    disabled?: boolean
  }>(),
  {
    variant: 'button',
    availability: 'not_requested',
    requestStatus: null,
    arrId: null,
    releaseYear: null,
    progressPercent: null,
    requesting: false,
    searching: false,
    disabled: false,
  },
)

const emit = defineEmits<{
  request: []
  play: []
  inspect: []
  search: []
}>()

const isReleasedMissing = computed(
  () =>
    props.availability === 'not_requested' &&
    props.arrId != null &&
    props.releaseYear != null &&
    props.releaseYear < CURRENT_YEAR,
)

const stateConfig = computed(() => {
  if (props.availability === 'available') {
    return {
      tone: 'tone-ok',
      label: 'Play',
      icon: Play,
      action: 'play' as const,
      interactive: true,
    }
  }

  if (props.availability === 'downloading') {
    const pct = props.progressPercent != null ? Math.round(props.progressPercent) : null
    return {
      tone: 'tone-info',
      label: pct != null ? `${pct}%` : 'Downloading',
      icon: Download,
      action: 'inspect' as const,
      interactive: true,
    }
  }

  if (props.availability === 'pending_import') {
    return {
      tone: 'tone-warn',
      label: 'Pending',
      icon: Clock,
      action: 'inspect' as const,
      interactive: true,
    }
  }

  if (props.availability === 'missing_on_disk' || isReleasedMissing.value) {
    const canSearch = props.arrId != null
    return {
      tone: 'tone-danger',
      label: props.searching ? 'Searching...' : canSearch ? 'Search' : 'Missing',
      icon: canSearch ? RefreshCw : AlertTriangle,
      action: (canSearch ? 'search' : 'inspect') as 'search' | 'inspect',
      interactive: true,
    }
  }

  if (props.requestStatus === 'pending') {
    const canSearch = props.arrId != null
    return {
      tone: 'tone-warn',
      label: props.searching ? 'Searching...' : canSearch ? 'Search' : 'Pending',
      icon: canSearch ? RefreshCw : Clock,
      action: (canSearch ? 'search' : 'none') as 'search' | 'none',
      interactive: canSearch,
    }
  }

  if (props.requestStatus && props.requestStatus !== 'declined') {
    const label =
      props.requestStatus === 'available' ? 'Available' : 'Waiting'
    return {
      tone: 'tone-muted',
      label,
      icon: Clock,
      action: 'none' as const,
      interactive: false,
    }
  }

  return {
    tone: 'tone-accent',
    label: props.requesting ? 'Sending...' : 'Request',
    icon: Plus,
    action: 'request' as const,
    interactive: true,
  }
})

function handleClick() {
  if (props.disabled || props.requesting || props.searching || !stateConfig.value.interactive) return
  if (stateConfig.value.action === 'play') emit('play')
  else if (stateConfig.value.action === 'request') emit('request')
  else if (stateConfig.value.action === 'search') emit('search')
  else if (stateConfig.value.action === 'inspect') emit('inspect')
}
</script>

<template>
  <Button
    variant="primary"
    :class="['media-btn', stateConfig.tone, { 'is-tab': variant === 'tab' }]"
    :disabled="disabled || requesting || searching || !stateConfig.interactive"
    @click.stop="handleClick"
  >
    <component
      :is="stateConfig.icon"
      :size="variant === 'tab' ? 15 : 16"
      :stroke-width="2.4"
      :fill="stateConfig.action === 'play' ? 'currentColor' : 'none'"
    />
    <span>{{ stateConfig.label }}</span>
  </Button>
</template>

<style scoped>
.media-btn {
  &.is-tab {
    gap: 0.35rem;
    padding: 0.42rem 0.75rem 0.4rem;
    border-radius: 0 0 9px 9px;
    font-size: 0.875rem;
    font-weight: 600;

    &:hover:active:not(:disabled) {
      transform: translateY(0);
    }
  }

  &.tone-accent {
    background: var(--accent-9);
    color: var(--accent-contrast);

    &:hover:not(:disabled) {
      background: var(--accent-10);
    }
  }

  &.tone-ok {
    background: var(--status-ok);
    color: #062116;

    &:hover:not(:disabled) {
      background: #4ade80;

      @supports (color: color-mix(in srgb, red, blue)) {
        background: color-mix(in srgb, var(--status-ok) 88%, #ffffff);
      }
      color: #062116;
    }
  }

  &.tone-info {
    background: var(--status-info);
    color: #ffffff;

    &:hover:not(:disabled) {
      background: #2563eb;

      @supports (color: color-mix(in srgb, red, blue)) {
        background: color-mix(in srgb, var(--status-info) 88%, #000000);
      }
    }
  }

  &.tone-warn {
    background: var(--status-warn);
    color: #1f1400;

    &:hover:not(:disabled) {
      background: #fcd34d;

      @supports (color: color-mix(in srgb, red, blue)) {
        background: color-mix(in srgb, var(--status-warn) 88%, #ffffff);
      }
      color: #1f1400;
    }
  }

  &.tone-danger {
    background: var(--status-danger);
    color: #ffffff;

    &:hover:not(:disabled) {
      background: #dc2626;

      @supports (color: color-mix(in srgb, red, blue)) {
        background: color-mix(in srgb, var(--status-danger) 88%, #000000);
      }
    }
  }

  &.tone-muted {
    background: var(--bg-surface);
    color: var(--text-secondary);
    box-shadow: var(--shadow-floating-sm);
    opacity: 0.95;
  }
}
</style>

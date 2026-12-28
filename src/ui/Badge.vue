<script setup lang="ts">
export type BadgeVariant = 'movie' | 'series' | 'ok' | 'info' | 'warn' | 'danger' | 'neutral'

withDefaults(
  defineProps<{
    variant?: BadgeVariant
    tab?: boolean
  }>(),
  {
    variant: 'neutral',
    tab: false,
  },
)
</script>

<template>
  <span :class="['badge', variant, { tab }]">
    <slot />
  </span>
</template>

<style scoped>
.badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.25rem;
  padding: 0.18rem 0.5rem;
  border-radius: 999px;
  font-size: 0.65rem;
  font-weight: 700;
  line-height: 1.1;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  white-space: nowrap;
  user-select: none;

  &.tab {
    padding: 0.22rem 0.65rem 0.24rem;
    border-radius: 8px 8px 0 0;
  }

  &.movie {
    background: #2563eb;
    color: #ffffff;

    @supports (color: color-mix(in srgb, red, blue)) {
      background: color-mix(in srgb, var(--status-info) 88%, #000);
    }
  }

  &.series {
    background: var(--accent-9);
    color: var(--accent-contrast);
  }

  &.ok {
    background: rgba(52, 211, 153, 0.18);
    color: var(--status-ok);

    @supports (color: color-mix(in srgb, red, blue)) {
      background: color-mix(in srgb, var(--status-ok) 18%, transparent);
    }
  }

  &.info {
    background: rgba(96, 165, 250, 0.18);
    color: var(--status-info);

    @supports (color: color-mix(in srgb, red, blue)) {
      background: color-mix(in srgb, var(--status-info) 18%, transparent);
    }
  }

  &.warn {
    background: rgba(251, 191, 36, 0.18);
    color: var(--status-warn);

    @supports (color: color-mix(in srgb, red, blue)) {
      background: color-mix(in srgb, var(--status-warn) 18%, transparent);
    }
  }

  &.danger {
    background: rgba(248, 113, 113, 0.18);
    color: var(--status-danger);

    @supports (color: color-mix(in srgb, red, blue)) {
      background: color-mix(in srgb, var(--status-danger) 18%, transparent);
    }
  }

  &.neutral {
    background: var(--bg-surface);
    color: var(--text-secondary);
  }
}
</style>

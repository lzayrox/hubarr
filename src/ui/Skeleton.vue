<script setup lang="ts">
withDefaults(
  defineProps<{
    width?: string
    height?: string
    radius?: string
  }>(),
  {
    width: '100%',
    height: '1rem',
    radius: '8px',
  },
)
</script>

<template>
  <div
    class="skeleton"
    aria-hidden="true"
    :style="{
      width,
      height,
      borderRadius: radius,
    }"
  />
</template>

<style scoped>
.skeleton {
  position: relative;
  overflow: hidden;
  background: var(--bg-surface);
  flex-shrink: 0;

  &::after {
    content: '';
    position: absolute;
    inset: 0;
    transform: translateX(-100%);
    background: linear-gradient(
      90deg,
      transparent 0%,
      rgba(128, 128, 128, 0.22) 50%,
      transparent 100%
    );

    @supports (color: color-mix(in srgb, red, blue)) {
      background: linear-gradient(
        90deg,
        transparent 0%,
        color-mix(in srgb, var(--gray-7) 26%, transparent) 50%,
        transparent 100%
      );
    }
    animation: skeleton-shimmer 1.45s ease-in-out infinite;
  }

  @media (prefers-reduced-motion: reduce) {
    &::after {
      animation: none;
    }
  }
}

@keyframes skeleton-shimmer {
  100% {
    transform: translateX(100%);
  }
}
</style>

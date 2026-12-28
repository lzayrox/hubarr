<script setup lang="ts">
import { Skeleton } from '../../ui'

withDefaults(
  defineProps<{
    count?: number
    hideTitle?: boolean
  }>(),
  {
    count: 8,
    hideTitle: false,
  },
)
</script>

<template>
  <section class="row-skeleton" aria-hidden="true">
    <div v-if="!hideTitle" class="header">
      <Skeleton width="180px" height="22px" radius="6px" />
    </div>
    <div class="track">
      <div v-for="idx in count" :key="idx" class="card">
        <Skeleton width="58px" height="19px" radius="6px 6px 0 0" class="tab" />
        <Skeleton width="216px" height="324px" radius="12px" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.row-skeleton {
  display: flex;
  flex-direction: column;
  gap: 0.75rem;

  .header {
    display: flex;
    align-items: center;
  }

  .track {
    display: flex;
    gap: 1.1rem;
    overflow: hidden;
    padding-top: 0.35rem;
  }

  .card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    flex-shrink: 0;
  }

  .tab {
    margin-left: 12px;
  }
}
</style>

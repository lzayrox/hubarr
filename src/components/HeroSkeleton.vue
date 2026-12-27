<script setup lang="ts">
import { Skeleton } from '../ui'
</script>

<template>
  <section class="hero-skeleton" aria-hidden="true">
    <div class="inner">
      <div class="copy">
        <div class="badges">
          <Skeleton width="64px" height="22px" radius="5px" />
          <Skeleton width="84px" height="22px" radius="5px" />
        </div>
        <Skeleton width="78%" height="46px" radius="8px" />
        <Skeleton width="46%" height="46px" radius="8px" />
        <div class="meta">
          <Skeleton width="48px" height="16px" radius="4px" />
          <Skeleton width="58px" height="16px" radius="4px" />
        </div>
        <Skeleton width="92%" height="15px" radius="4px" />
        <Skeleton width="76%" height="15px" radius="4px" />
        <div class="actions">
          <Skeleton width="96px" height="36px" radius="6px" />
          <Skeleton width="102px" height="36px" radius="6px" />
        </div>
      </div>

      <div class="dots">
        <Skeleton width="28px" height="6px" radius="999px" />
        <Skeleton v-for="idx in 5" :key="idx" width="8px" height="6px" radius="999px" />
      </div>
    </div>
  </section>
</template>

<style scoped>
.hero-skeleton {
  position: relative;
  width: 100%;
  min-height: calc(100vh - 56px);
  background: var(--bg-sunken);
  display: flex;
  align-items: flex-end;
  overflow: hidden;

  .inner {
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

  .badges,
  .meta,
  .actions,
  .dots {
    display: flex;
    align-items: center;
    gap: 0.55rem;
  }

  .actions {
    margin-top: 0.35rem;
  }

  .dots {
    margin-top: 0.25rem;
  }
}
</style>

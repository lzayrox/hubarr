<script setup lang="ts">
import { ref, watch } from 'vue'

const props = defineProps<{
  name: string
  logoUrl?: string
  active?: boolean
}>()

defineEmits<{
  select: []
}>()

const imgFailed = ref(false)

watch(
  () => props.logoUrl,
  () => {
    imgFailed.value = false
  },
)
</script>

<template>
  <button
    type="button"
    :class="['company-card', { active }]"
    :aria-label="props.name"
    :title="props.name"
    @click="$emit('select')"
  >
    <img
      v-if="props.logoUrl && !imgFailed"
      :src="props.logoUrl"
      :alt="props.name"
      loading="lazy"
      @error="imgFailed = true"
    />
    <span v-else class="wordmark">{{ props.name }}</span>
  </button>
</template>

<style scoped>
.company-card {
  width: 216px;
  height: 112px;
  padding: 1.35rem 1.75rem;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  border: none;
  border-radius: 12px;
  background: var(--bg-surface);
  box-shadow: var(--shadow-floating);
  cursor: pointer;
  transform-origin: center top;
  transition:
    transform 0.3s cubic-bezier(0.22, 1, 0.36, 1),
    background 0.2s ease,
    box-shadow 0.3s cubic-bezier(0.22, 1, 0.36, 1);

  &:hover,
  &:focus-visible {
    background: var(--bg-hover);
    transform: scale(1.04);
    box-shadow: 0 18px 34px rgba(0, 0, 0, 0.38), 0 6px 14px rgba(0, 0, 0, 0.22);
    outline: none;
  }

  &.active {
    background: var(--accent-4);
    box-shadow: 0 0 0 2px var(--accent-9), var(--shadow-floating);
  }

  img {
    width: auto;
    height: auto;
    max-width: 100%;
    max-height: 100%;
    object-fit: contain;
    display: block;
    filter: var(--company-logo-filter);
    transition: opacity 0.2s ease, filter 0.2s ease;
  }

  .wordmark {
    font-size: 1rem;
    font-weight: 800;
    letter-spacing: -0.02em;
    color: var(--text-primary);
    text-align: center;
    line-height: 1.2;
  }
}
</style>

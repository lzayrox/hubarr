<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { useVideoPlayerContext } from './VideoPlayer.context'

const player = useVideoPlayerContext()
const rootRef = ref<HTMLElement | null>(null)

onMounted(() => {
  player.seekBarRef.value = rootRef.value
})

onBeforeUnmount(() => {
  if (player.seekBarRef.value === rootRef.value) {
    player.seekBarRef.value = null
  }
})
</script>

<template>
  <div
    ref="rootRef"
    class="seek-bar"
    role="slider"
    aria-label="Seek"
    :aria-valuemin="0"
    :aria-valuemax="Math.round(player.effectiveDuration.value)"
    :aria-valuenow="Math.round(player.currentTime.value)"
    @pointerdown="player.onSeekPointerDown"
    @pointermove="player.onSeekPointerMove"
    @pointerup="player.onSeekPointerUp"
    @pointercancel="player.onSeekPointerUp"
    @pointerleave="player.onSeekPointerLeave"
  >
    <span
      v-if="player.hoverTime.value !== null"
      class="tooltip"
      :style="{ left: `${player.hoverPercent.value}%` }"
    >
      {{ player.formatTime(player.hoverTime.value) }}
    </span>
    <div class="track">
      <div class="buffered" :style="{ width: `${player.bufferedPercent.value}%` }" />
      <div class="played" :style="{ width: `${player.playedPercent.value}%` }" />
      <div class="thumb" :style="{ left: `${player.playedPercent.value}%` }" />
    </div>
  </div>
</template>

<style scoped>
.seek-bar {
  position: relative;
  height: 22px;
  display: flex;
  align-items: center;
  cursor: pointer;
  touch-action: none;

  &:hover,
  &:active {
    .track {
      height: 6px;
    }

    .thumb {
      transform: translate(-50%, -50%) scale(1);
    }
  }

  .track {
    position: relative;
    width: 100%;
    height: 4px;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.22);
    transition: height 0.12s ease;
  }

  .buffered {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 999px;
    background: rgba(255, 255, 255, 0.32);
  }

  .played {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: 999px;
    background: var(--accent-9);
  }

  .thumb {
    position: absolute;
    top: 50%;
    width: 14px;
    height: 14px;
    border-radius: 999px;
    background: #ffffff;
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.45);
    transform: translate(-50%, -50%) scale(0);
    transition: transform 0.12s ease;
  }

  .tooltip {
    position: absolute;
    bottom: 24px;
    transform: translateX(-50%);
    padding: 0.2rem 0.45rem;
    border-radius: 4px;
    font-size: 0.72rem;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    color: #ffffff;
    background: rgba(15, 15, 20, 0.88);
    pointer-events: none;
    white-space: nowrap;
  }
}
</style>

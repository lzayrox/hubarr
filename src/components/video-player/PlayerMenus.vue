<script setup lang="ts">
import {
  Captions,
  CircleCheck,
  ListVideo,
  Maximize2,
  Minimize2,
  Settings,
  SignalHigh,
  SignalLow,
  SignalMedium,
  SkipForward,
  ToggleLeft,
  ToggleRight,
} from '@lucide/vue'
import { onBeforeUnmount, onMounted, ref } from 'vue'
import { uiState } from '../../state'
import { Button } from '../../ui'
import { useVideoPlayerContext } from './VideoPlayer.context'

const player = useVideoPlayerContext()
const rootRef = ref<HTMLElement | null>(null)

onMounted(() => {
  player.menusContainerRef.value = rootRef.value
})

onBeforeUnmount(() => {
  if (player.menusContainerRef.value === rootRef.value) {
    player.menusContainerRef.value = null
  }
})
</script>

<template>
  <div ref="rootRef" class="controls-group right-controls">
    <div v-if="player.hasEpisodesList.value" :class="['menu-anchor', { open: uiState.menu.is('player-episodes') }]">
      <div v-if="uiState.menu.is('player-episodes')" class="popover episodes">
        <h2 class="popover-title">Episodes</h2>
        <div class="popover-list">
          <button
            v-for="ep in player.episodes.value"
            :key="ep.id"
            type="button"
            :class="['popover-item', { active: player.activeMediaId.value === ep.id }]"
            @click="player.selectEpisode(ep.id)"
          >
            <span class="label">{{ player.formatEpisodeLabel(ep) }}</span>
            <CircleCheck
              v-if="player.activeMediaId.value === ep.id"
              :size="18"
              class="selected-icon"
            />
          </button>
        </div>
      </div>

      <Button
        variant="ghost"
        :class="['btn', 'menu-trigger', { active: uiState.menu.is('player-episodes') }]"
        aria-label="Episodes"
        title="Episodes"
        @click="player.toggleMenu('episodes')"
      >
        <ListVideo :size="20" />
      </Button>
    </div>

    <Button
      v-if="player.hasNextEpisode.value"
      variant="ghost"
      class="btn"
      aria-label="Next episode"
      title="Next episode"
      @click="player.requestNextEpisode"
    >
      <SkipForward :size="20" fill="currentColor" />
    </Button>

    <div :class="['menu-anchor', { open: uiState.menu.is('player-tracks') }]">
      <div v-if="uiState.menu.is('player-tracks')" class="popover tracks">
        <div class="col">
          <h2 class="popover-title">Audio</h2>
          <div class="popover-list">
            <button
              v-for="track in player.audioTracks.value"
              :key="track.index"
              type="button"
              :class="['popover-item', { active: player.activeAudioIndex.value === track.index }]"
              @click="player.selectAudio(track.index)"
            >
              <span class="label">{{ player.formatTrackLabel(track) }}</span>
              <CircleCheck
                v-if="player.activeAudioIndex.value === track.index"
                :size="18"
                class="selected-icon"
              />
            </button>
            <p v-if="!player.audioTracks.value.length" class="empty">Default audio</p>
          </div>
        </div>

        <div class="divider" />

        <div class="col">
          <h2 class="popover-title">Subtitles/CC</h2>
          <div class="popover-list">
            <button
              type="button"
              :class="['popover-item', { active: player.selectedSubtitleIndex.value === null }]"
              @click="player.selectSubtitle(null)"
            >
              <span class="label">Off</span>
              <CircleCheck
                v-if="player.selectedSubtitleIndex.value === null"
                :size="18"
                class="selected-icon"
              />
            </button>
            <button
              v-for="track in player.textSubtitles.value"
              :key="track.index"
              type="button"
              :class="['popover-item', { active: player.selectedSubtitleIndex.value === track.index }]"
              @click="player.selectSubtitle(track.index)"
            >
              <span class="label">
                {{ player.formatTrackLabel(track) }}
                <span v-if="player.isAssTrack(track)" class="ass-tag">ASS</span>
              </span>
              <CircleCheck
                v-if="player.selectedSubtitleIndex.value === track.index"
                :size="18"
                class="selected-icon"
              />
            </button>
          </div>
        </div>
      </div>

      <Button
        variant="ghost"
        :class="['btn', 'menu-trigger', { active: uiState.menu.is('player-tracks') }]"
        aria-label="Audio and subtitles"
        title="Audio & subtitles"
        @click="player.toggleMenu('tracks')"
      >
        <Captions :size="20" />
      </Button>
    </div>

    <div :class="['menu-anchor', { open: uiState.menu.is('player-speed') }]">
      <div v-if="uiState.menu.is('player-speed')" class="popover speed">
        <h2 class="popover-title">Speed</h2>
        <div class="popover-list">
          <button
            v-for="rate in player.SPEED_OPTIONS"
            :key="rate"
            type="button"
            :class="['popover-item', { active: player.playbackRate.value === rate }]"
            @click="player.setSpeed(rate)"
          >
            <span class="label">
              {{ rate === 1 ? '1x (Normal)' : player.formatSpeed(rate) }}
            </span>
            <CircleCheck
              v-if="player.playbackRate.value === rate"
              :size="18"
              class="selected-icon"
            />
          </button>
        </div>
      </div>

      <Button
        variant="ghost"
        :class="['btn', 'speed-btn', 'menu-trigger', { active: uiState.menu.is('player-speed') }]"
        aria-label="Playback speed"
        title="Playback speed"
        @click="player.toggleMenu('speed')"
      >
        {{ player.formatSpeed(player.playbackRate.value) }}
      </Button>
    </div>

    <div :class="['menu-anchor', { open: uiState.menu.is('player-settings') }]">
      <div v-if="uiState.menu.is('player-settings')" class="popover settings">
        <h2 class="popover-title">Settings</h2>
        <button
          type="button"
          class="popover-toggle-row"
          role="switch"
          :aria-checked="player.autoplayEnabled.value"
          @click="player.toggleAutoplayNext"
        >
          <span class="label">Autoplay Next</span>
          <ToggleRight v-if="player.autoplayEnabled.value" :size="28" class="toggle-icon on" />
          <ToggleLeft v-else :size="28" class="toggle-icon" />
        </button>

        <h2 class="popover-title section">Quality</h2>
        <div class="popover-list">
          <button
            v-for="option in player.QUALITY_OPTIONS"
            :key="option.bitrate"
            type="button"
            :class="[
              'popover-item',
              'quality-item',
              { active: player.activeQualityBitrate.value === option.bitrate },
            ]"
            @click="player.selectQuality(option.bitrate)"
          >
            <span class="icon-wrap">
              <SignalHigh v-if="option.icon === 'high'" :size="16" />
              <SignalMedium v-else-if="option.icon === 'medium'" :size="16" />
              <SignalLow v-else :size="16" />
            </span>
            <span class="copy">
              <span class="label">{{ option.label }}</span>
              <span class="desc">{{ option.description }}</span>
            </span>
            <CircleCheck
              v-if="player.activeQualityBitrate.value === option.bitrate"
              :size="18"
              class="selected-icon"
            />
          </button>
        </div>
      </div>

      <Button
        variant="ghost"
        :class="['btn', 'menu-trigger', { active: uiState.menu.is('player-settings') }]"
        aria-label="Settings"
        title="Settings"
        @click="player.toggleMenu('settings')"
      >
        <Settings :size="20" />
      </Button>
    </div>

    <Button
      variant="ghost"
      class="btn"
      :aria-label="player.isFullscreen.value ? 'Exit fullscreen' : 'Fullscreen'"
      @click="player.toggleFullscreen"
    >
      <Minimize2 v-if="player.isFullscreen.value" :size="20" />
      <Maximize2 v-else :size="20" />
    </Button>
  </div>
</template>

<style scoped>
.controls-group {
  display: flex;
  align-items: center;
  gap: 0.25rem;
}

.btn {
  width: 38px;
  height: 38px;
  color: rgba(255, 255, 255, 0.92);

  &:hover:not(:disabled) {
    background: transparent;
    color: var(--accent-9);
  }
}

.speed-btn {
  width: auto;
  min-width: 38px;
  padding: 0 0.45rem;
  font-size: 0.84rem;
  font-weight: 600;
  font-variant-numeric: tabular-nums;
}

.menu-anchor {
  position: relative;
  display: flex;
  align-items: center;

  .menu-trigger.active {
    background: rgba(23, 23, 28, 0.95);
    color: #ffffff;
    border-radius: 0 0 8px 8px;

    &:hover:not(:disabled) {
      background: rgba(23, 23, 28, 0.95);
      color: var(--accent-9);
    }
  }
}

.popover {
  position: absolute;
  bottom: calc(100% + 0px);
  right: 0;
  z-index: 10;
  background: rgba(23, 23, 28, 0.95);
  backdrop-filter: blur(14px);
  border-radius: 10px 10px 0 10px;
  box-shadow: 0 14px 36px rgba(0, 0, 0, 0.55);
  color: #f5f6fa;
  overflow: hidden;

  &.episodes {
    width: 320px;
    max-width: 88vw;
    max-height: min(380px, 64vh);
    display: flex;
    flex-direction: column;
  }

  &.tracks {
    display: flex;
    min-width: 360px;
    max-width: min(460px, 88vw);
    max-height: min(360px, 60vh);
  }

  &.speed {
    width: 168px;
    max-height: min(320px, 60vh);
    display: flex;
    flex-direction: column;
  }

  &.settings {
    width: 280px;
    max-width: 88vw;
    max-height: min(380px, 64vh);
    display: flex;
    flex-direction: column;
  }

  .col {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .divider {
    width: 1px;
    background: rgba(255, 255, 255, 0.08);
  }

  .popover-title {
    margin: 0;
    padding: 0.9rem 1rem 0.5rem;
    font-size: 0.875rem;
    font-weight: 700;
    color: #ffffff;

    &.section {
      padding-top: 0.75rem;
      border-top: 1px solid rgba(255, 255, 255, 0.08);
    }
  }

  .popover-list {
    overflow-y: auto;
    padding-bottom: 0.45rem;
    scrollbar-width: thin;
    scrollbar-color: rgba(255, 255, 255, 0.2) transparent;
  }

  .popover-item,
  .popover-toggle-row {
    width: 100%;
    border: none;
    background: transparent;
    color: rgba(255, 255, 255, 0.86);
    font: inherit;
    font-size: 0.825rem;
    text-align: left;
    padding: 0.65rem 1rem;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
    cursor: pointer;
    transition: background 0.14s ease, color 0.14s ease;

    &:hover {
      background: rgba(255, 255, 255, 0.06);
      color: #ffffff;
    }
  }

  .popover-item.active {
    background: rgba(255, 255, 255, 0.09);
    color: #ffffff;
  }

  .label {
    line-height: 1.3;
    word-break: break-word;
  }

  .ass-tag {
    margin-left: 0.35rem;
    padding: 0.08rem 0.32rem;
    border-radius: 4px;
    font-size: 0.62rem;
    font-weight: 700;
    letter-spacing: 0.04em;
    background: var(--accent-a4);
    color: var(--accent-11);
  }

  .empty {
    margin: 0;
    padding: 0.65rem 1rem;
    font-size: 0.8rem;
    color: rgba(255, 255, 255, 0.5);
  }

  .selected-icon {
    flex-shrink: 0;
    color: var(--accent-9);
  }

  .toggle-icon {
    flex-shrink: 0;
    color: rgba(255, 255, 255, 0.45);
    transition: color 0.16s ease;

    &.on {
      color: var(--accent-9);
    }
  }

  .quality-item {
    align-items: flex-start;

    .icon-wrap {
      flex-shrink: 0;
      margin-top: 0.15rem;
      color: rgba(255, 255, 255, 0.65);
      display: inline-flex;
    }

    &.active .icon-wrap {
      color: var(--accent-9);
    }

    .copy {
      flex: 1;
      min-width: 0;
      display: flex;
      flex-direction: column;
      gap: 0.2rem;
    }

    .desc {
      font-size: 0.72rem;
      line-height: 1.3;
      color: rgba(255, 255, 255, 0.56);
    }
  }
}
</style>

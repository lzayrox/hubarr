<script setup lang="ts">
import {
  ArrowLeft,
  Loader2,
  Pause,
  Play,
  RotateCcw,
  RotateCw,
  Volume1,
  Volume2,
  VolumeX,
} from '@lucide/vue'
import { provide } from 'vue'
import type { PlaybackInfo, PlaybackProgressEvent } from '../../api'
import { Button } from '../../ui'
import PlayerMenus from './PlayerMenus.vue'
import PlayerSeekBar from './PlayerSeekBar.vue'
import { VIDEO_PLAYER_KEY } from './VideoPlayer.context'
import { useVideoPlayer, type VideoPlayerProps } from './VideoPlayer.controller'

const props = withDefaults(defineProps<VideoPlayerProps>(), {
  loading: false,
  error: null,
  autoplayNext: true,
  initialVolume: 1,
  initialMuted: false,
  initialPlaybackRate: 1,
})

const emit = defineEmits<{
  close: []
  nextEpisode: []
  selectEpisode: [episodeId: string]
  selectAudio: [index: number]
  selectQuality: [bitrate: number]
  toggleAutoplay: [enabled: boolean]
  volumeChange: [volume: number, muted: boolean]
  speedChange: [rate: number]
  progress: [
    payload: {
      info: PlaybackInfo
      event: PlaybackProgressEvent
      positionSeconds: number
      isPaused: boolean
    },
  ]
}>()

const player = useVideoPlayer(props, emit)
provide(VIDEO_PLAYER_KEY, player)

const {
  playerRef,
  videoRef,
  isPlaying,
  currentTime,
  volume,
  isMuted,
  controlsVisible,
  hoveringControls,
  activeMenu,
  engine,
  activeError,
  canRenderVideo,
  isReady,
  showSpinner,
  playerClasses,
  avplaySubtitleText,
  textSubtitles,
  effectiveDuration,
  effectiveVolume,
  showControls,
  formatTime,
  formatTrackLabel,
  subtitleUrl,
  revealControls,
  onStageClick,
  onStageDoubleClick,
  togglePlay,
  skip,
  toggleMute,
  onVolumeInput,
  videoEvents,
} = player
</script>

<template>
  <section
    ref="playerRef"
    :class="playerClasses"
    :aria-label="`Playing ${title}`"
    @mousemove="revealControls"
    @mouseleave="isPlaying && activeMenu === null && (controlsVisible = false)"
  >
    <div
      class="stage"
      @click="onStageClick"
      @dblclick="onStageDoubleClick"
    >
      <video
        v-if="engine === 'hls'"
        v-show="canRenderVideo"
        ref="videoRef"
        class="video"
        autoplay
        playsinline
        crossorigin="anonymous"
        v-on="videoEvents"
      >
        <track
          v-for="track in textSubtitles"
          :key="`${info?.media_source_id}-${track.index}`"
          kind="subtitles"
          :srclang="track.language ?? undefined"
          :label="formatTrackLabel(track)"
          :src="subtitleUrl(track)"
        />
      </video>

      <div v-if="engine === 'avplay' && avplaySubtitleText" class="avplay-subtitle">
        {{ avplaySubtitleText }}
      </div>

      <div v-if="showSpinner" class="center-indicator">
        <Loader2 :size="44" class="spin" />
        <p v-if="loading" class="message">Preparing stream...</p>
      </div>

      <p v-else-if="activeError" class="message error">
        {{ activeError }}
      </p>

      <div v-else-if="!isPlaying && info" class="center-play" aria-hidden="true">
        <Play :size="36" fill="currentColor" />
      </div>
    </div>

    <header
      :class="['bar top', { visible: showControls }]"
      @mouseenter="hoveringControls = true"
      @mouseleave="hoveringControls = false"
    >
      <Button
        variant="ghost"
        class="btn"
        aria-label="Back"
        @click="emit('close')"
      >
        <ArrowLeft :size="22" />
      </Button>
      <h1 class="title">{{ title }}</h1>
    </header>

    <div
      v-if="isReady"
      :class="['bar bottom', { visible: showControls }]"
      @mouseenter="hoveringControls = true"
      @mouseleave="hoveringControls = false"
    >
      <PlayerSeekBar />

      <div class="controls-row">
        <div class="controls-group">
          <Button
            variant="ghost"
            class="btn"
            :aria-label="isPlaying ? 'Pause' : 'Play'"
            @click="togglePlay"
          >
            <Pause v-if="isPlaying" :size="20" fill="currentColor" />
            <Play v-else :size="20" fill="currentColor" />
          </Button>

          <Button
            variant="ghost"
            class="btn"
            aria-label="Rewind 10 seconds"
            title="Back 10s"
            @click="skip(-10)"
          >
            <RotateCcw :size="19" />
          </Button>

          <Button
            variant="ghost"
            class="btn"
            aria-label="Forward 10 seconds"
            title="Forward 10s"
            @click="skip(10)"
          >
            <RotateCw :size="19" />
          </Button>

          <div class="volume-control">
            <Button
              variant="ghost"
              class="btn"
              :aria-label="isMuted ? 'Unmute' : 'Mute'"
              @click="toggleMute"
            >
              <VolumeX v-if="isMuted || volume === 0" :size="20" />
              <Volume1 v-else-if="volume < 0.5" :size="20" />
              <Volume2 v-else :size="20" />
            </Button>
            <input
              class="slider"
              type="range"
              min="0"
              max="1"
              step="0.02"
              aria-label="Volume"
              :value="effectiveVolume"
              :style="{ '--vol': `${effectiveVolume * 100}%` }"
              @input="onVolumeInput"
            />
          </div>

          <span class="time-readout">
            <span>{{ formatTime(currentTime) }}</span>
            <span class="sep">/</span>
            <span class="total">{{ formatTime(effectiveDuration) }}</span>
          </span>
        </div>

        <PlayerMenus />
      </div>
    </div>
  </section>
</template>

<style scoped>
.player-page {
  position: relative;
  width: 100%;
  height: 100vh;
  height: 100dvh;
  background: #000000;
  overflow: hidden;
  user-select: none;

  &.hide-cursor {
    cursor: none;
  }

  &.mpv-overlay,
  &.avplay-overlay {
    background: transparent;
  }

  &.mpv-dock {
    display: flex;
    flex-direction: column;
    justify-content: flex-end;
    background: var(--bg-sidebar);

    .stage {
      display: none;
    }

    .bar {
      position: static;
      opacity: 1;
      pointer-events: auto;
      transition: none;
      background: var(--bg-sidebar);
    }

    .bar.top {
      padding: 0.3rem 0.9rem 0;
      gap: 0.45rem;
      min-height: 30px;

      .btn {
        width: 28px;
        height: 28px;
      }

      .title {
        font-size: 0.85rem;
        text-shadow: none;
        color: var(--text-primary);
      }
    }

    .bar.bottom {
      padding: 0.1rem 0.9rem 0.4rem;
      gap: 0.15rem;
    }
  }

  .stage {
    position: relative;
    width: 100%;
    height: 100%;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .video {
    width: 100%;
    height: 100%;
    max-height: 100vh;
    max-height: 100dvh;
    background: #000000;
    object-fit: contain;
    outline: none;

    &::cue {
      color: #ffffff;
      background: rgba(12, 12, 16, 0.72);
      font-size: 1.05em;
      font-weight: 500;
      text-shadow: 0 2px 6px rgba(0, 0, 0, 0.9);
    }
  }

  .center-indicator {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.75rem;
    color: rgba(255, 255, 255, 0.9);
    pointer-events: none;
  }

  .center-play {
    position: absolute;
    width: 72px;
    height: 72px;
    border-radius: 999px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding-left: 4px;
    color: #ffffff;
    background: rgba(16, 16, 20, 0.55);
    backdrop-filter: blur(10px);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.45);
    pointer-events: none;
  }

  .spin {
    animation: player-spin 0.85s linear infinite;
  }

  .message {
    margin: 0;
    padding: 0 1.5rem;
    font-size: 0.95rem;
    color: rgba(255, 255, 255, 0.8);

    &.error {
      position: relative;
      z-index: 2;
      color: var(--status-danger);
    }
  }

  .bar {
    position: absolute;
    left: 0;
    right: 0;
    z-index: 3;
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.22s ease;

    &.visible {
      opacity: 1;
      pointer-events: auto;
    }

    &.top {
      top: 0;
      padding: 1rem 1.25rem 2.25rem;
      display: flex;
      align-items: center;
      gap: 0.75rem;
      background: linear-gradient(to bottom, rgba(0, 0, 0, 0.78), rgba(0, 0, 0, 0.25) 65%, transparent);
    }

    &.bottom {
      bottom: 0;
      padding: 2.25rem 1.25rem 1rem;
      display: flex;
      flex-direction: column;
      gap: 0.5rem;
      background: linear-gradient(to top, rgba(0, 0, 0, 0.86), rgba(0, 0, 0, 0.35) 65%, transparent);
    }
  }

  .title {
    margin: 0;
    font-size: 1.05rem;
    font-weight: 600;
    color: #f5f6fa;
    text-shadow: 0 1px 6px rgba(0, 0, 0, 0.6);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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

  .controls-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.75rem;
  }

  .controls-group {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }

  .volume-control {
    display: flex;
    align-items: center;
    gap: 0.15rem;

    &:hover .slider {
      width: 78px;
      opacity: 1;
      margin: 0 0.4rem 0 0.15rem;
    }

    .slider {
      -webkit-appearance: none;
      appearance: none;
      width: 0;
      opacity: 0;
      height: 4px;
      margin: 0;
      border-radius: 999px;
      background: linear-gradient(
        to right,
        #ffffff 0%,
        #ffffff var(--vol),
        rgba(255, 255, 255, 0.28) var(--vol),
        rgba(255, 255, 255, 0.28) 100%
      );
      cursor: pointer;
      transition:
        width 0.18s ease,
        opacity 0.18s ease,
        margin 0.18s ease;

      &:focus-visible {
        width: 78px;
        opacity: 1;
        margin: 0 0.4rem 0 0.15rem;
      }

      &::-webkit-slider-thumb {
        -webkit-appearance: none;
        appearance: none;
        width: 12px;
        height: 12px;
        border-radius: 999px;
        background: #ffffff;
        border: none;
      }

      &::-moz-range-thumb {
        width: 12px;
        height: 12px;
        border-radius: 999px;
        background: #ffffff;
        border: none;
      }
    }
  }

  .time-readout {
    margin-left: 0.4rem;
    font-size: 0.8125rem;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
    color: rgba(255, 255, 255, 0.92);
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;

    .sep,
    .total {
      color: rgba(255, 255, 255, 0.6);
    }
  }
}

@keyframes player-spin {
  to {
    transform: rotate(360deg);
  }
}

.player-page .stage :deep(.JASSUB) {
  position: absolute;
  inset: 0;
  z-index: 1;
  pointer-events: none;
}

.avplay-subtitle {
  position: absolute;
  left: 6%;
  right: 6%;
  bottom: 12%;
  z-index: 2;
  text-align: center;
  color: #ffffff;
  font-size: 1.9rem;
  font-weight: 600;
  line-height: 1.3;
  text-shadow: 0 2px 6px rgba(0, 0, 0, 0.92), 0 0 2px rgba(0, 0, 0, 1);
  pointer-events: none;
  white-space: pre-line;
}
</style>

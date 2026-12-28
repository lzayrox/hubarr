<script setup lang="ts">
import { Check, ChevronLeft, ChevronRight, ExternalLink, Play, Star, X } from '@lucide/vue'
import { Badge, Button, Skeleton } from '../../ui'
import MediaButton from './MediaButton.vue'
import { useMediaDetailModal, type MediaDetailModalProps } from './MediaDetailModal.controller'

const props = defineProps<MediaDetailModalProps>()

const emit = defineEmits<{
  close: []
  request: []
  play: []
  search: []
}>()

const {
  activeDetails,
  availability,
  requestStatus,
  queue,
  quality,
  resolvedArrId,
  title,
  mediaType,
  year,
  overview,
  posterUrl,
  backdropUrl,
  ratingPercent,
  durationLabel,
  etaLabel,
  tmdbUrl,
  imdbUrl,
  isSeries,
  seasons,
  selectedSeason,
  episodes,
  loadingEpisodes,
  seasonsBarEl,
  episodesListEl,
  canScrollSeasonsLeft,
  canScrollSeasonsRight,
  canScrollEpisodesDown,
  updateSeasonsScroll,
  updateEpisodesScroll,
  onSeasonsWheel,
  scrollSeasons,
  formatEpisodeDuration,
  episodeProgress,
  handleSelectSeason,
  handlePlayEpisode,
} = useMediaDetailModal(props, () => emit('close'))
</script>

<template>
  <Teleport to="body">
    <Transition name="modal-fade">
      <div
        v-if="item"
        class="modal-backdrop"
        role="dialog"
        aria-modal="true"
        :aria-label="title"
        @click.self="emit('close')"
      >
        <div :class="['modal-shell', { 'has-side-tab': isSeries }]">
          <div class="panel">
          <div class="hero">
            <img
              v-if="backdropUrl"
              :src="backdropUrl"
              :alt="title"
              class="img"
            />
            <div class="scrim" />

            <Button
              variant="icon"
              class="close"
              aria-label="Close modal"
              @click="emit('close')"
            >
              <X :size="20" />
            </Button>

            <div class="content">
              <div class="poster">
                <img v-if="posterUrl" :src="posterUrl" :alt="title" />
              </div>

              <div class="meta">
                <div class="badges">
                  <Badge :variant="mediaType">
                    {{ mediaType === 'series' ? 'Series' : 'Movie' }}
                  </Badge>
                  <Badge v-if="quality" variant="ok">{{ quality }}</Badge>
                </div>

                <h2 class="title">{{ title }}</h2>

                <div class="line">
                  <span v-if="year">{{ year }}</span>
                  <span v-if="durationLabel">{{ durationLabel }}</span>
                  <span v-if="ratingPercent != null" class="rating">
                    <Star :size="14" fill="currentColor" />
                    {{ ratingPercent }}%
                  </span>
                </div>

                <div class="actions">
                  <MediaButton
                    variant="button"
                    :availability="availability"
                    :request-status="requestStatus"
                    :arr-id="resolvedArrId"
                    :release-year="year"
                    :progress-percent="queue?.progress_percent"
                    :requesting="requesting"
                    :searching="searching"
                    @play="emit('play')"
                    @request="emit('request')"
                    @search="emit('search')"
                  />
                </div>
              </div>
            </div>
          </div>

          <div class="body">
            <div v-if="availability === 'downloading' && queue" class="queue">
              <div class="header">
                <span>Downloading</span>
                <span>
                  {{ Math.round(queue.progress_percent) }}%
                  <template v-if="etaLabel"> · {{ etaLabel }}</template>
                </span>
              </div>
              <div class="track">
                <div
                  class="fill"
                  :style="{ width: `${Math.max(0, Math.min(100, queue.progress_percent))}%` }"
                />
              </div>
            </div>

            <p v-if="overview" class="overview">{{ overview }}</p>
            <p v-else class="overview muted">No synopsis available.</p>

            <div v-if="loading && !activeDetails" class="loading-hint">
              Loading details...
            </div>

            <div v-if="activeDetails?.genres.length" class="genres">
              <Badge
                v-for="genre in activeDetails.genres"
                :key="genre"
                variant="neutral"
              >
                {{ genre }}
              </Badge>
            </div>

            <div v-if="tmdbUrl || imdbUrl" class="external-links">
              <a
                v-if="tmdbUrl"
                :href="tmdbUrl"
                target="_blank"
                rel="noopener"
                class="link"
              >
                <span>TMDB</span>
                <ExternalLink :size="13" />
              </a>
              <a
                v-if="imdbUrl"
                :href="imdbUrl"
                target="_blank"
                rel="noopener"
                class="link"
              >
                <span>IMDb</span>
                <ExternalLink :size="13" />
              </a>
            </div>
          </div>
          </div>

          <aside v-if="isSeries" class="episodes-tab" aria-label="Seasons and episodes">
            <div class="seasons-wrap">
              <button
                v-if="canScrollSeasonsLeft"
                type="button"
                class="seasons-nav left"
                aria-label="Scroll seasons left"
                @click="scrollSeasons(-1)"
              >
                <ChevronLeft :size="14" />
              </button>

              <div
                ref="seasonsBarEl"
                class="seasons-bar"
                @scroll="updateSeasonsScroll"
                @wheel="onSeasonsWheel"
              >
                <template v-if="loadingEpisodes && !seasons.length">
                  <Skeleton v-for="idx in 3" :key="`s-skel-${idx}`" width="52px" height="28px" radius="8px" />
                </template>
                <button
                  v-for="season in seasons"
                  :key="season.season_number"
                  type="button"
                  :class="['season-btn', { active: selectedSeason === season.season_number }]"
                  :title="season.name"
                  @click="handleSelectSeason(season.season_number)"
                >
                  {{ season.season_number === 0 ? 'SP' : `S${season.season_number}` }}
                </button>
              </div>

              <button
                v-if="canScrollSeasonsRight"
                type="button"
                class="seasons-nav right"
                aria-label="Scroll seasons right"
                @click="scrollSeasons(1)"
              >
                <ChevronRight :size="14" />
              </button>
            </div>

            <div class="episodes-list-wrap">
              <div
                ref="episodesListEl"
                class="episodes-list"
                @scroll="updateEpisodesScroll"
              >
                <template v-if="loadingEpisodes && !episodes.length">
                  <Skeleton v-for="idx in 6" :key="`e-skel-${idx}`" height="46px" radius="8px" />
                </template>
                <p v-else-if="!episodes.length" class="episodes-empty">
                  No episode list available.
                </p>
                <button
                  v-for="ep in episodes"
                  v-else
                  :key="ep.id"
                  type="button"
                  :class="['episode-row', { playable: ep.playable }]"
                  :disabled="!ep.playable"
                  @click="handlePlayEpisode(ep)"
                >
                  <span class="ep-num">{{ String(ep.episode_number).padStart(2, '0') }}</span>
                  <span class="ep-copy">
                    <span class="ep-title">{{ ep.name }}</span>
                    <span v-if="formatEpisodeDuration(ep.duration_seconds)" class="ep-meta">
                      {{ formatEpisodeDuration(ep.duration_seconds) }}
                    </span>
                    <span v-if="episodeProgress(ep) > 0" class="ep-progress">
                      <span class="ep-progress-fill" :style="{ width: `${episodeProgress(ep)}%` }" />
                    </span>
                  </span>
                  <Check v-if="ep.played" :size="14" class="ep-icon played" />
                  <Play v-else-if="ep.playable" :size="13" fill="currentColor" class="ep-icon play" />
                </button>
              </div>
              <div v-if="canScrollEpisodesDown" class="episodes-fade" aria-hidden="true" />
            </div>
          </aside>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.modal-backdrop {
  position: fixed;
  inset: 0;
  z-index: 100;
  padding: 2rem 1rem;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgba(0, 0, 0, 0.72);
  backdrop-filter: blur(8px);

  .modal-shell {
    position: relative;
    width: min(860px, 100%);
    max-height: 90vh;
    display: flex;
    flex-direction: column;

    &.has-side-tab {
      width: min(820px, calc(100% - 300px));
      margin-right: 300px;
    }
  }

  .panel {
    position: relative;
    z-index: 2;
    width: 100%;
    max-height: 90vh;
    overflow-y: auto;
    border-radius: 16px;
    background: var(--bg-sidebar);
    color: var(--text-primary);
    box-shadow: 0 28px 64px rgba(0, 0, 0, 0.55), 0 8px 24px rgba(0, 0, 0, 0.35);
  }

  .episodes-tab {
    --episodes-bg: var(--bg-sidebar);

    @supports (color: color-mix(in srgb, red, blue)) {
      --episodes-bg: color-mix(in srgb, var(--bg-sidebar) 88%, var(--bg-surface));
    }
    position: absolute;
    top: 16px;
    bottom: 16px;
    left: 100%;
    width: 300px;
    z-index: 1;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    border-radius: 0 14px 14px 0;
    background: var(--episodes-bg);
    color: var(--text-primary);
    box-shadow: 18px 20px 44px rgba(0, 0, 0, 0.45), 4px 4px 14px rgba(0, 0, 0, 0.25);

    .seasons-wrap {
      position: relative;
      flex-shrink: 0;
      border-bottom: 1px solid var(--border-subtle);

      .seasons-nav {
        position: absolute;
        top: 0;
        bottom: 0;
        z-index: 2;
        width: 44px;
        border: none;
        padding: 0;
        display: flex;
        align-items: center;
        color: var(--text-secondary);
        cursor: pointer;
        transition: color 0.14s ease, background 0.14s ease;

        &:hover {
          color: var(--text-primary);
        }

        &.left {
          left: 0;
          justify-content: flex-start;
          padding-left: 0.45rem;
          background: linear-gradient(
            to right,
            var(--episodes-bg) 22%,
            rgba(25, 25, 27, 0.65) 60%,
            transparent 100%
          );

          @supports (color: color-mix(in srgb, red, blue)) {
            background: linear-gradient(
              to right,
              var(--episodes-bg) 22%,
              color-mix(in srgb, var(--episodes-bg) 65%, transparent) 60%,
              transparent 100%
            );
          }

          &:hover {
            background: linear-gradient(
              to right,
              var(--episodes-bg) 35%,
              rgba(25, 25, 27, 0.78) 68%,
              transparent 100%
            );

            @supports (color: color-mix(in srgb, red, blue)) {
              background: linear-gradient(
                to right,
                var(--episodes-bg) 35%,
                color-mix(in srgb, var(--episodes-bg) 78%, transparent) 68%,
                transparent 100%
              );
            }
          }
        }

        &.right {
          right: 0;
          justify-content: flex-end;
          padding-right: 0.45rem;
          background: linear-gradient(
            to left,
            var(--episodes-bg) 22%,
            rgba(25, 25, 27, 0.65) 60%,
            transparent 100%
          );

          @supports (color: color-mix(in srgb, red, blue)) {
            background: linear-gradient(
              to left,
              var(--episodes-bg) 22%,
              color-mix(in srgb, var(--episodes-bg) 65%, transparent) 60%,
              transparent 100%
            );
          }

          &:hover {
            background: linear-gradient(
              to left,
              var(--episodes-bg) 35%,
              rgba(25, 25, 27, 0.78) 68%,
              transparent 100%
            );

            @supports (color: color-mix(in srgb, red, blue)) {
              background: linear-gradient(
                to left,
                var(--episodes-bg) 35%,
                color-mix(in srgb, var(--episodes-bg) 78%, transparent) 68%,
                transparent 100%
              );
            }
          }
        }
      }
    }

    .seasons-bar {
      padding: 0.75rem 0.75rem 0.65rem;
      display: flex;
      align-items: center;
      gap: 0.4rem;
      overflow-x: auto;
      scrollbar-width: none;

      &::-webkit-scrollbar {
        display: none;
      }

      .season-btn {
        flex-shrink: 0;
        padding: 0.32rem 0.68rem;
        border: none;
        border-radius: 8px;
        background: var(--bg-surface);
        color: var(--text-secondary);
        font: inherit;
        font-size: 0.78rem;
        font-weight: 600;
        cursor: pointer;
        transition: background 0.14s ease, color 0.14s ease;

        &:hover {
          background: var(--bg-hover);
          color: var(--text-primary);
        }

        &.active {
          background: var(--accent-9);
          color: var(--accent-contrast);
        }
      }
    }

    .episodes-list-wrap {
      position: relative;
      flex: 1;
      min-height: 0;
      display: flex;
      flex-direction: column;

      .episodes-fade {
        position: absolute;
        inset: auto 0 0 0;
        height: 40px;
        pointer-events: none;
        background: linear-gradient(to top, var(--episodes-bg) 10%, transparent);
      }
    }

    .episodes-list {
      flex: 1;
      min-height: 0;
      overflow-y: auto;
      padding: 0.55rem;
      display: flex;
      flex-direction: column;
      gap: 0.25rem;
      scrollbar-width: thin;
      scrollbar-color: color-mix(in srgb, var(--gray-7) 45%, transparent) transparent;

      .episodes-empty {
        margin: 0;
        padding: 1rem 0.5rem;
        font-size: 0.8rem;
        color: var(--text-muted);
        text-align: center;
      }

      .episode-row {
        width: 100%;
        padding: 0.55rem 0.65rem;
        border: none;
        border-radius: 8px;
        background: transparent;
        color: var(--text-primary);
        font: inherit;
        text-align: left;
        display: flex;
        align-items: center;
        gap: 0.65rem;
        cursor: default;
        transition: background 0.14s ease;

        &.playable {
          cursor: pointer;

          &:hover {
            background: var(--bg-hover);

            .ep-icon.play {
              opacity: 1;
              color: var(--accent-9);
            }
          }
        }

        &:disabled {
          opacity: 0.82;
        }

        .ep-num {
          flex-shrink: 0;
          width: 24px;
          font-size: 0.76rem;
          font-weight: 700;
          font-variant-numeric: tabular-nums;
          color: var(--text-muted);
        }

        .ep-copy {
          flex: 1;
          min-width: 0;
          display: flex;
          flex-direction: column;
          gap: 0.18rem;
        }

        .ep-title {
          font-size: 0.82rem;
          font-weight: 500;
          line-height: 1.25;
          overflow: hidden;
          text-overflow: ellipsis;
          white-space: nowrap;
        }

        .ep-meta {
          font-size: 0.72rem;
          color: var(--text-muted);
        }

        .ep-progress {
          height: 2px;
          border-radius: 999px;
          background: var(--bg-sunken);
          overflow: hidden;
          margin-top: 0.15rem;

          .ep-progress-fill {
            display: block;
            height: 100%;
            background: var(--accent-9);
          }
        }

        .ep-icon {
          flex-shrink: 0;

          &.played {
            color: var(--status-ok);
          }

          &.play {
            opacity: 0;
            color: var(--text-secondary);
            transition: opacity 0.14s ease, color 0.14s ease;
          }
        }
      }
    }
  }

  .hero {
    position: relative;
    min-height: 320px;
    display: flex;
    align-items: flex-end;
    overflow: hidden;
    background: var(--bg-sunken);

    .img {
      position: absolute;
      inset: 0;
      width: 100%;
      height: 100%;
      object-fit: cover;
      object-position: center 25%;
    }

    .scrim {
      position: absolute;
      inset: 0;
      background: linear-gradient(
        to top,
        var(--bg-sidebar) 2%,
        rgba(25, 25, 27, 0.76) 42%,
        rgba(25, 25, 27, 0.25) 100%
      );

      @supports (color: color-mix(in srgb, red, blue)) {
        background: linear-gradient(
          to top,
          var(--bg-sidebar) 2%,
          color-mix(in srgb, var(--bg-sidebar) 76%, transparent) 42%,
          color-mix(in srgb, var(--bg-sidebar) 25%, transparent) 100%
        );
      }
    }

    .close {
      position: absolute;
      top: 1rem;
      right: 1rem;
      z-index: 3;
      border-radius: 999px;
      background: rgba(0, 0, 0, 0.5);
      color: #ffffff;
      backdrop-filter: blur(6px);

      &:hover:not(:disabled) {
        background: rgba(0, 0, 0, 0.72);
        color: #ffffff;
      }
    }

    .content {
      position: relative;
      z-index: 2;
      width: 100%;
      padding: 2rem 2rem 1.25rem;
      display: flex;
      align-items: flex-end;
      gap: 1.5rem;
    }

    .poster {
      flex: 0 0 132px;
      height: 198px;
      aspect-ratio: 2 / 3;
      border-radius: 10px;
      overflow: hidden;
      background: var(--bg-surface);
      box-shadow: var(--shadow-floating);

      img {
        width: 100%;
        height: 100%;
        object-fit: cover;
        display: block;
      }
    }

    .meta {
      display: flex;
      flex-direction: column;
      gap: 0.6rem;
      min-width: 0;
    }

    .badges {
      display: flex;
      flex-wrap: wrap;
      gap: 0.45rem;
    }

    .title {
      margin: 0;
      font-size: clamp(1.4rem, 2.8vw, 2rem);
      font-weight: 700;
      line-height: 1.15;
      letter-spacing: -0.02em;
      color: var(--text-primary);
    }

    .line {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 0.9rem;
      font-size: 0.875rem;
      color: var(--text-secondary);
    }

    .rating {
      display: inline-flex;
      align-items: center;
      gap: 0.25rem;
      color: var(--status-warn);
      font-weight: 600;
    }

    .actions {
      margin-top: 0.25rem;
      display: flex;
      align-items: center;
      gap: 0.6rem;
    }
  }

  .body {
    padding: 0.75rem 2rem 2rem;
    display: flex;
    flex-direction: column;
    gap: 1.2rem;

    .queue {
      padding: 0.85rem 1rem;
      border-radius: 10px;
      background: var(--bg-surface);
      display: flex;
      flex-direction: column;
      gap: 0.5rem;

      .header {
        display: flex;
        justify-content: space-between;
        font-size: 0.82rem;
        font-weight: 500;
        color: var(--text-secondary);
      }

      .track {
        height: 6px;
        border-radius: 999px;
        overflow: hidden;
        background: var(--bg-sunken);
      }

      .fill {
        height: 100%;
        background: var(--status-info);
        transition: width 0.25s ease;
      }
    }

    .overview {
      margin: 0;
      font-size: 0.95rem;
      line-height: 1.65;
      color: var(--text-secondary);

      &.muted {
        font-size: 0.85rem;
        color: var(--text-muted);
      }
    }

    .loading-hint {
      font-size: 0.85rem;
      color: var(--text-muted);
    }

    .genres {
      display: flex;
      flex-wrap: wrap;
      gap: 0.45rem;
    }

    .external-links {
      display: flex;
      flex-wrap: wrap;
      gap: 0.75rem;
      padding-top: 0.25rem;

      .link {
        display: inline-flex;
        align-items: center;
        gap: 0.3rem;
        font-size: 0.82rem;
        font-weight: 500;
        color: var(--text-secondary);
        text-decoration: none;
        transition: color 0.15s ease;

        &:hover {
          color: var(--accent-11);
        }
      }
    }
  }

  @media (max-width: 1120px) {
    .modal-shell.has-side-tab {
      width: min(860px, 100%);
      margin-right: 0;
    }

    .episodes-tab {
      position: static;
      width: auto;
      max-height: 280px;
      margin: 0 16px;
      border-radius: 0 0 14px 14px;
    }
  }

  @media (max-width: 600px) {
    .hero {
      .content {
        flex-direction: column;
        align-items: flex-start;
        padding: 1.5rem 1.25rem 1rem;
      }

      .poster {
        width: 100px;
        flex: none;
      }
    }

    .body {
      padding: 0.75rem 1.25rem 1.5rem;
    }
  }
}

.modal-fade-enter-active,
.modal-fade-leave-active {
  transition: opacity 0.2s ease;

  .panel {
    transition: transform 0.24s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.2s ease;
  }
}

.modal-fade-enter-from,
.modal-fade-leave-to {
  opacity: 0;

  .panel {
    opacity: 0;
    transform: scale(0.96) translateY(10px);
  }
}
</style>

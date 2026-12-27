<script setup lang="ts">
import { AlertTriangle, CircleCheck, Info, X } from '@lucide/vue'
import { appState, type ToastTone } from '../state'

function iconFor(tone: ToastTone) {
  if (tone === 'ok') return CircleCheck
  if (tone === 'warn' || tone === 'error') return AlertTriangle
  return Info
}
</script>

<template>
  <Teleport to="body">
    <div class="toast-stack" role="status" aria-live="polite">
      <TransitionGroup name="toast-slide">
        <div
          v-for="toast in appState.notifications.items"
          :key="toast.id"
          :class="['tab', `tone-${toast.tone}`]"
        >
          <span class="accent" aria-hidden="true" />
          <component :is="iconFor(toast.tone)" :size="18" class="icon" />
          <span class="message">{{ toast.message }}</span>
          <button
            type="button"
            class="close"
            aria-label="Dismiss notification"
            @click="appState.notifications.dismiss(toast.id)"
          >
            <X :size="15" />
          </button>
          <span
            v-if="toast.durationMs > 0"
            class="progress"
            :style="{ animationDuration: `${toast.durationMs}ms` }"
          />
        </div>
      </TransitionGroup>
    </div>
  </Teleport>
</template>

<style scoped>
.toast-stack {
  position: fixed;
  top: 72px;
  right: 0;
  z-index: 120;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 0.65rem;
  pointer-events: none;

  .tab {
    position: relative;
    overflow: hidden;
    pointer-events: auto;
    min-width: 260px;
    max-width: min(390px, calc(100vw - 1rem));
    padding: 0.8rem 0.9rem 0.85rem 1.05rem;
    border-radius: 10px 0 0 10px;
    display: flex;
    align-items: center;
    gap: 0.65rem;
    background: var(--bg-sidebar);
    color: var(--text-primary);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.32), 0 2px 6px rgba(0, 0, 0, 0.16);

    &.tone-ok {
      --toast-color: var(--status-ok);
    }

    &.tone-info {
      --toast-color: var(--status-info);
    }

    &.tone-warn {
      --toast-color: var(--status-warn);
    }

    &.tone-error {
      --toast-color: var(--status-danger);
    }

    .accent {
      position: absolute;
      inset: 0 auto 0 0;
      width: 4px;
      background: var(--toast-color);
    }

    .icon {
      flex-shrink: 0;
      color: var(--toast-color);
    }

    .message {
      flex: 1;
      min-width: 0;
      font-size: 0.84rem;
      font-weight: 500;
      line-height: 1.35;
    }

    .close {
      flex-shrink: 0;
      border: none;
      background: transparent;
      color: var(--text-muted);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      padding: 4px;
      border-radius: 6px;
      cursor: pointer;
      transition: color 0.14s ease, background 0.14s ease;

      &:hover {
        color: var(--text-primary);
        background: var(--bg-hover);
      }
    }

    .progress {
      position: absolute;
      left: 4px;
      right: 0;
      bottom: 0;
      height: 2px;
      background: var(--toast-color);
      opacity: 0.55;
      transform-origin: left center;
      animation: toast-countdown linear forwards;
    }
  }
}

@keyframes toast-countdown {
  from {
    transform: scaleX(1);
  }
  to {
    transform: scaleX(0);
  }
}

.toast-slide-enter-active,
.toast-slide-leave-active {
  transition: transform 0.28s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.22s ease;
}

.toast-slide-enter-from,
.toast-slide-leave-to {
  transform: translateX(110%);
  opacity: 0;
}
</style>

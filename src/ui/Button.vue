<script setup lang="ts">
export type ButtonVariant = 'primary' | 'secondary' | 'icon' | 'ghost'

withDefaults(
  defineProps<{
    variant?: ButtonVariant
    type?: 'button' | 'submit' | 'reset'
    disabled?: boolean
  }>(),
  {
    variant: 'primary',
    type: 'button',
    disabled: false,
  },
)
</script>

<template>
  <button :type="type" :disabled="disabled" :class="['btn', variant]">
    <slot />
  </button>
</template>

<style scoped>
.btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  gap: 0.4rem;
  border: none;
  border-radius: 6px;
  padding: 0.45rem 0.9rem;
  font: inherit;
  font-size: 0.8125rem;
  font-weight: 500;
  cursor: pointer;
  transition:
    background 0.15s ease,
    color 0.15s ease,
    box-shadow 0.15s ease,
    transform 0.12s ease;

  &:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  &:hover:active:not(:disabled) {
    transform: translateY(1px);
    box-shadow: 0 0 0 transparent, 0 0 0 transparent, var(--shadow-inset);
  }

  &:focus:not(:focus-visible) {
    outline: none;
  }

  &:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  &.primary {
    background: var(--accent-9);
    color: var(--accent-contrast);
    box-shadow:
      var(--shadow-floating-sm),
      inset 0 0 0 transparent,
      inset 0 0 0 transparent;

    &:hover:not(:disabled) {
      background: var(--accent-10);
      color: var(--accent-contrast);
      box-shadow:
        var(--shadow-floating-sm-hover),
        0 0 0 transparent,
        inset 0 0 0 transparent,
        inset 0 0 0 transparent;
    }

    &:disabled {
      box-shadow: none;
    }
  }

  &.secondary {
    background: var(--gray-1);
    color: var(--text-secondary);
    box-shadow:
      var(--shadow-floating),
      inset 0 0 0 transparent,
      inset 0 0 0 transparent;
  }

  &.icon {
    width: 34px;
    height: 34px;
    padding: 0;
    background: transparent;
    color: var(--text-secondary);

    &:hover:not(:disabled) {
      background: var(--bg-hover);
      color: var(--text-primary);
    }

    &:hover:active:not(:disabled) {
      transform: translateY(0) scale(0.96);
      box-shadow: none;
    }
  }

  &.ghost {
    width: 34px;
    height: 34px;
    padding: 0;
    background: transparent;
    color: var(--text-secondary);

    &:hover:not(:disabled) {
      background: transparent;
      color: var(--accent-9);
    }

    &:hover:active:not(:disabled) {
      transform: translateY(0) scale(0.94);
      box-shadow: none;
    }
  }
}
</style>

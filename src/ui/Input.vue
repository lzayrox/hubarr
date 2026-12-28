<script setup lang="ts">
import { ref } from 'vue'

withDefaults(
  defineProps<{
    modelValue: string
    placeholder?: string
    type?: 'text' | 'search' | 'password' | 'url' | 'email'
    inputmode?: 'text' | 'search' | 'url' | 'email' | 'numeric' | 'decimal' | 'tel' | 'none'
    autocapitalize?: 'none' | 'off' | 'sentences' | 'words' | 'characters' | 'on'
    autocorrect?: 'on' | 'off'
    spellcheck?: boolean
    ariaLabel?: string
    autocomplete?: string
    disabled?: boolean
    autofocus?: boolean
  }>(),
  {
    placeholder: '',
    type: 'text',
    inputmode: undefined,
    autocapitalize: undefined,
    autocorrect: undefined,
    spellcheck: undefined,
    ariaLabel: undefined,
    autocomplete: undefined,
    disabled: false,
    autofocus: false,
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string]
  keydown: [event: KeyboardEvent]
  blur: [event: FocusEvent]
}>()

const inputRef = ref<HTMLInputElement | null>(null)

function focus() {
  inputRef.value?.focus()
}

function onInput(event: Event) {
  emit('update:modelValue', (event.target as HTMLInputElement).value)
}

defineExpose({ focus })
</script>

<template>
  <div class="input-wrap">
    <slot name="leading" />
    <input
      ref="inputRef"
      class="field"
      :type="type"
      :inputmode="inputmode"
      :autocapitalize="autocapitalize"
      :autocorrect="autocorrect"
      :spellcheck="spellcheck"
      :value="modelValue"
      :placeholder="placeholder"
      :aria-label="ariaLabel ?? placeholder"
      :autocomplete="autocomplete"
      :disabled="disabled"
      :autofocus="autofocus"
      @input="onInput"
      @keydown="emit('keydown', $event)"
      @blur="emit('blur', $event)"
    />
    <slot name="trailing" />
  </div>
</template>

<style scoped>
.input-wrap {
  display: inline-flex;
  align-items: center;
  gap: 0.45rem;
  height: 36px;
  padding: 0 0.7rem;
  border-radius: 999px;
  background: var(--bg-surface);
  color: var(--text-primary);
  border: none;
  box-shadow: var(--shadow-inset);
  transition:
    background 0.16s ease,
    box-shadow 0.16s ease;

  &:focus-within {
    box-shadow: var(--shadow-inset), 0 0 0 2px var(--accent-8);
  }

  .field {
    flex: 1;
    min-width: 0;
    width: 100%;
    border: none;
    outline: none;
    background: transparent;
    color: inherit;
    font: inherit;
    font-size: 0.84rem;

    &::placeholder {
      color: var(--text-muted);
    }

    &::-webkit-search-cancel-button {
      display: none;
    }
  }
}
</style>

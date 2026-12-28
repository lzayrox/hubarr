<script setup lang="ts">
import { ArrowRight, Eye, EyeOff, KeyRound, Server } from '@lucide/vue'
import { computed, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { formatApiError, getApiBaseUrl, setApiBaseUrl } from '../api'
import { platform } from '../providers/platform'
import { appState } from '../state'
import { Button, Input } from '../ui'

const route = useRoute()
const router = useRouter()

const hasSavedServer = computed(() => Boolean(getApiBaseUrl()))
const isServerStep = computed(() => {
  if (!platform.capabilities.supportsServerSettings) return false
  return route.query.step === 'server' || !hasSavedServer.value
})

const serverUrl = ref(getApiBaseUrl())
const checkingServer = ref(false)
const serverError = ref<string | null>(null)

const baseUrl = ref(appState.auth.defaultJellyfinUrl)
const apiKey = ref('')
const showKey = ref(false)

watch(
  () => appState.auth.defaultJellyfinUrl,
  (next) => {
    if (next && !baseUrl.value) baseUrl.value = next
  },
)

const isSubmitting = computed(() => (isServerStep.value ? checkingServer.value : appState.auth.loading))
const activeError = computed(() => (isServerStep.value ? serverError.value : appState.auth.error))

function isLocalOrIpHost(value: string): boolean {
  const host = value.split('/')[0]?.split(':')[0]?.toLowerCase() ?? ''
  if (host === 'localhost' || host.endsWith('.local')) return true
  return /^\d{1,3}(\.\d{1,3}){3}$/.test(host)
}

function normalizeServerUrl(raw: string): string {
  const trimmed = raw.trim().replace(/\/+$/, '')
  if (!trimmed) return ''
  if (/^https?:\/\//i.test(trimmed)) return trimmed
  const scheme = isLocalOrIpHost(trimmed) ? 'http' : 'https'
  return `${scheme}://${trimmed}`
}

async function handleServerSubmit() {
  const normalized = normalizeServerUrl(serverUrl.value)
  if (!normalized || checkingServer.value) return
  serverUrl.value = normalized

  checkingServer.value = true
  serverError.value = null
  const controller = new AbortController()
  const timeoutId = window.setTimeout(() => controller.abort(), 8000)
  try {
    const response = await fetch(`${normalized}/health`, {
      method: 'GET',
      signal: controller.signal,
    })
    if (!response.ok) {
      throw new Error(`Server responded with HTTP ${response.status}`)
    }
    setApiBaseUrl(normalized)
    appState.auth.clearLocalSession()
    await appState.auth.checkSession(true)
    if (appState.auth.setupRequired) {
      baseUrl.value = appState.auth.defaultJellyfinUrl
      await router.replace({ name: 'setup' })
      return
    }
    await router.replace({ name: 'login' })
  } catch (err) {
    serverError.value = `Could not reach server: ${formatApiError(err)}`
  } finally {
    window.clearTimeout(timeoutId)
    checkingServer.value = false
  }
}

async function handleJellyfinSubmit() {
  const url = baseUrl.value.trim()
  const key = apiKey.value.trim()
  if (!url || !key || appState.auth.loading) return

  const result = await appState.auth.completeSetup(url, key)
  if (!result.ok) return

  const label = result.serverName ? ` "${result.serverName}"` : ''
  appState.notifications.success(`Connected to Jellyfin${label}. Sign in to continue.`)
  await router.replace({ name: 'login' })
}

async function handleSubmit() {
  if (isServerStep.value) {
    await handleServerSubmit()
    return
  }
  await handleJellyfinSubmit()
}

function handleCancelServerChange() {
  void router.replace({ name: appState.auth.isAuthenticated ? 'discover' : 'login' })
}
</script>

<template>
  <section class="setup-page">
    <form class="card" novalidate @submit.prevent="handleSubmit">
      <div class="header">
        <span class="brand">hubarr</span>
        <p class="subtitle">
          {{ isServerStep ? 'Connect to your hubarr server' : 'Connect your Jellyfin server to get started' }}
        </p>
      </div>

      <template v-if="isServerStep">
        <label class="field">
          <span class="label">Server URL</span>
          <Input
            v-model="serverUrl"
            type="url"
            inputmode="url"
            autocapitalize="none"
            autocorrect="off"
            :spellcheck="false"
            autocomplete="url"
            placeholder="https://hubarr.example.com"
            aria-label="Server URL"
            :disabled="checkingServer"
            :autofocus="true"
            class="input"
          >
            <template #leading>
              <Server :size="15" class="icon" />
            </template>
          </Input>
        </label>

        <p class="hint">
          Enter the LAN address or public HTTPS URL of your hubarr instance.
        </p>
      </template>

      <template v-else>
        <label class="field">
          <span class="label">Jellyfin URL</span>
          <Input
            v-model="baseUrl"
            type="url"
            inputmode="url"
            autocapitalize="none"
            autocorrect="off"
            :spellcheck="false"
            autocomplete="url"
            placeholder="http://jellyfin:8096"
            aria-label="Jellyfin URL"
            :disabled="appState.auth.loading"
            :autofocus="true"
            class="input"
          >
            <template #leading>
              <Server :size="15" class="icon" />
            </template>
          </Input>
        </label>

        <label class="field">
          <span class="label">API Key</span>
          <Input
            v-model="apiKey"
            :type="showKey ? 'text' : 'password'"
            autocomplete="off"
            placeholder="Enter Jellyfin API key"
            aria-label="Jellyfin API key"
            :disabled="appState.auth.loading"
            class="input"
          >
            <template #leading>
              <KeyRound :size="15" class="icon" />
            </template>
            <template #trailing>
              <button
                type="button"
                class="toggle-key"
                :aria-label="showKey ? 'Hide API key' : 'Show API key'"
                @click="showKey = !showKey"
              >
                <EyeOff v-if="showKey" :size="15" />
                <Eye v-else :size="15" />
              </button>
            </template>
          </Input>
        </label>

        <p class="hint">
          Create an API key in Jellyfin under Dashboard → API Keys. Other services can be configured afterwards in Dashboard → Providers.
        </p>
      </template>

      <p v-if="activeError" class="error" role="alert">
        {{ activeError }}
      </p>

      <Button
        type="submit"
        variant="primary"
        class="submit"
        :disabled="isSubmitting || (isServerStep ? !serverUrl.trim() : (!baseUrl.trim() || !apiKey.trim()))"
      >
        <span>
          {{
            isServerStep
              ? (checkingServer ? 'Connecting...' : 'Continue')
              : (appState.auth.loading ? 'Verifying...' : 'Connect & Continue')
          }}
        </span>
        <ArrowRight v-if="!isSubmitting" :size="16" />
      </Button>

      <button
        v-if="isServerStep && hasSavedServer"
        type="button"
        class="secondary-link"
        @click="handleCancelServerChange"
      >
        Cancel
      </button>
    </form>
  </section>
</template>

<style scoped>
.setup-page {
  min-height: 100vh;
  min-height: 100dvh;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 2rem 1.25rem;
  background: var(--bg-app);

  .card {
    width: min(410px, 100%);
    padding: 2rem;
    border-radius: 16px;
    background: var(--bg-sidebar);
    box-shadow: var(--shadow-floating);
    display: flex;
    flex-direction: column;
    gap: 1.15rem;

    .header {
      display: flex;
      flex-direction: column;
      gap: 0.35rem;
      margin-bottom: 0.25rem;
    }

    .brand {
      font-size: 1.5rem;
      font-weight: 700;
      letter-spacing: -0.02em;
      color: var(--text-primary);
    }

    .subtitle {
      margin: 0;
      font-size: 0.875rem;
      color: var(--text-muted);
    }

    .field {
      display: flex;
      flex-direction: column;
      gap: 0.4rem;

      .label {
        font-size: 0.8rem;
        font-weight: 500;
        color: var(--text-secondary);
      }

      .input {
        width: 100%;
        height: 40px;
        border-radius: 10px;
      }

      .icon {
        flex-shrink: 0;
        color: var(--text-muted);
      }
    }

    .toggle-key {
      border: none;
      background: transparent;
      color: var(--text-muted);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      padding: 2px;
      cursor: pointer;
      border-radius: 6px;
      transition: color 0.14s ease;

      &:hover {
        color: var(--text-primary);
      }
    }

    .hint {
      margin: 0;
      font-size: 0.78rem;
      line-height: 1.45;
      color: var(--text-muted);
    }

    .error {
      margin: 0;
      padding: 0.6rem 0.8rem;
      border-radius: 8px;
      font-size: 0.82rem;
      color: var(--status-danger);
      background: rgba(248, 113, 113, 0.12);

      @supports (color: color-mix(in srgb, red, blue)) {
        background: color-mix(in srgb, var(--status-danger) 12%, transparent);
      }
    }

    .submit {
      margin-top: 0.25rem;
      height: 40px;
      width: 100%;
      justify-content: center;
      font-weight: 600;
    }

    .secondary-link {
      align-self: center;
      border: none;
      background: transparent;
      color: var(--text-muted);
      font-size: 0.82rem;
      cursor: pointer;
      padding: 0.2rem 0.4rem;
      transition: color 0.14s ease;

      &:hover {
        color: var(--text-primary);
      }
    }
  }
}
</style>

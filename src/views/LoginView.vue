<script setup lang="ts">
import { Eye, EyeOff, Lock, User } from '@lucide/vue'
import { computed, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import { getApiBaseUrl } from '../api'
import { platform } from '../providers/platform'
import { appState } from '../state'
import { Button, Input } from '../ui'

const route = useRoute()
const router = useRouter()

const showServerSwitch = platform.capabilities.supportsServerSettings
const currentServerUrl = computed(() => getApiBaseUrl())
const username = ref('')
const password = ref('')
const showPassword = ref(false)

async function handleSubmit() {
  if (!username.value.trim() || !password.value || appState.auth.loading) return
  const ok = await appState.auth.login(username.value.trim(), password.value)
  if (!ok) return
  const rawRedirect = typeof route.query.redirect === 'string' ? route.query.redirect : '/'
  const target = rawRedirect.startsWith('/') && rawRedirect !== '/login' ? rawRedirect : '/'
  await router.replace(target)
}

function handleChangeServer() {
  void router.push({ name: 'setup', query: { step: 'server' } })
}
</script>

<template>
  <section class="login-page">
    <form class="card" @submit.prevent="handleSubmit">
      <div class="header">
        <span class="brand">hubarr</span>
      </div>

      <label class="field">
        <span class="label">Username</span>
        <Input
          v-model="username"
          type="text"
          inputmode="text"
          autocapitalize="none"
          autocorrect="off"
          :spellcheck="false"
          autocomplete="username"
          placeholder="Enter username"
          aria-label="Username"
          :disabled="appState.auth.loading"
          :autofocus="true"
          class="input"
        >
          <template #leading>
            <User :size="15" class="icon" />
          </template>
        </Input>
      </label>

      <label class="field">
        <span class="label">Password</span>
        <Input
          v-model="password"
          :type="showPassword ? 'text' : 'password'"
          autocomplete="current-password"
          placeholder="Enter password"
          aria-label="Password"
          :disabled="appState.auth.loading"
          class="input"
        >
          <template #leading>
            <Lock :size="15" class="icon" />
          </template>
          <template #trailing>
            <button
              type="button"
              class="toggle-pw"
              :aria-label="showPassword ? 'Hide password' : 'Show password'"
              @click="showPassword = !showPassword"
            >
              <EyeOff v-if="showPassword" :size="15" />
              <Eye v-else :size="15" />
            </button>
          </template>
        </Input>
      </label>

      <p v-if="appState.auth.error" class="error" role="alert">
        {{ appState.auth.error }}
      </p>

      <Button
        type="submit"
        variant="primary"
        class="submit"
        :disabled="appState.auth.loading || !username.trim() || !password"
      >
        {{ appState.auth.loading ? 'Signing in...' : 'Sign in' }}
      </Button>

      <div v-if="showServerSwitch" class="server-footer">
        <span v-if="currentServerUrl" class="server-url">{{ currentServerUrl }}</span>
        <button type="button" class="change-server" @click="handleChangeServer">
          Change server
        </button>
      </div>
    </form>
  </section>
</template>

<style scoped>
.login-page {
  min-height: 100vh;
  min-height: 100dvh;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 2rem 1.25rem;
  background: var(--bg-app);

  .card {
    width: min(380px, 100%);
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

    .toggle-pw {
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

    .server-footer {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 0.75rem;
      font-size: 0.78rem;
      color: var(--text-muted);

      .server-url {
        overflow: hidden;
        text-overflow: ellipsis;
        white-space: nowrap;
      }

      .change-server {
        flex-shrink: 0;
        border: none;
        background: transparent;
        color: var(--accent-9);
        font-size: 0.78rem;
        font-weight: 500;
        cursor: pointer;
        padding: 0;
        transition: opacity 0.14s ease;

        &:hover {
          opacity: 0.8;
        }
      }
    }
  }
}
</style>

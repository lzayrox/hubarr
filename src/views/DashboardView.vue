<script setup lang="ts">
import {
  Activity,
  Database,
  Eye,
  EyeOff,
  HardDrive,
  Plug,
  PlugZap,
  RefreshCw,
  Save,
  ScrollText,
  Server,
  ToggleLeft,
  ToggleRight,
  Trash2,
  UserPlus,
  Users,
} from '@lucide/vue'
import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  api,
  formatApiError,
  type ManagedUser,
  type ProviderKind,
  type ProviderStatus,
} from '../api'
import { appState } from '../state'
import { Badge, Button, Input, Skeleton } from '../ui'

type DashboardSection = 'overview' | 'providers' | 'users' | 'events'

const VALID_SECTIONS: DashboardSection[] = ['overview', 'providers', 'users', 'events']

type ProviderCheckState = 'unknown' | 'checking' | 'connected' | 'invalid' | 'error'

interface ProviderDraft {
  baseUrl: string
  apiKey: string
}

const route = useRoute()
const router = useRouter()

const activeSection = computed<DashboardSection>(() => {
  const raw = String(route.params.section ?? 'overview')
  return VALID_SECTIONS.includes(raw as DashboardSection) ? (raw as DashboardSection) : 'overview'
})

function selectSection(section: DashboardSection) {
  if (activeSection.value === section) return
  void router.push({ name: 'dashboard', params: { section } })
}
const providers = ref<ProviderStatus[]>([])
const providerChecks = ref<Partial<Record<ProviderKind, { state: ProviderCheckState; message?: string }>>>({})
const loadingProviders = ref(false)
const savingProvider = ref<ProviderKind | null>(null)
const testingProvider = ref<ProviderKind | null>(null)
const revealedKeys = ref<Partial<Record<ProviderKind, boolean>>>({})
const drafts = ref<Partial<Record<ProviderKind, ProviderDraft>>>({})

const managedUsers = ref<ManagedUser[]>([])
const loadingUsers = ref(false)
const creatingUser = ref(false)
const deletingUserId = ref<string | null>(null)
const confirmDeleteId = ref<string | null>(null)
const newUsername = ref('')
const newPassword = ref('')
const newIsAdmin = ref(false)
const showNewPassword = ref(false)

const SERVICES = computed(() => {
  const cfg = appState.sync.health?.configured_services
  return [
    { key: 'jellyfin', name: 'Jellyfin', role: 'Media Server & Auth', configured: Boolean(cfg?.jellyfin) },
    { key: 'tmdb', name: 'TMDB', role: 'Catalog Discovery', configured: Boolean(cfg?.tmdb) },
    { key: 'seerr', name: 'Seerr', role: 'Requests & Fallback Discovery', configured: Boolean(cfg?.seerr) },
    { key: 'radarr', name: 'Radarr', role: 'Movie Automation', configured: Boolean(cfg?.radarr) },
    { key: 'sonarr', name: 'Sonarr', role: 'Series Automation', configured: Boolean(cfg?.sonarr) },
  ]
})

const configuredCount = computed(() => SERVICES.value.filter((svc) => svc.configured).length)
const dbUp = computed(() => appState.sync.health?.database === 'up')
const storageReady = computed(() => Boolean(appState.sync.health?.storage_ready))

const sectionMeta = computed(() => {
  if (activeSection.value === 'providers') {
    return {
      title: 'Providers',
      subtitle: 'Configure service endpoints and API keys.',
    }
  }
  if (activeSection.value === 'users') {
    return {
      title: 'Users',
      subtitle: 'Create and manage accounts for your family without leaving hubarr.',
    }
  }
  if (activeSection.value === 'events') {
    return {
      title: 'Logs & Events',
      subtitle: 'Recent reconciliation activity and library items missing a TMDB identifier.',
    }
  }
  return {
    title: 'Overview',
    subtitle: 'System health, configured providers, and manual sync controls.',
  }
})

function syncDrafts(list: ProviderStatus[]) {
  const next: Partial<Record<ProviderKind, ProviderDraft>> = {}
  for (const item of list) {
    next[item.provider] = {
      baseUrl: item.base_url,
      apiKey: '',
    }
  }
  drafts.value = next
}

function toggleKeyVisibility(provider: ProviderKind) {
  revealedKeys.value = {
    ...revealedKeys.value,
    [provider]: !revealedKeys.value[provider],
  }
}

function draftFor(provider: ProviderKind): ProviderDraft {
  if (!drafts.value[provider]) {
    drafts.value[provider] = { baseUrl: '', apiKey: '' }
  }
  return drafts.value[provider]!
}

function providerBadgeMeta(item: ProviderStatus): {
  label: string
  variant: 'ok' | 'info' | 'danger' | 'neutral'
  title?: string
} {
  if (!item.has_api_key) {
    return { label: 'Not set', variant: 'neutral' }
  }
  const check = providerChecks.value[item.provider]
  if (!check || check.state === 'unknown') {
    return { label: 'Configured', variant: 'neutral' }
  }
  if (check.state === 'checking') {
    return { label: 'Checking...', variant: 'info' }
  }
  if (check.state === 'connected') {
    return { label: 'Connected', variant: 'ok', title: check.message }
  }
  if (check.state === 'invalid') {
    return { label: 'Invalid key', variant: 'danger', title: check.message }
  }
  return { label: 'Unreachable', variant: 'danger', title: check.message }
}

function classifyProviderError(message: string): ProviderCheckState {
  const lower = message.toLowerCase()
  if (lower.includes('rejected') || lower.includes('api key') || lower.includes('unauthorized')) {
    return 'invalid'
  }
  return 'error'
}

async function checkSingleProvider(provider: ProviderKind, silent = true) {
  providerChecks.value = {
    ...providerChecks.value,
    [provider]: { state: 'checking' },
  }
  try {
    const res = await api.testProvider(provider)
    providerChecks.value = {
      ...providerChecks.value,
      [provider]: { state: 'connected', message: res.detail },
    }
    if (!silent) {
      appState.notifications.success(`${provider}: ${res.detail}`)
    }
  } catch (err) {
    const msg = formatApiError(err)
    providerChecks.value = {
      ...providerChecks.value,
      [provider]: { state: classifyProviderError(msg), message: msg },
    }
    if (!silent) {
      appState.notifications.error(`${provider} test failed: ${msg}`)
    }
  }
}

async function loadProviders() {
  loadingProviders.value = true
  try {
    const list = await api.listProviders()
    providers.value = list
    syncDrafts(list)
    await Promise.allSettled(
      list
        .filter((item) => item.has_api_key)
        .map((item) => checkSingleProvider(item.provider, true)),
    )
  } catch (err) {
    appState.notifications.error(`Failed to load providers: ${formatApiError(err)}`)
  } finally {
    loadingProviders.value = false
  }
}

async function saveProvider(item: ProviderStatus) {
  const draft = draftFor(item.provider)
  const baseUrl = draft.baseUrl.trim()
  if (!baseUrl) {
    appState.notifications.error(`${item.label} base URL is required.`)
    return
  }

  savingProvider.value = item.provider
  try {
    const updated = await api.updateProvider(item.provider, {
      base_url: baseUrl,
      api_key: draft.apiKey.trim() || undefined,
    })
    providers.value = providers.value.map((entry) =>
      entry.provider === item.provider ? updated : entry,
    )
    drafts.value[item.provider] = {
      baseUrl: updated.base_url,
      apiKey: '',
    }
    revealedKeys.value = { ...revealedKeys.value, [item.provider]: false }
    providerChecks.value = {
      ...providerChecks.value,
      [item.provider]: updated.has_api_key
        ? { state: 'connected', message: `${item.label} verified and saved` }
        : { state: 'unknown' },
    }
    await appState.sync.loadHealth(true)
    appState.notifications.success(`${item.label} settings saved.`)
  } catch (err) {
    const msg = formatApiError(err)
    providerChecks.value = {
      ...providerChecks.value,
      [item.provider]: { state: classifyProviderError(msg), message: msg },
    }
    appState.notifications.error(`Could not save ${item.label}: ${msg}`)
  } finally {
    savingProvider.value = null
  }
}

async function testProviderConfig(item: ProviderStatus) {
  const draft = draftFor(item.provider)
  const hasUnsavedChanges =
    draft.baseUrl.trim() !== item.base_url || draft.apiKey.trim().length > 0
  testingProvider.value = item.provider
  if (!hasUnsavedChanges) {
    providerChecks.value = {
      ...providerChecks.value,
      [item.provider]: { state: 'checking' },
    }
  }
  try {
    const res = await api.testProvider(item.provider, {
      base_url: draft.baseUrl.trim() || undefined,
      api_key: draft.apiKey.trim() || undefined,
    })
    if (!hasUnsavedChanges) {
      providerChecks.value = {
        ...providerChecks.value,
        [item.provider]: { state: 'connected', message: res.detail },
      }
      appState.notifications.success(`${item.label}: ${res.detail}`)
    } else {
      appState.notifications.success(`${item.label}: ${res.detail} (unsaved — click Save to apply)`)
    }
  } catch (err) {
    const msg = formatApiError(err)
    if (!hasUnsavedChanges) {
      providerChecks.value = {
        ...providerChecks.value,
        [item.provider]: { state: classifyProviderError(msg), message: msg },
      }
    }
    appState.notifications.error(`${item.label} test failed: ${msg}`)
  } finally {
    testingProvider.value = null
  }
}

async function clearProviderKey(item: ProviderStatus) {
  const draft = draftFor(item.provider)
  savingProvider.value = item.provider
  try {
    const updated = await api.updateProvider(item.provider, {
      base_url: draft.baseUrl.trim() || item.base_url,
      clear_api_key: true,
    })
    providers.value = providers.value.map((entry) =>
      entry.provider === item.provider ? updated : entry,
    )
    drafts.value[item.provider] = {
      baseUrl: updated.base_url,
      apiKey: '',
    }
    revealedKeys.value = { ...revealedKeys.value, [item.provider]: false }
    if (updated.has_api_key) {
      void checkSingleProvider(item.provider, true)
    } else {
      providerChecks.value = {
        ...providerChecks.value,
        [item.provider]: { state: 'unknown' },
      }
    }
    await appState.sync.loadHealth(true)
    appState.notifications.success(`${item.label} override key cleared.`)
  } catch (err) {
    appState.notifications.error(`Could not clear ${item.label} key: ${formatApiError(err)}`)
  } finally {
    savingProvider.value = null
  }
}

function userInitial(name: string): string {
  const trimmed = name.trim()
  return trimmed ? trimmed.charAt(0).toUpperCase() : '?'
}

function formatActivityDate(raw: string | null): string {
  if (!raw) return 'Never signed in'
  const date = new Date(raw)
  if (Number.isNaN(date.getTime())) return raw
  return date.toLocaleString()
}

async function loadUsers() {
  loadingUsers.value = true
  try {
    managedUsers.value = await api.listUsers()
  } catch (err) {
    appState.notifications.error(`Failed to load users: ${formatApiError(err)}`)
  } finally {
    loadingUsers.value = false
  }
}

async function handleCreateUser() {
  const username = newUsername.value.trim()
  const password = newPassword.value
  if (!username || !password || creatingUser.value) return

  creatingUser.value = true
  try {
    const created = await api.createUser({
      username,
      password,
      is_admin: newIsAdmin.value,
    })
    managedUsers.value = [...managedUsers.value, created].sort((a, b) =>
      a.username.localeCompare(b.username),
    )
    newUsername.value = ''
    newPassword.value = ''
    newIsAdmin.value = false
    showNewPassword.value = false
    appState.notifications.success(`Created user "${created.username}".`)
  } catch (err) {
    appState.notifications.error(`Could not create user: ${formatApiError(err)}`)
  } finally {
    creatingUser.value = false
  }
}

async function handleDeleteUser(user: ManagedUser) {
  if (deletingUserId.value) return
  if (confirmDeleteId.value !== user.external_user_id) {
    confirmDeleteId.value = user.external_user_id
    return
  }

  deletingUserId.value = user.external_user_id
  confirmDeleteId.value = null
  try {
    await api.deleteUser(user.external_user_id)
    managedUsers.value = managedUsers.value.filter(
      (entry) => entry.external_user_id !== user.external_user_id,
    )
    appState.notifications.success(`Deleted user "${user.username}".`)
  } catch (err) {
    appState.notifications.error(`Could not delete user: ${formatApiError(err)}`)
  } finally {
    deletingUserId.value = null
  }
}

async function refreshAll(silent = false) {
  await Promise.all([
    appState.sync.loadHealth(silent),
    appState.sync.loadDiagnostics(50, silent),
    loadProviders(),
    loadUsers(),
    appState.library.items.length ? Promise.resolve() : appState.library.load(true),
  ])
}

async function handleSyncJellyfin() {
  const report = await appState.sync.syncJellyfin()
  if (report) {
    appState.notifications.success(
      `Synced ${report.matched_count} matched (${report.unmatched_count} unmatched) from Jellyfin.`,
    )
    await Promise.all([appState.library.load(true), appState.sync.loadDiagnostics(50, true)])
  } else if (appState.sync.error) {
    appState.notifications.error(`Jellyfin sync failed: ${appState.sync.error}`)
  }
}

async function handleReconcile() {
  const report = await appState.sync.reconcile()
  if (report) {
    appState.notifications.success(
      `Reconciled ${report.reconciled_count} items (${report.pending_import} pending, ${report.missing_on_disk} missing).`,
    )
    await Promise.all([appState.library.load(true), appState.sync.loadDiagnostics(50, true)])
  } else if (appState.sync.error) {
    appState.notifications.error(`Reconcile failed: ${appState.sync.error}`)
  }
}

onMounted(() => {
  void refreshAll()
})
</script>

<template>
  <section class="dashboard-page">
    <aside class="sidebar">
      <div class="sidebar-title">Dashboard</div>
      <nav class="nav" aria-label="Dashboard sections">
        <button
          type="button"
          :class="['nav-item', { active: activeSection === 'overview' }]"
          @click="selectSection('overview')"
        >
          <Activity :size="17" />
          <span>Overview</span>
        </button>

        <button
          type="button"
          :class="['nav-item', { active: activeSection === 'providers' }]"
          @click="selectSection('providers')"
        >
          <Plug :size="17" />
          <span>Providers</span>
        </button>

        <button
          type="button"
          :class="['nav-item', { active: activeSection === 'users' }]"
          @click="selectSection('users')"
        >
          <Users :size="17" />
          <span>Users</span>
        </button>

        <button
          type="button"
          :class="['nav-item', { active: activeSection === 'events' }]"
          @click="selectSection('events')"
        >
          <ScrollText :size="17" />
          <span>Events</span>
          <Badge v-if="appState.sync.unmatched.length" variant="warn" class="count">
            {{ appState.sync.unmatched.length }}
          </Badge>
        </button>
      </nav>
    </aside>

    <div class="content">
      <header class="header">
        <div>
          <h1 class="title">{{ sectionMeta.title }}</h1>
          <p class="subtitle">{{ sectionMeta.subtitle }}</p>
        </div>

        <Button
          variant="secondary"
          :disabled="appState.sync.loading || loadingProviders || loadingUsers"
          @click="refreshAll()"
        >
          <RefreshCw :size="15" :class="{ spin: appState.sync.loading || loadingProviders || loadingUsers }" />
          <span>Refresh</span>
        </Button>
      </header>

      <p v-if="appState.sync.error" class="error-banner">
        {{ appState.sync.error }}
      </p>

      <template v-if="activeSection === 'overview'">
        <div v-if="appState.sync.loading && !appState.sync.health" class="stats-grid">
          <Skeleton v-for="idx in 4" :key="idx" height="104px" radius="12px" />
        </div>

        <div v-else class="stats-grid">
          <article class="stat-card">
            <div class="stat-top">
              <Database :size="17" class="stat-icon" />
              <Badge :variant="dbUp ? 'ok' : 'danger'">{{ dbUp ? 'Up' : 'Down' }}</Badge>
            </div>
            <span class="stat-label">SQLite Database</span>
            <span class="stat-value">{{ appState.sync.health?.status ?? 'unknown' }}</span>
          </article>

          <article class="stat-card">
            <div class="stat-top">
              <HardDrive :size="17" class="stat-icon" />
              <Badge :variant="storageReady ? 'ok' : 'danger'">
                {{ storageReady ? 'Ready' : 'Offline' }}
              </Badge>
            </div>
            <span class="stat-label">Storage Mount</span>
            <span class="stat-value mono">{{ appState.sync.health?.storage_root ?? '-' }}</span>
          </article>

          <article class="stat-card">
            <div class="stat-top">
              <Server :size="17" class="stat-icon" />
              <Badge variant="info">{{ configuredCount }} / {{ SERVICES.length }}</Badge>
            </div>
            <span class="stat-label">Connected Services</span>
            <span class="stat-value">{{ configuredCount }} configured</span>
          </article>

          <article class="stat-card">
            <div class="stat-top">
              <Activity :size="17" class="stat-icon" />
              <Badge :variant="appState.sync.unmatched.length ? 'warn' : 'ok'">
                {{ appState.sync.unmatched.length }} unmatched
              </Badge>
            </div>
            <span class="stat-label">Indexed Library</span>
            <span class="stat-value">{{ appState.library.items.length }} items</span>
          </article>
        </div>

        <section class="panel">
          <h2 class="panel-title">Actions</h2>
          <div class="actions-row">
            <Button
              variant="primary"
              :disabled="appState.sync.runningJellyfinSync"
              @click="handleSyncJellyfin"
            >
              <RefreshCw :size="15" :class="{ spin: appState.sync.runningJellyfinSync }" />
              <span>{{ appState.sync.runningJellyfinSync ? 'Syncing...' : 'Sync Jellyfin' }}</span>
            </Button>

            <Button
              variant="secondary"
              :disabled="appState.sync.runningReconcile"
              @click="handleReconcile"
            >
              <RefreshCw :size="15" :class="{ spin: appState.sync.runningReconcile }" />
              <span>{{ appState.sync.runningReconcile ? 'Reconciling...' : 'Run Reconcile' }}</span>
            </Button>
          </div>

          <div
            v-if="appState.sync.lastJellyfinSync || appState.sync.lastReconcile"
            class="reports"
          >
            <p v-if="appState.sync.lastJellyfinSync" class="report-line">
              Last Jellyfin sync: {{ appState.sync.lastJellyfinSync.matched_count }} matched,
              {{ appState.sync.lastJellyfinSync.unmatched_count }} unmatched out of
              {{ appState.sync.lastJellyfinSync.total_fetched }} fetched.
            </p>
            <p v-if="appState.sync.lastReconcile" class="report-line">
              Last reconcile: {{ appState.sync.lastReconcile.reconciled_count }} updated,
              {{ appState.sync.lastReconcile.pending_import }} pending import,
              {{ appState.sync.lastReconcile.missing_on_disk }} missing on disk.
            </p>
          </div>
        </section>

        <section class="panel">
          <h2 class="panel-title">Providers</h2>
          <div class="service-list">
            <div v-for="svc in SERVICES" :key="svc.key" class="service-row">
              <div class="service-meta">
                <span class="service-name">{{ svc.name }}</span>
                <span class="service-role">{{ svc.role }}</span>
              </div>
              <Badge :variant="svc.configured ? 'ok' : 'neutral'">
                {{ svc.configured ? 'Configured' : 'Not set' }}
              </Badge>
            </div>
          </div>
        </section>
      </template>

      <template v-else-if="activeSection === 'providers'">
        <div v-if="loadingProviders && !providers.length" class="provider-list">
          <Skeleton v-for="idx in 5" :key="idx" height="176px" radius="12px" />
        </div>

        <div v-else class="provider-list">
          <div
            v-for="item in providers"
            :key="item.provider"
            class="panel provider-card"
          >
            <div class="provider-header">
              <div class="service-meta">
                <span class="service-name">{{ item.label }}</span>
                <span class="service-role">{{ item.role }}</span>
              </div>
              <div class="provider-badges">
                <Badge
                  :variant="providerBadgeMeta(item).variant"
                  :title="providerBadgeMeta(item).title"
                >
                  {{ providerBadgeMeta(item).label }}
                </Badge>
              </div>
            </div>

            <div class="provider-fields">
              <label class="field">
                <span class="label">Base URL</span>
                <Input
                  v-model="draftFor(item.provider).baseUrl"
                  type="text"
                  autocomplete="off"
                  placeholder="http://service:port"
                  :disabled="savingProvider === item.provider || testingProvider === item.provider"
                  class="input"
                />
              </label>

              <label class="field">
                <span class="label">API Key</span>
                <Input
                  v-model="draftFor(item.provider).apiKey"
                  :type="revealedKeys[item.provider] ? 'text' : 'password'"
                  autocomplete="new-password"
                  :placeholder="item.has_api_key ? '••••••••••••••••••••••••' : 'Enter API key'"
                  :disabled="savingProvider === item.provider || testingProvider === item.provider"
                  class="input"
                >
                  <template v-if="draftFor(item.provider).apiKey.length > 0" #trailing>
                    <button
                      type="button"
                      class="toggle-key"
                      :aria-label="revealedKeys[item.provider] ? 'Hide API key' : 'Show API key'"
                      @click="toggleKeyVisibility(item.provider)"
                    >
                      <EyeOff v-if="revealedKeys[item.provider]" :size="15" />
                      <Eye v-else :size="15" />
                    </button>
                  </template>
                </Input>
              </label>
            </div>

            <p v-if="item.provider === 'jellyfin'" class="provider-note">
              Changes take effect immediately for sign-in, library sync, and playback.
            </p>

            <div class="provider-actions">
              <Button
                type="button"
                variant="primary"
                :disabled="savingProvider === item.provider || testingProvider === item.provider"
                @click="saveProvider(item)"
              >
                <Save :size="15" />
                <span>{{ savingProvider === item.provider ? 'Saving...' : 'Save' }}</span>
              </Button>

              <Button
                v-if="item.source === 'database' && item.has_api_key"
                type="button"
                variant="secondary"
                :disabled="savingProvider === item.provider || testingProvider === item.provider"
                @click="clearProviderKey(item)"
              >
                <span>Clear key</span>
              </Button>

              <Button
                type="button"
                variant="secondary"
                :disabled="savingProvider === item.provider || testingProvider === item.provider"
                @click="testProviderConfig(item)"
              >
                <PlugZap :size="14" :class="{ pulse: testingProvider === item.provider }" />
                <span>{{ testingProvider === item.provider ? 'Testing...' : 'Test' }}</span>
              </Button>
            </div>
          </div>
        </div>
      </template>

      <template v-else-if="activeSection === 'users'">
        <div class="panel provider-card">
          <h2 class="panel-title">Create User</h2>
          <div class="provider-fields">
            <label class="field">
              <span class="label">Username</span>
              <Input
                v-model="newUsername"
                type="text"
                autocomplete="off"
                placeholder="e.g. sofia"
                :disabled="creatingUser"
                class="input"
              />
            </label>

            <label class="field">
              <span class="label">Password</span>
              <Input
                v-model="newPassword"
                :type="showNewPassword ? 'text' : 'password'"
                autocomplete="new-password"
                placeholder="Enter password"
                :disabled="creatingUser"
                class="input"
              >
                <template v-if="newPassword.length > 0" #trailing>
                  <button
                    type="button"
                    class="toggle-key"
                    :aria-label="showNewPassword ? 'Hide password' : 'Show password'"
                    @click="showNewPassword = !showNewPassword"
                  >
                    <EyeOff v-if="showNewPassword" :size="15" />
                    <Eye v-else :size="15" />
                  </button>
                </template>
              </Input>
            </label>
          </div>

          <div class="user-create-footer">
            <button
              type="button"
              class="role-toggle"
              role="switch"
              :aria-checked="newIsAdmin"
              :disabled="creatingUser"
              @click="newIsAdmin = !newIsAdmin"
            >
              <ToggleRight v-if="newIsAdmin" :size="26" class="toggle-icon on" />
              <ToggleLeft v-else :size="26" class="toggle-icon" />
              <span>Administrator access</span>
            </button>

            <Button
              type="button"
              variant="primary"
              :disabled="creatingUser || !newUsername.trim() || !newPassword"
              @click="handleCreateUser"
            >
              <UserPlus :size="15" />
              <span>{{ creatingUser ? 'Creating...' : 'Create user' }}</span>
            </Button>
          </div>
        </div>

        <section class="panel">
          <h2 class="panel-title">Accounts ({{ managedUsers.length }})</h2>
          <div v-if="loadingUsers && !managedUsers.length" class="list">
            <Skeleton v-for="idx in 3" :key="idx" height="52px" radius="8px" />
          </div>
          <p v-else-if="!managedUsers.length" class="empty">
            No users found.
          </p>
          <div v-else class="list">
            <div v-for="user in managedUsers" :key="user.external_user_id" class="row">
              <div class="user-entry">
                <span class="user-avatar" aria-hidden="true">{{ userInitial(user.username) }}</span>
                <div class="row-main">
                  <div class="row-top">
                    <span class="row-title">{{ user.username }}</span>
                    <Badge :variant="user.is_admin ? 'series' : 'neutral'">
                      {{ user.is_admin ? 'Admin' : 'Member' }}
                    </Badge>
                    <Badge v-if="user.is_disabled" variant="danger">Disabled</Badge>
                    <Badge
                      v-if="appState.auth.user?.external_user_id === user.external_user_id"
                      variant="ok"
                    >
                      You
                    </Badge>
                  </div>
                  <span class="row-sub">
                    Last active: {{ formatActivityDate(user.last_activity_date) }}
                  </span>
                </div>
              </div>

              <div
                v-if="appState.auth.user?.external_user_id !== user.external_user_id"
                class="user-actions"
              >
                <template v-if="confirmDeleteId === user.external_user_id">
                  <Button
                    variant="secondary"
                    @click="confirmDeleteId = null"
                  >
                    Cancel
                  </Button>
                  <Button
                    variant="primary"
                    class="danger-btn"
                    :disabled="deletingUserId === user.external_user_id"
                    @click="handleDeleteUser(user)"
                  >
                    {{ deletingUserId === user.external_user_id ? 'Deleting...' : 'Confirm' }}
                  </Button>
                </template>
                <Button
                  v-else
                  variant="icon"
                  aria-label="Delete user"
                  title="Delete user"
                  :disabled="deletingUserId !== null"
                  @click="handleDeleteUser(user)"
                >
                  <Trash2 :size="16" />
                </Button>
              </div>
            </div>
          </div>
        </section>
      </template>

      <template v-else>
        <section class="panel">
          <h2 class="panel-title">
            Unmatched Items ({{ appState.sync.unmatched.length }})
          </h2>
          <p v-if="!appState.sync.unmatched.length" class="empty">
            All Jellyfin items are matched with a TMDB ID.
          </p>
          <div v-else class="list">
            <div v-for="item in appState.sync.unmatched" :key="item.jellyfin_id" class="row">
              <div class="row-main">
                <span class="row-title">{{ item.title }}</span>
                <span class="row-sub mono">{{ item.path ?? item.jellyfin_id }}</span>
              </div>
              <Badge :variant="item.media_type">{{ item.media_type }}</Badge>
            </div>
          </div>
        </section>

        <section class="panel">
          <h2 class="panel-title">
            Recent Reconciliation Events ({{ appState.sync.events.length }})
          </h2>
          <p v-if="!appState.sync.events.length" class="empty">
            No reconciliation events recorded yet.
          </p>
          <div v-else class="list">
            <div v-for="event in appState.sync.events" :key="event.id" class="row">
              <div class="row-main">
                <div class="row-top">
                  <Badge variant="info">{{ event.event_type }}</Badge>
                  <Badge v-if="event.media_type" :variant="event.media_type">
                    {{ event.media_type }}
                  </Badge>
                  <span class="row-time">{{ event.created_at }}</span>
                </div>
                <span class="row-sub">{{ event.detail }}</span>
              </div>
            </div>
          </div>
        </section>
      </template>
    </div>
  </section>
</template>

<style scoped>
.dashboard-page {
  min-height: calc(100vh - 56px);
  display: grid;
  grid-template-columns: 220px minmax(0, 1fr);

  .sidebar {
    position: sticky;
    top: 56px;
    height: calc(100vh - 56px);
    padding: 1.5rem 0.9rem;
    background: var(--bg-sidebar);
    box-shadow: var(--shadow-floating);
    display: flex;
    flex-direction: column;
    gap: 1rem;

    .sidebar-title {
      padding: 0 0.65rem;
      font-size: 0.72rem;
      font-weight: 700;
      letter-spacing: 0.08em;
      text-transform: uppercase;
      color: var(--text-muted);
    }

    .nav {
      display: flex;
      flex-direction: column;
      gap: 0.25rem;
    }

    .nav-item {
      width: 100%;
      padding: 0.6rem 0.7rem;
      border: none;
      border-radius: 8px;
      background: transparent;
      color: var(--text-secondary);
      font: inherit;
      font-size: 0.875rem;
      font-weight: 500;
      display: flex;
      align-items: center;
      gap: 0.65rem;
      cursor: pointer;
      transition: background 0.14s ease, color 0.14s ease;

      &:hover {
        background: var(--bg-hover);
        color: var(--text-primary);
      }

      &.active {
        background: var(--accent-a4);
        color: var(--accent-11);
        font-weight: 600;
      }

      .count {
        margin-left: auto;
      }
    }
  }

  .content {
    padding: 2rem 2rem 4rem;
    max-width: 1040px;
    width: 100%;
    display: flex;
    flex-direction: column;
    gap: 1.5rem;

    .header {
      display: flex;
      flex-wrap: wrap;
      align-items: flex-start;
      justify-content: space-between;
      gap: 1rem;

      .title {
        margin: 0;
        font-size: 1.5rem;
        font-weight: 700;
        letter-spacing: -0.02em;
      }

      .subtitle {
        margin: 0.3rem 0 0;
        font-size: 0.875rem;
        color: var(--text-muted);
      }
    }

    .error-banner {
      margin: 0;
      padding: 0.75rem 1rem;
      border-radius: 10px;
      font-size: 0.85rem;
      color: var(--status-danger);
      background: color-mix(in srgb, var(--status-danger) 12%, transparent);
    }

    .stats-grid {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(200px, 1fr));
      gap: 1rem;

      .stat-card {
        padding: 1.1rem;
        border-radius: 12px;
        background: var(--bg-sidebar);
        box-shadow: var(--shadow-floating);
        display: flex;
        flex-direction: column;
        gap: 0.45rem;

        .stat-top {
          display: flex;
          align-items: center;
          justify-content: space-between;
          margin-bottom: 0.2rem;
        }

        .stat-icon {
          color: var(--text-muted);
        }

        .stat-label {
          font-size: 0.78rem;
          color: var(--text-muted);
        }

        .stat-value {
          font-size: 1rem;
          font-weight: 600;
          color: var(--text-primary);
          overflow: hidden;
          text-overflow: ellipsis;
          white-space: nowrap;
        }
      }
    }

    .panel {
      padding: 1.25rem;
      border-radius: 12px;
      background: var(--bg-sidebar);
      box-shadow: var(--shadow-floating);
      display: flex;
      flex-direction: column;
      gap: 1rem;

      .panel-title {
        margin: 0;
        font-size: 1rem;
        font-weight: 600;
      }

      .actions-row {
        display: flex;
        flex-wrap: wrap;
        gap: 0.75rem;
      }

      .reports {
        display: flex;
        flex-direction: column;
        gap: 0.35rem;

        .report-line {
          margin: 0;
          font-size: 0.82rem;
          color: var(--text-secondary);
        }
      }

      .service-list,
      .list {
        display: flex;
        flex-direction: column;
      }

      .service-row,
      .row {
        padding: 0.75rem 0;
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 1rem;
        border-top: 1px solid var(--border-subtle);

        &:first-child {
          border-top: none;
          padding-top: 0;
        }

        &:last-child {
          padding-bottom: 0;
        }
      }

      .service-meta,
      .row-main {
        min-width: 0;
        display: flex;
        flex-direction: column;
        gap: 0.25rem;
      }

      .service-name,
      .row-title {
        font-size: 0.9rem;
        font-weight: 600;
        color: var(--text-primary);
      }

      .service-role,
      .row-sub {
        font-size: 0.8rem;
        color: var(--text-muted);
        word-break: break-word;
      }

      .row-top {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 0.5rem;
      }

      .row-time {
        font-size: 0.75rem;
        color: var(--text-muted);
        font-variant-numeric: tabular-nums;
      }

      .empty {
        margin: 0;
        font-size: 0.875rem;
        color: var(--text-muted);
      }
    }

    .provider-list {
      display: flex;
      flex-direction: column;
      gap: 1rem;
    }

    .provider-card {
      gap: 1.05rem;

      .provider-header {
        display: flex;
        flex-wrap: wrap;
        align-items: flex-start;
        justify-content: space-between;
        gap: 0.75rem;
      }

      .provider-badges {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 0.45rem;
      }

      .provider-fields {
        display: grid;
        grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
        gap: 0.9rem;
      }

      .field {
        display: flex;
        flex-direction: column;
        gap: 0.35rem;

        .label {
          font-size: 0.78rem;
          font-weight: 500;
          color: var(--text-secondary);
        }

        .input {
          width: 100%;
          height: 38px;
          border-radius: 8px;
        }
      }

      .provider-note {
        margin: 0;
        font-size: 0.78rem;
        color: var(--text-muted);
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

      .provider-actions {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        gap: 0.6rem;
      }

      .user-create-footer {
        display: flex;
        flex-wrap: wrap;
        align-items: center;
        justify-content: space-between;
        gap: 0.85rem;

        .role-toggle {
          border: none;
          background: transparent;
          padding: 0;
          font: inherit;
          font-size: 0.84rem;
          font-weight: 500;
          color: var(--text-secondary);
          display: inline-flex;
          align-items: center;
          gap: 0.5rem;
          cursor: pointer;

          .toggle-icon {
            color: var(--text-muted);
            transition: color 0.15s ease;

            &.on {
              color: var(--accent-9);
            }
          }
        }
      }
    }

    .user-entry {
      min-width: 0;
      display: flex;
      align-items: center;
      gap: 0.85rem;

      .user-avatar {
        width: 36px;
        height: 36px;
        border-radius: 999px;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        flex-shrink: 0;
        font-size: 0.9rem;
        font-weight: 700;
        color: var(--accent-contrast);
        background: var(--accent-9);
      }
    }

    .user-actions {
      display: flex;
      align-items: center;
      gap: 0.45rem;
      flex-shrink: 0;

      .danger-btn {
        background: var(--status-danger);
        color: #ffffff;

        &:hover:not(:disabled) {
          background: color-mix(in srgb, var(--status-danger) 88%, #000000);
          color: #ffffff;
        }
      }
    }
  }

  .mono {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
    font-size: 0.8rem;
  }

  .spin {
    animation: dash-spin 0.8s linear infinite;
  }

  .pulse {
    animation: dash-pulse 0.9s ease-in-out infinite;
  }

  @media (max-width: 780px) {
    grid-template-columns: 1fr;

    .sidebar {
      position: static;
      height: auto;
      padding: 0.9rem 1rem;

      .nav {
        flex-direction: row;
        overflow-x: auto;
      }

      .nav-item {
        width: auto;
        white-space: nowrap;
      }
    }

    .content {
      padding: 1.5rem 1rem 3rem;
    }
  }
}

@keyframes dash-spin {
  to {
    transform: rotate(360deg);
  }
}

@keyframes dash-pulse {
  0%,
  100% {
    opacity: 1;
  }
  50% {
    opacity: 0.4;
  }
}
</style>

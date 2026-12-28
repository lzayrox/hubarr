import { computed, onMounted, ref } from 'vue'
import { useRoute, useRouter } from 'vue-router'
import {
  api,
  formatApiError,
  type ManagedUser,
  type ProviderKind,
  type ProviderStatus,
} from '../../api'
import { appState } from '../../state'

export type DashboardSection = 'overview' | 'providers' | 'users' | 'events'
export type ProviderCheckState = 'unknown' | 'checking' | 'connected' | 'invalid' | 'error'

export interface ProviderDraft {
  baseUrl: string
  apiKey: string
}

const VALID_SECTIONS: DashboardSection[] = ['overview', 'providers', 'users', 'events']

function classifyProviderError(message: string): ProviderCheckState {
  const lower = message.toLowerCase()
  if (lower.includes('rejected') || lower.includes('api key') || lower.includes('unauthorized')) {
    return 'invalid'
  }
  return 'error'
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

/** Controller composable managing DashboardView health, provider configs, users, and sync actions. */
export function useDashboard() {
  const route = useRoute()
  const router = useRouter()

  const activeSection = computed<DashboardSection>(() => {
    const raw = String(route.params.section ?? 'overview')
    return VALID_SECTIONS.includes(raw as DashboardSection) ? (raw as DashboardSection) : 'overview'
  })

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

  function selectSection(section: DashboardSection): void {
    if (activeSection.value === section) return
    void router.push({ name: 'dashboard', params: { section } })
  }

  function syncDrafts(list: ProviderStatus[]): void {
    const next: Partial<Record<ProviderKind, ProviderDraft>> = {}
    for (const item of list) {
      next[item.provider] = {
        baseUrl: item.base_url,
        apiKey: '',
      }
    }
    drafts.value = next
  }

  function toggleKeyVisibility(provider: ProviderKind): void {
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

  async function checkSingleProvider(provider: ProviderKind, silent = true): Promise<void> {
    providerChecks.value = {
      ...providerChecks.value,
      [provider]: { state: 'checking' },
    }
    try {
      const res = await api.admin.providers.test(provider)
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

  async function loadProviders(): Promise<void> {
    loadingProviders.value = true
    try {
      const list = await api.admin.providers.list()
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

  async function saveProvider(item: ProviderStatus): Promise<void> {
    const draft = draftFor(item.provider)
    const baseUrl = draft.baseUrl.trim()
    if (!baseUrl) {
      appState.notifications.error(`${item.label} base URL is required.`)
      return
    }

    savingProvider.value = item.provider
    try {
      const updated = await api.admin.providers.update(item.provider, {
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

  async function testProviderConfig(item: ProviderStatus): Promise<void> {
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
      const res = await api.admin.providers.test(item.provider, {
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

  async function clearProviderKey(item: ProviderStatus): Promise<void> {
    const draft = draftFor(item.provider)
    savingProvider.value = item.provider
    try {
      const updated = await api.admin.providers.update(item.provider, {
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

  async function loadUsers(): Promise<void> {
    loadingUsers.value = true
    try {
      managedUsers.value = await api.admin.users.list()
    } catch (err) {
      appState.notifications.error(`Failed to load users: ${formatApiError(err)}`)
    } finally {
      loadingUsers.value = false
    }
  }

  async function handleCreateUser(): Promise<void> {
    const username = newUsername.value.trim()
    const password = newPassword.value
    if (!username || !password || creatingUser.value) return

    creatingUser.value = true
    try {
      const created = await api.admin.users.create({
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

  async function handleDeleteUser(user: ManagedUser): Promise<void> {
    if (deletingUserId.value) return
    if (confirmDeleteId.value !== user.external_user_id) {
      confirmDeleteId.value = user.external_user_id
      return
    }

    deletingUserId.value = user.external_user_id
    confirmDeleteId.value = null
    try {
      await api.admin.users.delete(user.external_user_id)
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

  async function refreshAll(silent = false): Promise<void> {
    await Promise.all([
      appState.sync.loadHealth(silent),
      appState.sync.loadDiagnostics(50, silent),
      loadProviders(),
      loadUsers(),
      appState.library.items.length ? Promise.resolve() : appState.library.load(true),
    ])
  }

  async function handleSyncJellyfin(): Promise<void> {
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

  async function handleReconcile(): Promise<void> {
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

  return {
    appState,
    activeSection,
    providers,
    providerChecks,
    loadingProviders,
    savingProvider,
    testingProvider,
    revealedKeys,
    managedUsers,
    loadingUsers,
    creatingUser,
    deletingUserId,
    confirmDeleteId,
    newUsername,
    newPassword,
    newIsAdmin,
    showNewPassword,
    SERVICES,
    configuredCount,
    dbUp,
    storageReady,
    sectionMeta,
    selectSection,
    toggleKeyVisibility,
    draftFor,
    providerBadgeMeta,
    saveProvider,
    testProviderConfig,
    clearProviderKey,
    userInitial,
    formatActivityDate,
    handleCreateUser,
    handleDeleteUser,
    refreshAll,
    handleSyncJellyfin,
    handleReconcile,
  }
}

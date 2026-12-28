import {
  api,
  formatApiError,
  type HealthResponse,
  type JellyfinSyncReport,
  type ReconciliationReport,
  type StoredReconciliationEvent,
  type UnmatchedLibraryItem,
} from '../api'

export class SyncState {
  health: HealthResponse | null = null
  events: StoredReconciliationEvent[] = []
  unmatched: UnmatchedLibraryItem[] = []
  lastJellyfinSync: JellyfinSyncReport | null = null
  lastReconcile: ReconciliationReport | null = null
  loading = false
  runningJellyfinSync = false
  runningReconcile = false
  error: string | null = null

  async loadHealth(silent = false): Promise<void> {
    if (!silent) this.loading = true
    this.error = null
    try {
      this.health = await api.health()
    } catch (err) {
      this.health = null
      this.error = formatApiError(err)
    } finally {
      if (!silent) this.loading = false
    }
  }

  async loadDiagnostics(limit = 50, silent = false): Promise<void> {
    if (!silent) this.loading = true
    this.error = null
    try {
      const [events, unmatched] = await Promise.all([
        api.sync.events(limit),
        api.sync.unmatched(),
      ])
      this.events = events
      this.unmatched = unmatched
    } catch (err) {
      this.error = formatApiError(err)
    } finally {
      if (!silent) this.loading = false
    }
  }

  async syncJellyfin(): Promise<JellyfinSyncReport | null> {
    this.runningJellyfinSync = true
    this.error = null
    try {
      const report = await api.sync.mediaServer()
      this.lastJellyfinSync = report
      return report
    } catch (err) {
      this.error = formatApiError(err)
      return null
    } finally {
      this.runningJellyfinSync = false
    }
  }

  async reconcile(): Promise<ReconciliationReport | null> {
    this.runningReconcile = true
    this.error = null
    try {
      const report = await api.sync.reconcile()
      this.lastReconcile = report
      return report
    } catch (err) {
      this.error = formatApiError(err)
      return null
    } finally {
      this.runningReconcile = false
    }
  }
}

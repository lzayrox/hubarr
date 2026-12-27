import { reactive } from 'vue'
import { AuthState } from './auth'
import { CatalogState } from './catalog'
import { LibraryState } from './library'
import { NotificationsState } from './notifications'
import { PlaybackState } from './playback'
import { RequestsState } from './requests'
import { SyncState } from './sync'
import { ThemeState } from './theme'

class AppState {
  auth = reactive(new AuthState())
  theme = reactive(new ThemeState())
  catalog = reactive(new CatalogState())
  library = reactive(new LibraryState())
  notifications = reactive(new NotificationsState())
  playback = reactive(new PlaybackState())
  requests = reactive(new RequestsState())
  sync = reactive(new SyncState())

  private syncing = false
  private pendingSync = false

  /** Refreshes health, library, trending, and diagnostics while coalescing concurrent calls. */
  async refreshAll(): Promise<void> {
    if (this.syncing) {
      this.pendingSync = true
      return
    }

    this.syncing = true
    try {
      do {
        this.pendingSync = false
        await Promise.all([
          this.sync.loadHealth(true),
          this.library.load(true),
          this.catalog.loadTrending(1, true),
          this.sync.loadDiagnostics(50, true),
        ])
      } while (this.pendingSync)
    } finally {
      this.syncing = false
    }
  }
}

/** Unified reactive application state mirroring the planner state-controller convention. */
export const appState = reactive(new AppState())

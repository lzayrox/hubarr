import { request } from './http'
import type {
  HealthResponse,
  JellyfinSyncReport,
  ReconciliationReport,
  StoredReconciliationEvent,
  UnmatchedLibraryItem,
} from './types'

export const syncApi = {
  health: () => request<HealthResponse>('/health', { skipUnauthorized: true }),

  mediaServer: () => request<JellyfinSyncReport>('/api/v1/sync/jellyfin', { method: 'POST' }),

  reconcile: () => request<ReconciliationReport>('/api/v1/reconcile', { method: 'POST' }),

  events: (limit = 50) =>
    request<StoredReconciliationEvent[]>(`/api/v1/reconcile/events?limit=${limit}`),

  unmatched: () => request<UnmatchedLibraryItem[]>('/api/v1/reconcile/unmatched'),
}
